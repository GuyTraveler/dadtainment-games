//! Procedural meshes for the style prototype.

use dadtainment_sdk::Color;
use dadtainment_sdk::Vec2;
use dadtainment_sdk::scene3d::*;

pub struct Rng(pub u32);
impl Rng {
    pub fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 % 100_000) as f32 / 100_000.0
    }
    pub fn r(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
}

pub fn lin(c: Color) -> [f32; 4] {
    c.to_linear_array()
}
pub fn lin3(c: Color, k: f32) -> Vec3 {
    let a = c.to_linear_array();
    Vec3::new(a[0], a[1], a[2]) * k
}
pub fn p4(c: Color, k: f32) -> [f32; 4] {
    let a = c.to_linear_array();
    [a[0] * k, a[1] * k, a[2] * k, a[3]]
}

fn v(m: &mut Mesh3, p: Vec3, n: Vec3, uv: Vec2) -> u32 {
    m.vertex(p, n, Some(uv), None)
}

/// A flat polygon face (convex, given in order) with a normal.
fn face(m: &mut Mesh3, pts: &[Vec3], n: Vec3) {
    let b = m.pos.len() as u32;
    for p in pts {
        v(m, *p, n, Vec2::new(p.x, p.y));
    }
    // Wind it counter-clockwise as seen from the normal's side.
    let geo = (pts[1] - pts[0]).cross(pts[2] - pts[0]);
    let flip = geo.dot(n) < 0.0;
    for i in 1..pts.len() as u32 - 1 {
        if flip {
            m.tri(b, b + i + 1, b + i)
        } else {
            m.tri(b, b + i, b + i + 1)
        }
    }
}

/// One chevron "^" pointing +Y in the XY plane, extruded along Z.
/// w: width, s: drop of the arms, d: stroke thickness (vertical), depth: Z.
pub fn chevron(w: f32, s: f32, d: f32, depth: f32) -> Mesh3 {
    let mut m = Mesh3::new();
    let h = 0.5 * s;
    let p = [
        Vec2::new(0.0, h),
        Vec2::new(w * 0.5, h - s),
        Vec2::new(w * 0.5, h - s - d),
        Vec2::new(0.0, h - d),
        Vec2::new(-w * 0.5, h - s - d),
        Vec2::new(-w * 0.5, h - s),
    ];
    let z = depth * 0.5;
    let q = |i: usize, zz: f32| Vec3::new(p[i].x, p[i].y, zz);
    // front and back: two convex quads each
    for (quad, n, zz) in [([0usize, 1, 2, 3], Vec3::Z, z), ([0, 3, 4, 5], Vec3::Z, z)] {
        face(&mut m, &quad.map(|i| q(i, zz)), n);
    }
    for quad in [[0usize, 3, 2, 1], [0, 5, 4, 3]] {
        face(&mut m, &quad.map(|i| q(i, -z)), -Vec3::Z);
    }
    // sides
    for i in 0..6 {
        let a = p[i];
        let b = p[(i + 1) % 6];
        let e = (b - a).normalize();
        let n = Vec3::new(e.y, -e.x, 0.0);
        face(
            &mut m,
            &[
                Vec3::new(a.x, a.y, z),
                Vec3::new(a.x, a.y, -z),
                Vec3::new(b.x, b.y, -z),
                Vec3::new(b.x, b.y, z),
            ],
            n,
        );
    }
    m
}

/// A torus in the XY plane (facing +Z).
pub fn torus(big: f32, small: f32, seg: u32, sides: u32) -> Mesh3 {
    let mut m = Mesh3::new();
    for i in 0..=seg {
        let a = i as f32 / seg as f32 * std::f32::consts::TAU;
        let c = Vec3::new(a.cos(), a.sin(), 0.0);
        for j in 0..=sides {
            let b = j as f32 / sides as f32 * std::f32::consts::TAU;
            let n = c * b.cos() + Vec3::Z * b.sin();
            v(
                &mut m,
                c * big + n * small,
                n,
                Vec2::new(i as f32 / seg as f32, j as f32 / sides as f32),
            );
        }
    }
    let row = sides + 1;
    for i in 0..seg {
        for j in 0..sides {
            let a = i * row + j;
            m.idx
                .extend([a, a + row, a + row + 1, a, a + row + 1, a + 1]);
        }
    }
    fix_winding(m)
}

