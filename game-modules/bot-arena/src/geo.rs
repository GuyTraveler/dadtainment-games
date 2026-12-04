#![allow(dead_code)]
//! A small mesh builder: chamfered prisms, boxes, cylinders, lathes,
//! bolts, welds and rams. Every vertex carries a material id (uv1.x), an
//! edge-wear weight (uv1.y; 1 on chamfers), face-space uv in metres, and a
//! colour whose alpha is a per-part seed for the shader's noise.

use dadtainment_sdk::scene3d::{Mat3, Mat4, Mesh3, Quat, Vec3};
use dadtainment_sdk::{Color, Vec2};

// Material ids (see shaders.rs METAL).
pub const PAINT: f32 = 0.0;
pub const STEEL: f32 = 1.0;
pub const RUST: f32 = 2.0;
pub const CARBON: f32 = 3.0;
pub const RUBBER: f32 = 4.0;
pub const ACCENT: f32 = 5.0;
pub const LED: f32 = 6.0;
pub const CHROME: f32 = 7.0;
pub const HAZARD: f32 = 8.0;
pub const CONCRETE: f32 = 9.0;
pub const WELD: f32 = 11.0;
pub const TREAD: f32 = 12.0;
pub const WOOD: f32 = 13.0;
pub const GROUND: f32 = 14.0;
pub const HOT: f32 = 15.0;
pub const CORRUGATED: f32 = 16.0;
pub const BRICK: f32 = 17.0;
pub const SCREEN: f32 = 18.0;
pub const FLAT: f32 = 19.0;
pub const ROCK: f32 = 20.0;

#[derive(Clone, Copy)]
pub struct M {
    pub id: f32,
    pub col: [f32; 3],
}

pub fn m(id: f32, c: Color) -> M {
    let l = c.to_linear_array();
    M {
        id,
        col: [l[0], l[1], l[2]],
    }
}

pub fn srgb(r: f32, g: f32, b: f32) -> Color {
    Color::srgb(r, g, b)
}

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

#[derive(Default)]
pub struct G {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    uv1: Vec<[f32; 2]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
    stack: Vec<Mat4>,
    seed: f32,
}

impl G {
    pub fn new() -> G {
        G {
            stack: vec![Mat4::IDENTITY],
            seed: 0.13,
            ..G::default()
        }
    }
    pub fn tris(&self) -> usize {
        self.idx.len() / 3
    }
    fn top(&self) -> Mat4 {
        *self.stack.last().unwrap()
    }
    /// Pushes a transform (relative to the current one).
    pub fn push(&mut self, t: Mat4) {
        let m = self.top() * t;
        self.stack.push(m);
    }
    pub fn pop(&mut self) {
        self.stack.pop();
    }
    pub fn at(&mut self, p: Vec3, rot: Quat, f: impl FnOnce(&mut G)) {
        self.push(Mat4::from_rotation_translation(rot, p));
        f(self);
        self.pop();
    }
    pub fn at_s(&mut self, p: Vec3, rot: Quat, s: Vec3, f: impl FnOnce(&mut G)) {
        self.push(Mat4::from_scale_rotation_translation(s, rot, p));
        f(self);
        self.pop();
    }
    fn next_seed(&mut self) {
        self.seed = (self.seed * 7.31 + 0.377).fract();
    }
    fn v(&mut self, p: Vec3, n: Vec3, uv: Vec2, mt: M, edge: f32) -> u32 {
        let t = self.top();
        let nm = Mat3::from_mat4(t).inverse().transpose();
        let wp = t.transform_point3(p);
        let wn = (nm * n).normalize_or(Vec3::Y);
        self.pos.push(wp.to_array());
        self.nrm.push(wn.to_array());
        self.uv.push(uv.to_array());
        self.uv1.push([mt.id, edge]);
        self.col.push([mt.col[0], mt.col[1], mt.col[2], self.seed]);
        (self.pos.len() - 1) as u32
    }

