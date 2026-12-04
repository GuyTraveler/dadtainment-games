//! Building the 3D animals' and sets' meshes, once, at the start: soft
//! rounded parts (ellipsoids, capsules, tubes along a curve, rounded
//! cones), coloured per vertex (markings, blush), and the shell-fur
//! version of a part: the part repeated as stacked shells that the fur
//! shader (assets/shaders/fur.wgsl) pushes out along the normals.
//!
//! Units are metres. Vertex colour: rgb the coat's colour there (stripes,
//! patches, a paler muzzle); alpha the fur's length there (0 bare: a nose,
//! a bill, the inside of an ear). Each part's UVs are laid so that one
//! unit is one fur strand's cell (see `STRAND`), the same size on every
//! part, and seamless round it.

use dadtainment_sdk::scene3d::{Mesh3, Quat, Vec3};
use dadtainment_sdk::{Color, Vec2};

/// One fur strand's cell (m): the UVs count these.
pub const STRAND: f32 = 0.0045;

thread_local! {
    /// The level of detail parts are built at (1: full; Pet Paradise
    /// builds its animals a second and third time, lighter, for the
    /// distance: `with_detail`).
    static DETAIL: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}

/// Builds whatever `f` builds at `k` times the usual segments (rounded,
/// never under each part's minimum).
pub fn with_detail<T>(k: f32, f: impl FnOnce() -> T) -> T {
    let before = DETAIL.with(|d| d.replace(k));
    let out = f();
    DETAIL.with(|d| d.set(before));
    out
}

/// `n` segments at the current level of detail (at least `min`).
pub fn lod(n: u32, min: u32) -> u32 {
    let k = DETAIL.with(|d| d.get());
    if k >= 1.0 {
        n
    } else {
        ((n as f32 * k).round() as u32).max(min).min(n)
    }
}

/// A part being built, in its own frame: vertices with colours and fur.
#[derive(Clone, Default)]
pub struct Part {
    pub m: Mesh3,
}

fn lin(c: Color) -> [f32; 4] {
    c.to_linear_array()
}

impl Part {
    pub fn new() -> Part {
        Part::default()
    }

    #[cfg(test)]
    pub fn tris(&self) -> usize {
        self.m.idx.len() / 3
    }

    fn v(&mut self, p: Vec3, n: Vec3, uv: Vec2, col: [f32; 4]) -> u32 {
        self.m.pos.push(p.to_array());
        self.m.nrm.push(n.normalize_or_zero().to_array());
        self.m.uv.push(uv.to_array());
        self.m.uv1.push([0.0, 0.0]);
        self.m.col.push(col);
        (self.m.pos.len() - 1) as u32
    }

    /// An ellipsoid round `c` (radii `r`, turned `rot`), `seg` round and
    /// `rings` from pole to pole, coloured by `paint(unit direction in the
    /// part's frame, the point)` (rgb, fur length in alpha). Its UVs count
    /// strand cells.
    #[allow(clippy::too_many_arguments)]
    pub fn ellipsoid(
        &mut self,
        c: Vec3,
        r: Vec3,
        rot: Quat,
        seg: u32,
        rings: u32,
        paint: impl Fn(Vec3, Vec3) -> [f32; 4],
    ) {
        let (seg, rings) = (lod(seg, 6), lod(rings, 4));
        let first = self.m.pos.len() as u32;
        // Strand cells: round the widest girth, and pole to pole.
        let girth = std::f32::consts::PI * (r.x + r.z);
        let cells_u = (girth / STRAND).round().max(4.0);
        let cells_v = (std::f32::consts::PI * r.y / STRAND).round().max(2.0);
        for j in 0..=rings {
            let v = j as f32 / rings as f32;
            let th = v * std::f32::consts::PI;
            for i in 0..=seg {
                let u = i as f32 / seg as f32;
                let ph = u * std::f32::consts::TAU;
                let d = Vec3::new(th.sin() * ph.cos(), -th.cos(), th.sin() * ph.sin());
                let p = d * r;
                let n = (d / r).normalize_or_zero();
                let world = c + rot * p;
                self.v(
                    world,
                    rot * n,
                    Vec2::new(u * cells_u, v * cells_v),
                    paint(d, world),
                );
            }
        }
        let row = seg + 1;
        for j in 0..rings {
            for i in 0..seg {
                let a = first + j * row + i;
                self.m
                    .idx
                    .extend([a, a + row, a + 1, a + 1, a + row, a + row + 1]);
            }
        }
    }