/// A flat disc facing +Z (uv: centre 0.5,0.5).
pub fn disc(r: f32, seg: u32) -> Mesh3 {
    let mut m = Mesh3::new();
    v(&mut m, Vec3::ZERO, Vec3::Z, Vec2::splat(0.5));
    for i in 0..=seg {
        let a = i as f32 / seg as f32 * std::f32::consts::TAU;
        v(
            &mut m,
            Vec3::new(a.cos() * r, a.sin() * r, 0.0),
            Vec3::Z,
            Vec2::new(0.5 + a.cos() * 0.5, 0.5 + a.sin() * 0.5),
        );
    }
    for i in 1..=seg {
        m.tri(0, i, i + 1);
    }
    m
}

/// An open frustum along +Y (light shafts): uv.x around, uv.y 0 at the
/// base (radius r0) to 1 at the top (r1).
pub fn frustum(r0: f32, r1: f32, h: f32, seg: u32) -> Mesh3 {
    let mut m = Mesh3::new();
    for i in 0..=seg {
        let a = i as f32 / seg as f32 * std::f32::consts::TAU;
        let (c, s) = (a.cos(), a.sin());
        let n = Vec3::new(c, (r0 - r1) / h, s).normalize();
        v(
            &mut m,
            Vec3::new(c * r0, 0.0, s * r0),
            n,
            Vec2::new(i as f32 / seg as f32, 0.0),
        );
        v(
            &mut m,
            Vec3::new(c * r1, h, s * r1),
            n,
            Vec2::new(i as f32 / seg as f32, 1.0),
        );
    }
    for i in 0..seg {
        let b = i * 2;
        m.idx.extend([b, b + 1, b + 3, b, b + 3, b + 2]);
    }
    fix_winding(m)
}

/// A closed cone (trees, mountains) with optional jitter for facets.
pub fn cone(r: f32, h: f32, seg: u32, jitter: f32, rng: &mut Rng) -> Mesh3 {
    let mut m = Mesh3::new();
    let mut ring = Vec::new();
    for i in 0..seg {
        let a = i as f32 / seg as f32 * std::f32::consts::TAU;
        let rr = r * (1.0 + rng.r(-jitter, jitter));
        ring.push(Vec3::new(a.cos() * rr, 0.0, a.sin() * rr));
    }
    let top = Vec3::new(
        rng.r(-jitter, jitter) * r,
        h * (1.0 + rng.r(-jitter, jitter) * 0.5),
        rng.r(-jitter, jitter) * r,
    );
    for i in 0..seg as usize {
        let a = ring[i];
        let b = ring[(i + 1) % seg as usize];
        let mut n = (b - a).cross(top - a).normalize();
        if n.dot((a + b + top) / 3.0 - Vec3::Y * h * 0.3) < 0.0 {
            n = -n;
        }
        face(&mut m, &[a, top, b], n);
    }
    m
}

/// A low-poly rock / mountain: a squashed sphere with faceted jitter.
pub fn rock(r: f32, seg: u32, rings: u32, jitter: f32, rng: &mut Rng) -> Mesh3 {
    let mut grid = Vec::new();
    for j in 0..=rings {
        let phi = j as f32 / rings as f32 * std::f32::consts::PI;
        let mut row = Vec::new();
        for i in 0..seg {
            let th = i as f32 / seg as f32 * std::f32::consts::TAU;
            let k = if j == 0 || j == rings {
                1.0
            } else {
                1.0 + rng.r(-jitter, jitter)
            };
            row.push(Vec3::new(phi.sin() * th.cos(), phi.cos(), phi.sin() * th.sin()) * r * k);
        }
        grid.push(row);
    }
    let mut m = Mesh3::new();
    for j in 0..rings as usize {
        for i in 0..seg as usize {
            let i2 = (i + 1) % seg as usize;
            let (a, b, c, d) = (grid[j][i], grid[j][i2], grid[j + 1][i2], grid[j + 1][i]);
            let mut n1 = (c - a).cross(b - a).normalize_or(Vec3::Y);
            if n1.dot(a + b + c) < 0.0 {
                n1 = -n1;
            }
            face(&mut m, &[a, c, b], n1);
            let mut n2 = (d - a).cross(c - a).normalize_or(Vec3::Y);
            if n2.dot(a + c + d) < 0.0 {
                n2 = -n2;
            }
            face(&mut m, &[a, d, c], n2);
        }
    }
    m
}