    /// A flat quad facing away from `centre` (local space).
    pub fn quad_out(&mut self, p: [Vec3; 4], centre: Vec3, mt: M, edge: f32) {
        let mut n = (p[1] - p[0]).cross(p[3] - p[0]).normalize_or(Vec3::Y);
        let fc = (p[0] + p[1] + p[2] + p[3]) * 0.25;
        if n.dot(fc - centre) < 0.0 {
            n = -n;
        }
        self.quad_n(p, n, mt, edge);
    }
    /// A flat quad with the given outward normal; uv in metres.
    pub fn quad_n(&mut self, p: [Vec3; 4], n: Vec3, mt: M, edge: f32) {
        let w = (p[1] - p[0]).length();
        let h = (p[3] - p[0]).length();
        let uvs = [
            Vec2::new(0.0, 0.0),
            Vec2::new(w, 0.0),
            Vec2::new(w, h),
            Vec2::new(0.0, h),
        ];
        let i: Vec<u32> = (0..4).map(|k| self.v(p[k], n, uvs[k], mt, edge)).collect();
        let c = (p[1] - p[0]).cross(p[2] - p[0]);
        if c.dot(n) >= 0.0 {
            self.idx.extend([i[0], i[1], i[2], i[0], i[2], i[3]]);
        } else {
            self.idx.extend([i[0], i[2], i[1], i[0], i[3], i[2]]);
        }
    }
    fn tri_out(&mut self, a: Vec3, b: Vec3, c: Vec3, n: Vec3, uvs: [Vec2; 3], mt: M, edge: f32) {
        let ia = self.v(a, n, uvs[0], mt, edge);
        let ib = self.v(b, n, uvs[1], mt, edge);
        let ic = self.v(c, n, uvs[2], mt, edge);
        if (b - a).cross(c - a).dot(n) >= 0.0 {
            self.idx.extend([ia, ib, ic]);
        } else {
            self.idx.extend([ia, ic, ib]);
        }
    }

    /// A chamfered prism: a convex profile in (z, y), extruded across x
    /// from -w/2 to w/2. Corners and cap edges get chamfers of `b`.
    pub fn prism(&mut self, profile: &[Vec2], w: f32, b: f32, mt: M) {
        self.next_seed();
        let n = profile.len();
        let cen: Vec2 = profile.iter().copied().sum::<Vec2>() / n as f32;
        // Corner cuts.
        let mut q: Vec<(Vec2, bool)> = Vec::new(); // point, segment-from-here is a cut
        for i in 0..n {
            let p = profile[i];
            let prev = profile[(i + n - 1) % n];
            let next = profile[(i + 1) % n];
            if b > 0.0 {
                let bb = b
                    .min((prev - p).length() * 0.3)
                    .min((next - p).length() * 0.3);
                q.push((p + (prev - p).normalize() * bb, true));
                q.push((p + (next - p).normalize() * bb, false));
            } else {
                q.push((p, false));
            }
        }
        let m = q.len();
        let hw = w * 0.5;
        let xi = (hw - b).max(0.0);
        let c3 = Vec3::new(0.0, cen.y, cen.x);
        let p3 = |x: f32, v: Vec2| Vec3::new(x, v.y, v.x);
        // Sides.
        for i in 0..m {
            let (a, cut) = q[i];
            let (c, _) = q[(i + 1) % m];
            self.quad_out(
                [p3(-xi, a), p3(xi, a), p3(xi, c), p3(-xi, c)],
                c3,
                mt,
                if cut { 1.0 } else { 0.0 },
            );
        }
        if b <= 0.0 {
            for sx in [-1.0f32, 1.0] {
                let nn = Vec3::X * sx;
                for i in 0..m {
                    let a = q[i].0;
                    let c = q[(i + 1) % m].0;
                    self.tri_out(
                        p3(sx * hw, cen),
                        p3(sx * hw, a),
                        p3(sx * hw, c),
                        nn,
                        [cen, a, c],
                        mt,
                        0.0,
                    );
                }
            }
            return;
        }
        // Inset ring for the caps (miter offset toward the inside).
        let mut inset = Vec::with_capacity(m);
        for i in 0..m {
            let p = q[i].0;
            let prev = q[(i + m - 1) % m].0;
            let next = q[(i + 1) % m].0;
            let in_n = |a: Vec2, c: Vec2| {
                let d = (c - a).normalize_or(Vec2::X);
                let mut nn = Vec2::new(-d.y, d.x);
                if nn.dot(cen - (a + c) * 0.5) < 0.0 {
                    nn = -nn;
                }
                nn
            };
            let n0 = in_n(prev, p);
            let n1 = in_n(p, next);
            let off = (n0 + n1) / (1.0 + n0.dot(n1)).max(0.3);
            inset.push(p + off * b * 0.7);
        }
        for sx in [-1.0f32, 1.0] {
            let nn = Vec3::X * sx;
            for i in 0..m {
                let a = inset[i];
                let c = inset[(i + 1) % m];
                self.tri_out(
                    p3(sx * hw, cen),
                    p3(sx * hw, a),
                    p3(sx * hw, c),
                    nn,
                    [cen, a, c],
                    mt,
                    0.0,
                );
                // Chamfer strip between the cap ring and the side ring.
                self.quad_out(
                    [
                        p3(sx * hw, a),
                        p3(sx * hw, c),
                        p3(sx * xi, q[(i + 1) % m].0),
                        p3(sx * xi, q[i].0),
                    ],
                    c3,
                    mt,
                    1.0,
                );
            }
        }
    }