    /// A tube along `path` (smoothed), `radius(t)` thick, rounded off at
    /// both ends, coloured by `paint(t, the point)`.
    pub fn tube(
        &mut self,
        path: &[Vec3],
        seg: u32,
        steps: u32,
        radius: impl Fn(f32) -> f32,
        paint: impl Fn(f32, Vec3) -> [f32; 4],
    ) {
        let (seg, steps) = (lod(seg, 4), lod(steps, 1));
        let pts = smooth3(path, steps);
        let n = pts.len();
        let first = self.m.pos.len() as u32;
        let len: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
        let mut along = 0.0;
        let mut prev_side = Vec3::X;
        for k in 0..n {
            let t = k as f32 / (n - 1) as f32;
            if k > 0 {
                along += pts[k].distance(pts[k - 1]);
            }
            let dir = (pts[(k + 1).min(n - 1)] - pts[k.saturating_sub(1)]).normalize_or(Vec3::Y);
            // A frame carried along the tube (no twist).
            let side =
                (prev_side - dir * prev_side.dot(dir)).normalize_or(dir.any_orthonormal_vector());
            prev_side = side;
            let up = dir.cross(side);
            // Rounded ends.
            let end = (t.min(1.0 - t) * len / radius(t).max(1e-4)).min(1.0);
            let r = radius(t) * (1.0 - (1.0 - end).powi(2)).max(0.0).sqrt().max(0.05);
            let girth = std::f32::consts::TAU * radius(0.5);
            let cells_u = (girth / STRAND).round().max(4.0);
            for i in 0..=seg {
                let a = i as f32 / seg as f32 * std::f32::consts::TAU;
                let nrm = side * a.cos() + up * a.sin();
                let p = pts[k] + nrm * r;
                self.v(
                    p,
                    nrm,
                    Vec2::new(i as f32 / seg as f32 * cells_u, along / STRAND),
                    paint(t, p),
                );
            }
        }
        let row = seg + 1;
        for k in 0..n as u32 - 1 {
            for i in 0..seg {
                let a = first + k * row + i;
                self.m
                    .idx
                    .extend([a, a + 1, a + row, a + 1, a + row + 1, a + row]);
            }
        }
    }

    /// Appends another part.
    pub fn add(&mut self, other: &Part) {
        let base = self.m.pos.len() as u32;
        self.m.pos.extend(&other.m.pos);
        self.m.nrm.extend(&other.m.nrm);
        self.m.uv.extend(&other.m.uv);
        self.m.uv1.extend(&other.m.uv1);
        self.m.col.extend(&other.m.col);
        self.m.idx.extend(other.m.idx.iter().map(|i| i + base));
    }

    /// Squashes or stretches the part about `about` (an ear made flat).
    pub fn squash(&mut self, about: Vec3, s: Vec3) {
        for (p, n) in self.m.pos.iter_mut().zip(self.m.nrm.iter_mut()) {
            *p = (about + (Vec3::from(*p) - about) * s).to_array();
            *n = (Vec3::from(*n) / s).normalize_or_zero().to_array();
        }
    }

    /// The part as a plain mesh.
    pub fn mesh(&self) -> Mesh3 {
        self.m.clone()
    }

    /// The part with `shells` fur shells over it: the part itself (shell
    /// 0, the skin) and copies numbered 1..=shells in uv1.x, which the fur
    /// shader pushes out (and draws only up to its active count).
    pub fn shelled(&self, shells: u32) -> Mesh3 {
        let mut out = self.m.clone();
        let n = self.m.pos.len() as u32;
        for k in 1..=shells {
            out.pos.extend(&self.m.pos);
            out.nrm.extend(&self.m.nrm);
            out.uv.extend(&self.m.uv);
            out.col.extend(&self.m.col);
            out.uv1
                .extend(std::iter::repeat_n([k as f32, 0.0], n as usize));
            out.idx.extend(self.m.idx.iter().map(|i| i + k * n));
        }
        out
    }
}

/// A smooth curve through points (Catmull-Rom), `per` points a span.
pub fn smooth3(points: &[Vec3], per: u32) -> Vec<Vec3> {
    let n = points.len();
    if n < 3 {
        return points.to_vec();
    }
    let mut out = Vec::new();
    for i in 0..n - 1 {
        let p0 = points[i.saturating_sub(1)];
        let p1 = points[i];
        let p2 = points[i + 1];
        let p3 = points[(i + 2).min(n - 1)];
        for k in 0..per {
            let t = k as f32 / per as f32;
            let (t2, t3) = (t * t, t * t * t);
            out.push(
                0.5 * (2.0 * p1
                    + (p2 - p0) * t
                    + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
                    + (3.0 * p1 - p0 - 3.0 * p2 + p3) * t3),
            );
        }
    }
    out.push(points[n - 1]);
    out
}

/// A colour with a fur length (vertex colour).
pub fn fur(c: Color, len: f32) -> [f32; 4] {
    let mut l = lin(c);
    l[3] = len;
    l
}

/// The same colour, bare (no fur).
pub fn bare(c: Color) -> [f32; 4] {
    fur(c, 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shells_repeat_the_part_numbered() {
        let mut p = Part::new();
        p.ellipsoid(
            Vec3::ZERO,
            Vec3::splat(0.1),
            Quat::IDENTITY,
            8,
            6,
            |_, _| [1.0; 4],
        );
        let s = p.shelled(4);
        assert_eq!(s.pos.len(), p.m.pos.len() * 5);
        assert_eq!(s.idx.len(), p.m.idx.len() * 5);
        assert_eq!(s.uv1.last().unwrap()[0], 4.0);
        assert_eq!(s.uv1[0][0], 0.0);
    }

    #[test]
    fn ellipsoid_normals_point_out() {
        let mut p = Part::new();
        p.ellipsoid(
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(0.2, 0.1, 0.15),
            Quat::IDENTITY,
            12,
            8,
            |_, _| [1.0; 4],
        );
        for (pos, n) in p.m.pos.iter().zip(&p.m.nrm) {
            let d = Vec3::from(*pos) - Vec3::new(0.0, 1.0, 0.0);
            assert!(d.dot(Vec3::from(*n)) >= -1e-4);
        }
    }
}