/// A vertical strip (curtain) along a path in XZ, height h; uv.x along, uv.y up.
pub fn curtain(path: &[Vec3], h: f32) -> Mesh3 {
    let mut m = Mesh3::new();
    let n = path.len();
    for (i, p) in path.iter().enumerate() {
        let t = if i + 1 < n {
            path[i + 1] - *p
        } else {
            *p - path[i - 1]
        };
        let nrm = Vec3::new(-t.z, 0.0, t.x).normalize_or(Vec3::Z);
        let u = i as f32 / (n - 1) as f32;
        v(&mut m, *p, nrm, Vec2::new(u, 0.0));
        v(&mut m, *p + Vec3::Y * h, nrm, Vec2::new(u, 1.0));
    }
    for i in 0..n as u32 - 1 {
        let b = i * 2;
        m.idx.extend([b, b + 2, b + 3, b, b + 3, b + 1]);
    }
    fix_winding(m)
}

/// A camera-facing ribbon through points (newest first): uv.x 0 at the
/// head to 1 at the tail, uv.y across.
pub fn ribbon(pts: &[Vec3], width: f32, cam: Vec3) -> Mesh3 {
    let mut m = Mesh3::new();
    let n = pts.len();
    if n < 2 {
        return Mesh3::quad(0.001, 0.001);
    }
    for i in 0..n {
        let t = if i + 1 < n {
            pts[i] - pts[i + 1]
        } else {
            pts[i - 1] - pts[i]
        };
        let to_cam = (cam - pts[i]).normalize_or(Vec3::Z);
        let side = t.cross(to_cam).normalize_or(Vec3::X);
        let u = i as f32 / (n - 1) as f32;
        let w = width * (1.0 - u * 0.85) * (0.4 + 0.6 * (u * 6.0).min(1.0));
        v(&mut m, pts[i] + side * w, to_cam, Vec2::new(u, 0.0));
        v(&mut m, pts[i] - side * w, to_cam, Vec2::new(u, 1.0));
    }
    for i in 0..n as u32 - 1 {
        let b = i * 2;
        m.idx.extend([b, b + 2, b + 3, b, b + 3, b + 1]);
    }
    fix_winding(m)
}

/// A four-point sparkle star in the XY plane.
pub fn sparkle(r: f32, inner: f32) -> Mesh3 {
    let mut m = Mesh3::new();
    v(&mut m, Vec3::ZERO, Vec3::Z, Vec2::splat(0.5));
    for i in 0..=8 {
        let a = i as f32 / 8.0 * std::f32::consts::TAU + std::f32::consts::FRAC_PI_2;
        let rr = if i % 2 == 0 { r } else { inner };
        v(
            &mut m,
            Vec3::new(a.cos() * rr, a.sin() * rr, 0.0),
            Vec3::Z,
            Vec2::new(0.5 + a.cos() * 0.5, 0.5 + a.sin() * 0.5),
        );
    }
    for i in 1..=8 {
        m.tri(0, i, i + 1);
    }
    m
}