    /// A chamfered box centred at `c`.
    pub fn cbox(&mut self, c: Vec3, size: Vec3, b: f32, mt: M) {
        let (hz, hy) = (size.z * 0.5, size.y * 0.5);
        let prof = [
            Vec2::new(-hz, -hy),
            Vec2::new(hz, -hy),
            Vec2::new(hz, hy),
            Vec2::new(-hz, hy),
        ];
        self.at(c, Quat::IDENTITY, |g| {
            g.prism(&prof, size.x, b.min(size.min_element() * 0.3), mt)
        });
    }
    /// A rotated chamfered box.
    pub fn cbox_r(&mut self, c: Vec3, rot: Quat, size: Vec3, b: f32, mt: M) {
        self.at(c, rot, |g| g.cbox(Vec3::ZERO, size, b, mt));
    }

    /// A cylinder along local X, centred at the origin, with chamfered rims.
    pub fn cyl_x(&mut self, r: f32, len: f32, seg: usize, b: f32, side: M, cap: M) {
        self.next_seed();
        let hl = len * 0.5;
        let b = b.min(r * 0.3).min(len * 0.3);
        let xi = hl - b;
        let ring = |a: f32, rr: f32| (a.cos() * rr, a.sin() * rr);
        let mut side_ring = Vec::new();
        for i in 0..=seg {
            let a = i as f32 / seg as f32 * std::f32::consts::TAU;
            let (y, z) = ring(a, r);
            let n = Vec3::new(0.0, a.cos(), a.sin());
            let u = a * r;
            let i0 = self.v(Vec3::new(-xi, y, z), n, Vec2::new(u, 0.0), side, 0.0);
            let i1 = self.v(Vec3::new(xi, y, z), n, Vec2::new(u, len), side, 0.0);
            side_ring.push((i0, i1));
        }
        for i in 0..seg {
            let (a0, a1) = side_ring[i];
            let (b0, b1) = side_ring[i + 1];
            self.idx.extend([a0, b0, b1, a0, b1, a1]);
        }
        for sx in [-1.0f32, 1.0] {
            let nn = Vec3::X * sx;
            let ci = self.v(Vec3::new(sx * hl, 0.0, 0.0), nn, Vec2::ZERO, cap, 0.0);
            let mut prev: Option<(u32, u32, u32)> = None;
            for i in 0..=seg {
                let a = i as f32 / seg as f32 * std::f32::consts::TAU;
                let (y, z) = ring(a, r - b);
                let (y2, z2) = ring(a, r);
                let ce = self.v(Vec3::new(sx * hl, y, z), nn, Vec2::new(y, z), cap, 0.0);
                let chn = (Vec3::new(0.0, a.cos(), a.sin()) + nn).normalize();
                let k0 = self.v(
                    Vec3::new(sx * hl, y, z),
                    chn,
                    Vec2::new(a * r, 0.0),
                    cap,
                    1.0,
                );
                let k1 = self.v(
                    Vec3::new(sx * xi, y2, z2),
                    chn,
                    Vec2::new(a * r, b),
                    cap,
                    1.0,
                );
                if let Some((pce, pk0, pk1)) = prev {
                    if sx > 0.0 {
                        self.idx.extend([ci, pce, ce, pk0, pk1, k1, pk0, k1, k0]);
                    } else {
                        self.idx.extend([ci, ce, pce, pk0, k1, pk1, pk0, k0, k1]);
                    }
                }
                prev = Some((ce, k0, k1));
            }
        }
    }

    /// A cylinder from a to b (radius r), with optional rim chamfer.
    pub fn rod(&mut self, a: Vec3, b: Vec3, r: f32, seg: usize, mt: M) {
        let d = b - a;
        let len = d.length();
        if len < 1e-4 {
            return;
        }
        let rot = Quat::from_rotation_arc(Vec3::X, d / len);
        self.at((a + b) * 0.5, rot, |g| {
            g.cyl_x(r, len, seg, r * 0.15, mt, mt)
        });
    }

    /// A surface of revolution round Y: profile (radius, y), bottom to top.
    pub fn lathe(&mut self, prof: &[Vec2], seg: usize, mt: M, edge_at: &[usize]) {
        self.next_seed();
        let n = prof.len();
        for j in 0..n - 1 {
            let (p0, p1) = (prof[j], prof[j + 1]);
            let d = p1 - p0;
            let nn2 = Vec2::new(d.y, -d.x).normalize_or(Vec2::Y);
            let e = if edge_at.contains(&j) { 1.0 } else { 0.0 };
            let mut ring = Vec::new();
            for i in 0..=seg {
                let a = i as f32 / seg as f32 * std::f32::consts::TAU;
                let (ca, sa) = (a.cos(), a.sin());
                let nrm = Vec3::new(ca * nn2.x, nn2.y, sa * nn2.x);
                let u = a * p0.x.max(p1.x);
                let i0 = self.v(
                    Vec3::new(ca * p0.x, p0.y, sa * p0.x),
                    nrm,
                    Vec2::new(u, 0.0),
                    mt,
                    e,
                );
                let i1 = self.v(
                    Vec3::new(ca * p1.x, p1.y, sa * p1.x),
                    nrm,
                    Vec2::new(u, d.length()),
                    mt,
                    e,
                );
                ring.push((i0, i1));
            }
            for i in 0..seg {
                let (a0, a1) = ring[i];
                let (b0, b1) = ring[i + 1];
                // Outward for a profile going up with radius > 0.
                self.idx.extend([a0, a1, b1, a0, b1, b0]);
            }
        }
    }

    /// A plain open tube from a to b (no caps, no chamfer): truss members.
    pub fn tube(&mut self, a: Vec3, b: Vec3, r: f32, seg: usize, mt: M) {
        let d = b - a;
        let len = d.length();
        if len < 1e-4 {
            return;
        }
        self.next_seed();
        let f = d / len;
        let u = if f.y.abs() > 0.9 {
            Vec3::X
        } else {
            f.cross(Vec3::Y).normalize()
        };
        let v = f.cross(u);
        let base = self.pos.len() as u32;
        for i in 0..=seg {
            let t = i as f32 / seg as f32 * std::f32::consts::TAU;
            let n = u * t.cos() + v * t.sin();
            self.v(a + n * r, n, Vec2::new(t * r, 0.0), mt, 0.0);
            self.v(b + n * r, n, Vec2::new(t * r, len), mt, 0.0);
        }
        for i in 0..seg as u32 {
            let (a0, a1, b0, b1) = (
                base + i * 2,
                base + i * 2 + 1,
                base + i * 2 + 2,
                base + i * 2 + 3,
            );
            self.idx.extend([a0, b0, b1, a0, b1, a1]);
        }
    }