/// A five-point star prism (paper / comic stars).
pub fn star5(r: f32, inner: f32, depth: f32) -> Mesh3 {
    let mut m = Mesh3::new();
    let pts: Vec<Vec2> = (0..10)
        .map(|i| {
            let a = i as f32 / 10.0 * std::f32::consts::TAU + std::f32::consts::FRAC_PI_2;
            let rr = if i % 2 == 0 { r } else { inner };
            Vec2::new(a.cos() * rr, a.sin() * rr)
        })
        .collect();
    let z = depth * 0.5;
    for (zz, n) in [(z, Vec3::Z), (-z, -Vec3::Z)] {
        let b = m.pos.len() as u32;
        v(&mut m, Vec3::new(0.0, 0.0, zz), n, Vec2::splat(0.5));
        for p in &pts {
            v(&mut m, Vec3::new(p.x, p.y, zz), n, *p);
        }
        for i in 0..10u32 {
            let (a, c) = (b + 1 + i, b + 1 + (i + 1) % 10);
            if zz > 0.0 {
                m.tri(b, a, c)
            } else {
                m.tri(b, c, a)
            }
        }
    }
    for i in 0..10 {
        let a = pts[i];
        let b = pts[(i + 1) % 10];
        let e = (b - a).normalize();
        face(
            &mut m,
            &[
                Vec3::new(a.x, a.y, z),
                Vec3::new(b.x, b.y, z),
                Vec3::new(b.x, b.y, -z),
                Vec3::new(a.x, a.y, -z),
            ],
            Vec3::new(e.y, -e.x, 0.0),
        );
    }
    m
}

/// A box with its bottom at y = 0.
pub fn block(w: f32, h: f32, d: f32) -> Mesh3 {
    let mut m = Mesh3::cuboid(Vec3::new(w, h, d));
    for p in m.pos.iter_mut() {
        p[1] += h * 0.5;
    }
    m
}

/// A sphere cap / dome (jellyfish bells, mushroom caps), open at the bottom.
pub fn dome(r: f32, seg: u32, rings: u32, frac: f32) -> Mesh3 {
    let mut m = Mesh3::new();
    for j in 0..=rings {
        let phi = j as f32 / rings as f32 * std::f32::consts::PI * frac;
        for i in 0..=seg {
            let th = i as f32 / seg as f32 * std::f32::consts::TAU;
            let n = Vec3::new(phi.sin() * th.cos(), phi.cos(), phi.sin() * th.sin());
            v(
                &mut m,
                n * r,
                n,
                Vec2::new(i as f32 / seg as f32, j as f32 / rings as f32),
            );
        }
    }
    let row = seg + 1;
    for j in 0..rings {
        for i in 0..seg {
            let a = j * row + i;
            m.idx
                .extend([a, a + 1, a + row + 1, a, a + row + 1, a + row]);
        }
    }
    fix_winding(m)
}

/// Merges `src` placed at each transform into one mesh.
pub fn merged(src: &Mesh3, tfs: &[Tf3]) -> Mesh3 {
    let mut m = Mesh3::new();
    for t in tfs {
        m.extend(src, t);
    }
    m
}

/// Rotation that turns +Z towards `to` (for camera-facing flat things).
pub fn face_to(from: Vec3, to: Vec3) -> Quat {
    look_rotation(from - to, Vec3::Y)
}

/// Winds every triangle counter-clockwise as seen from its vertices'
/// normals (so single-sided materials show the right side).
pub fn fix_winding(mut m: Mesh3) -> Mesh3 {
    for t in m.idx.chunks_mut(3) {
        let p = |i: u32| Vec3::from(m.pos[i as usize]);
        let geo = (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0]));
        let n = Vec3::from(m.nrm[t[0] as usize])
            + Vec3::from(m.nrm[t[1] as usize])
            + Vec3::from(m.nrm[t[2] as usize]);
        if geo.dot(n) < 0.0 {
            t.swap(1, 2);
        }
    }
    m
}

/// Francci Redux's Prism Hall note: a crystal arrow pointing +Y. A
/// faceted head (a long tip, notched barbs, raised to a point in the
/// middle, front and back) on a short square shaft: it reads as an arrow
/// from any angle, never as a symmetric gem.
pub fn shard() -> Mesh3 {
    let mut m = Mesh3::new();
    let tip = Vec3::new(0.0, 0.32, 0.0);
    let r = Vec3::new(0.18, 0.02, 0.0);
    let l = Vec3::new(-0.18, 0.02, 0.0);
    let notch = Vec3::new(0.0, 0.1, 0.0);
    for z in [0.065f32, -0.065] {
        let apex = Vec3::new(0.0, 0.15, z);
        for tri in [
            [tip, r, apex],
            [r, notch, apex],
            [notch, l, apex],
            [l, tip, apex],
        ] {
            let mut n = (tri[1] - tri[0])
                .cross(tri[2] - tri[0])
                .normalize_or(Vec3::Z);
            if n.z * z < 0.0 {
                n = -n;
            }
            face(&mut m, &tri, n);
        }
    }
    m.extend(
        &Mesh3::cuboid(Vec3::new(0.08, 0.26, 0.07)),
        &Tf3::at(0.0, -0.02, 0.0),
    );
    m
}

/// The spectral streak behind a Prism Hall note (+Y is the way it points):
/// a tapering quad from the shaft's end backwards; uv.x 0 at the note.
pub fn streak() -> Mesh3 {
    let mut m = Mesh3::new();
    for (i, (y, w)) in [(-0.14f32, 0.07f32), (-0.6, 0.015)].iter().enumerate() {
        let u = i as f32;
        m.vertex(
            Vec3::new(-w, *y, -0.01),
            Vec3::Z,
            Some(Vec2::new(u, 0.0)),
            None,
        );
        m.vertex(
            Vec3::new(*w, *y, -0.01),
            Vec3::Z,
            Some(Vec2::new(u, 1.0)),
            None,
        );
    }
    m.idx = vec![0, 2, 3, 0, 3, 1];
    m
}

/// Synthwave Drive's note: a bold arrow pointing +Y (shaft and head),
/// extruded.
pub fn arrow_glyph() -> Mesh3 {
    let depth = 0.04;
    let mut m = Mesh3::new();
    let prism = |m: &mut Mesh3, pts: &[Vec2]| {
        let z = depth * 0.5;
        face(
            m,
            &pts.iter()
                .map(|p| Vec3::new(p.x, p.y, z))
                .collect::<Vec<_>>(),
            Vec3::Z,
        );
        face(
            m,
            &pts.iter()
                .rev()
                .map(|p| Vec3::new(p.x, p.y, -z))
                .collect::<Vec<_>>(),
            -Vec3::Z,
        );
        for i in 0..pts.len() {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            let e = (b - a).normalize();
            face(
                m,
                &[
                    Vec3::new(a.x, a.y, z),
                    Vec3::new(a.x, a.y, -z),
                    Vec3::new(b.x, b.y, -z),
                    Vec3::new(b.x, b.y, z),
                ],
                Vec3::new(e.y, -e.x, 0.0),
            );
        }
    };
    prism(
        &mut m,
        &[
            Vec2::new(-0.05, -0.2),
            Vec2::new(0.05, -0.2),
            Vec2::new(0.05, 0.03),
            Vec2::new(-0.05, 0.03),
        ],
    );
    prism(
        &mut m,
        &[
            Vec2::new(-0.17, 0.0),
            Vec2::new(0.17, 0.0),
            Vec2::new(0.0, 0.25),
        ],
    );
    m
}

/// A regular polygon's outline in the XY plane (n sides, radius `r` to the
/// corners, bars `thick` wide), turned by `rot`.
pub fn outline(n: u32, r: f32, thick: f32, rot: f32) -> Mesh3 {
    let mut m = Mesh3::new();
    let bar = Mesh3::cuboid(Vec3::ONE);
    for i in 0..n {
        let a0 = rot + i as f32 / n as f32 * std::f32::consts::TAU;
        let a1 = rot + (i + 1) as f32 / n as f32 * std::f32::consts::TAU;
        let (p0, p1) = (
            Vec3::new(a0.cos(), a0.sin(), 0.0) * r,
            Vec3::new(a1.cos(), a1.sin(), 0.0) * r,
        );
        let mid = (p0 + p1) * 0.5;
        let len = p0.distance(p1) + thick;
        let ang = (p1.y - p0.y).atan2(p1.x - p0.x);
        m.extend(
            &bar,
            &Tf3 {
                pos: mid,
                rot: Quat::from_rotation_z(ang),
                scale: Vec3::new(len, thick, thick),
            },
        );
    }
    m
}