    /// A hex bolt head on a surface at `p` facing `n`.
    pub fn bolt(&mut self, p: Vec3, n: Vec3, s: f32, mt: M) {
        let rot = Quat::from_rotation_arc(Vec3::X, n.normalize());
        self.at(p + n.normalize() * s * 0.25, rot, |g| {
            g.cyl_x(s, s * 0.5, 6, s * 0.2, mt, mt)
        });
    }
    pub fn bolt_row(&mut self, a: Vec3, b: Vec3, count: usize, n: Vec3, s: f32, mt: M) {
        for i in 0..count {
            let t = if count == 1 {
                0.5
            } else {
                i as f32 / (count - 1) as f32
            };
            self.bolt(a.lerp(b, t), n, s, mt);
        }
    }
    /// A weld bead along a seam.
    pub fn weld(&mut self, a: Vec3, b: Vec3, r: f32) {
        let mt = M {
            id: WELD,
            col: [0.18, 0.16, 0.15],
        };
        self.rod(a, b, r, 5, mt);
    }
    /// A hydraulic ram: barrel from a, chrome rod to b.
    pub fn ram(&mut self, a: Vec3, b: Vec3, r: f32, barrel: M) {
        let mid = a.lerp(b, 0.55);
        self.rod(a, mid, r, 12, barrel);
        self.rod(
            mid - (b - a).normalize() * 0.04,
            b,
            r * 0.55,
            10,
            M {
                id: CHROME,
                col: [0.8, 0.8, 0.8],
            },
        );
        self.rod(
            mid - (b - a).normalize() * 0.02,
            mid + (b - a).normalize() * 0.02,
            r * 1.15,
            12,
            barrel,
        );
    }

    /// A quad facing the given normal, centred at c, with half sizes along u and v.
    pub fn panel(&mut self, c: Vec3, u: Vec3, v: Vec3, n: Vec3, mt: M) {
        self.next_seed();
        self.quad_n([c - u - v, c + u - v, c + u + v, c - u + v], n, mt, 0.0);
    }

    /// A raw vertex (effects): uv1 zero, explicit colour with alpha.
    pub fn vtx(&mut self, p: Vec3, n: Vec3, uv: Vec2, col: [f32; 4]) -> u32 {
        let t = self.top();
        self.pos.push(t.transform_point3(p).to_array());
        self.nrm
            .push((Mat3::from_mat4(t) * n).normalize_or(Vec3::Y).to_array());
        self.uv.push(uv.to_array());
        self.uv1.push([0.0, 0.0]);
        self.col.push(col);
        (self.pos.len() - 1) as u32
    }
    pub fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.idx.extend([a, b, c]);
    }
    /// A raw quad (both sides drawn by double-sided materials).
    pub fn raw_quad(&mut self, p: [Vec3; 4], n: Vec3, col: [f32; 4]) {
        let uvs = [
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.0, 1.0),
        ];
        let i: Vec<u32> = (0..4).map(|k| self.vtx(p[k], n, uvs[k], col)).collect();
        self.idx.extend([i[0], i[1], i[2], i[0], i[2], i[3]]);
    }

    pub fn build(self) -> Mesh3 {
        Mesh3 {
            pos: self.pos,
            nrm: self.nrm,
            uv: self.uv,
            uv1: self.uv1,
            col: self.col,
            tangent: Vec::new(),
            idx: self.idx,
            gen_tangents: false,
        }
    }
}
