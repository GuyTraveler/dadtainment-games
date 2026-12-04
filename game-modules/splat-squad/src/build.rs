//! The town's static mesh builder: merges the town into a few meshes (one
//! draw each).
//!
//! Per vertex:
//! - colour rgb = the restored albedo; colour alpha packs the material kind,
//!   the landmark id and the baked ambient occlusion (town.wgsl unpacks it);
//! - uv = world-metre coordinates for the shader's procedural detail;
//! - uv1 = paint-atlas coordinates, projected onto the owning paint surface.
//!
//! Shapes: bevelled boxes (the bevel strips a little lighter: edge wear),
//! gable roofs, lathes, noise-displaced blobs (foliage), cylinders. Large
//! faces are subdivided so the baked AO has vertices to land on.
//!
//! Phone budget: bevels only where they read (small blocks are plain
//! boxes), AO cells of 1.6 m, and the comic ink outline (an inverted hull)
//! only for the primitives marked as silhouettes (building shells, roofs,
//! trees, the fountain), not every sill and slat.

use std::collections::HashMap;

use dadtainment_sdk::Vec2;
use dadtainment_sdk::scene3d::{Mesh3, Quat, Vec3};

use crate::paint::Surface;

pub const K_PLASTER: u32 = 0;
pub const K_STONE: u32 = 1;
pub const K_ROOF: u32 = 2;
pub const K_WOOD: u32 = 3;
pub const K_GLASS: u32 = 4;
pub const K_LEAF: u32 = 5;
pub const K_SKY: u32 = 6;
pub const K_METAL: u32 = 7;

/// Big quads are cut into cells about this size (for the baked AO).
const AO_CELL: f32 = 1.6;
/// Chamfers smaller than this are not worth their triangles.
const MIN_BEVEL: f32 = 0.02;

/// Colour alpha: (code + 0.02 + 0.95 ao) / 256, code = kind + 8 * landmark.
pub fn code_alpha(kind: u32, lm: u32, ao: f32) -> f32 {
    ((kind + 8 * lm) as f32 + 0.02 + ao.clamp(0.0, 1.0) * 0.95) / 256.0
}

/// Unpacks code_alpha (as the shader does): (kind, landmark, ao).
pub fn unpack_alpha(a: f32) -> (u32, u32, f32) {
    let c = a * 256.0;
    let code = c.floor() as u32;
    (
        code & 7,
        code >> 3,
        ((c.fract() - 0.02) / 0.95).clamp(0.0, 1.0),
    )
}

/// An oriented box: an ambient-occlusion occluder.
#[derive(Clone, Copy)]
pub struct Obb {
    pub c: Vec3,
    pub rot: Quat,
    pub h: Vec3,
    pub r: f32,
}

impl Obb {
    pub fn new(c: Vec3, rot: Quat, h: Vec3) -> Self {
        Obb {
            c,
            rot,
            h,
            r: h.length(),
        }
    }

    /// Ray o + t d (t in 0..maxd) against the box: the entry distance.
    fn hit(&self, o: Vec3, d: Vec3, maxd: f32) -> Option<f32> {
        let inv = self.rot.inverse();
        let lo = inv * (o - self.c);
        let ld = inv * d;
        let (mut t0, mut t1) = (0.0f32, maxd);
        for k in 0..3 {
            let (oo, dd, hh) = (lo[k], ld[k], self.h[k]);
            if dd.abs() < 1e-6 {
                if oo.abs() > hh {
                    return None;
                }
            } else {
                let (a, b) = ((-hh - oo) / dd, (hh - oo) / dd);
                let (a, b) = if a < b { (a, b) } else { (b, a) };
                t0 = t0.max(a);
                t1 = t1.min(b);
                if t0 > t1 {
                    return None;
                }
            }
        }
        Some(t0)
    }
}

/// How far the baked AO looks for occluders (metres).
const AO_REACH: f32 = 2.2;

/// AO occluders bucketed in a 4 m grid over the ground (each in every
/// cell its reach touches), so a vertex only tests its neighbours; and the
/// 12 ray directions (a cosine-ish spiral round +Z).
pub struct AoGrid {
    occ: Vec<Obb>,
    cells: HashMap<(i32, i32), Vec<usize>>,
    dirs: Vec<Vec3>,
    strength: f32,
}

impl AoGrid {
    const CELL: f32 = 4.0;

    fn cell(x: f32) -> i32 {
        (x / Self::CELL).floor() as i32
    }

    pub fn new(occ: Vec<Obb>, strength: f32) -> AoGrid {
        let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (i, o) in occ.iter().enumerate() {
            let r = o.r + AO_REACH;
            for gz in Self::cell(o.c.z - r)..=Self::cell(o.c.z + r) {
                for gx in Self::cell(o.c.x - r)..=Self::cell(o.c.x + r) {
                    cells.entry((gx, gz)).or_default().push(i);
                }
            }
        }
        let n = 12;
        let dirs = (0..n)
            .map(|i| {
                let t = (i as f32 + 0.5) / n as f32;
                let z = (1.0 - t).sqrt();
                let r = (1.0 - z * z).max(0.0).sqrt();
                let a = i as f32 * 2.399_963;
                Vec3::new(r * a.cos(), r * a.sin(), z)
            })
            .collect();
        AoGrid {
            occ,
            cells,
            dirs,
            strength,
        }
    }
}

/// What a face is made of: restored colour, material kind, landmark id and
/// the paint surface it projects onto (-1: none).
#[derive(Clone, Copy)]
pub struct Paint3 {
    pub color: Vec3,
    pub kind: u32,
    pub lm: u32,
    pub surf: i32,
}

pub fn p3(color: Vec3, kind: u32, lm: u32, surf: i32) -> Paint3 {
    Paint3 {
        color,
        kind,
        lm,
        surf,
    }
}

impl Paint3 {
    pub fn tint(self, k: f32) -> Paint3 {
        Paint3 {
            color: self.color * k,
            ..self
        }
    }
    pub fn on(self, surf: i32) -> Paint3 {
        Paint3 { surf, ..self }
    }
}

/// The world-metre uv for procedural detail: the plane the face mostly lies in.
fn plane_uv(p: Vec3, n: Vec3) -> Vec2 {
    let a = n.abs();
    if a.y >= a.x && a.y >= a.z {
        Vec2::new(p.x, p.z)
    } else if a.x >= a.z {
        Vec2::new(p.z, -p.y)
    } else {
        Vec2::new(p.x, -p.y)
    }
}

fn hash3(p: Vec3) -> f32 {
    ((p.dot(Vec3::new(12.9898, 78.233, 37.719))).sin() * 43758.545)
        .fract()
        .abs()
}

/// Smooth 3D value noise, 0..1.
pub fn vnoise3(p: Vec3) -> f32 {
    let i = p.floor();
    let f = p - i;
    let u = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let mut acc = 0.0;
    for dz in 0..2 {
        for dy in 0..2 {
            for dx in 0..2 {
                let o = Vec3::new(dx as f32, dy as f32, dz as f32);
                let w = (if dx == 1 { u.x } else { 1.0 - u.x })
                    * (if dy == 1 { u.y } else { 1.0 - u.y })
                    * (if dz == 1 { u.z } else { 1.0 - u.z });
                acc += w * hash3(i + o);
            }
        }
    }
    acc
}

fn key(p: Vec3) -> (i32, i32, i32) {
    (
        (p.x * 1000.0).round() as i32,
        (p.y * 1000.0).round() as i32,
        (p.z * 1000.0).round() as i32,
    )
}

/// A primitive's vertex range, whether its normals are smooth, and
/// whether it gets the ink outline.
struct Prim {
    a: usize,
    b: usize,
    smooth: bool,
    ink: bool,
}

#[derive(Default)]
pub struct Builder {
    pos: Vec<Vec3>,
    nrm: Vec<Vec3>,
    uv: Vec<Vec2>,
    surf: Vec<i32>,
    col: Vec<Vec3>,
    code: Vec<u32>,
    ao: Vec<f32>,
    idx: Vec<u32>,
    prims: Vec<Prim>,
    open: usize,
    /// New primitives get the ink outline (set around silhouettes).
    pub ink: bool,
    /// AO occluders made so far.
    pub occ: Vec<Obb>,
}

impl Builder {
    fn begin(&mut self) {
        self.open = self.pos.len();
    }

    fn end(&mut self, smooth: bool) {
        self.prims.push(Prim {
            a: self.open,
            b: self.pos.len(),
            smooth,
            ink: self.ink,
        });
    }

    fn vert(&mut self, p: Vec3, n: Vec3, m: Paint3) -> u32 {
        self.pos.push(p);
        self.nrm.push(n);
        self.uv.push(plane_uv(p, n));
        self.surf.push(m.surf);
        self.code.push(m.kind + 8 * m.lm);
        self.ao.push(1.0);
        self.col.push(m.color);
        (self.pos.len() - 1) as u32
    }

    /// Planar convex polygon, counter-clockwise seen from the front.
    fn poly_raw(&mut self, v: &[Vec3], m: Paint3) {
        let n = (v[1] - v[0]).cross(v[2] - v[0]).normalize_or_zero();
        self.poly_n(v, m, n);
    }

    fn poly_n(&mut self, v: &[Vec3], m: Paint3, n: Vec3) {
        if v.len() == 4 {
            let du = v[1].distance(v[0]).max(v[2].distance(v[3]));
            let dv = v[3].distance(v[0]).max(v[2].distance(v[1]));
            let nu = (du / AO_CELL).ceil().clamp(1.0, 16.0) as u32;
            let nv = (dv / AO_CELL).ceil().clamp(1.0, 16.0) as u32;
            if nu > 1 || nv > 1 {
                let base = self.pos.len() as u32;
                for j in 0..=nv {
                    for i in 0..=nu {
                        let (s, t) = (i as f32 / nu as f32, j as f32 / nv as f32);
                        let p = v[0].lerp(v[1], s).lerp(v[3].lerp(v[2], s), t);
                        self.vert(p, n, m);
                    }
                }
                let w = nu + 1;
                for j in 0..nv {
                    for i in 0..nu {
                        let a = base + j * w + i;
                        self.idx
                            .extend_from_slice(&[a, a + 1, a + w + 1, a, a + w + 1, a + w]);
                    }
                }
                return;
            }
        }
        let base = self.pos.len() as u32;
        for p in v {
            self.vert(*p, n, m);
        }
        for i in 1..v.len() as u32 - 1 {
            self.idx.extend_from_slice(&[base, base + i, base + i + 1]);
        }
    }

    /// A polygon facing `out` (its winding fixed up).
    fn poly_out(&mut self, v: &[Vec3], m: Paint3, out: Vec3) {
        let n = (v[1] - v[0]).cross(v[2] - v[0]);
        if n.dot(out) < 0.0 {
            let r: Vec<Vec3> = v.iter().rev().copied().collect();
            self.poly_n(&r, m, -n.normalize_or_zero());
        } else {
            self.poly_n(v, m, n.normalize_or_zero());
        }
    }

    pub fn poly(&mut self, v: &[Vec3], m: Paint3) {
        self.begin();
        self.poly_raw(v, m);
        self.end(false);
    }

    /// A box with paint per face (+X, -X, +Y, -Y, +Z, -Z).
    pub fn cuboid_faces(&mut self, c: Vec3, half: Vec3, rot: Quat, m: [Paint3; 6]) {
        self.begin();
        let corner = |sx: f32, sy: f32, sz: f32| c + rot * (half * Vec3::new(sx, sy, sz));
        let faces: [[(f32, f32, f32); 4]; 6] = [
            [(1., -1., 1.), (1., -1., -1.), (1., 1., -1.), (1., 1., 1.)],
            [
                (-1., -1., -1.),
                (-1., -1., 1.),
                (-1., 1., 1.),
                (-1., 1., -1.),
            ],
            [(-1., 1., 1.), (1., 1., 1.), (1., 1., -1.), (-1., 1., -1.)],
            [
                (-1., -1., -1.),
                (1., -1., -1.),
                (1., -1., 1.),
                (-1., -1., 1.),
            ],
            [(-1., -1., 1.), (1., -1., 1.), (1., 1., 1.), (-1., 1., 1.)],
            [
                (1., -1., -1.),
                (-1., -1., -1.),
                (-1., 1., -1.),
                (1., 1., -1.),
            ],
        ];
        for (f, mm) in faces.iter().zip(m.iter()) {
            let v: Vec<Vec3> = f.iter().map(|(x, y, z)| corner(*x, *y, *z)).collect();
            self.poly_raw(&v, *mm);
        }
        self.end(false);
        self.occ.push(Obb::new(c, rot, half));
    }

    pub fn cuboid(&mut self, c: Vec3, half: Vec3, rot: Quat, m: Paint3) {
        self.cuboid_faces(c, half, rot, [m; 6]);
    }

    /// A box with chamfer `ch` on every edge; the chamfers get a lighter
    /// "edge wear" tint, which reads as curvature. Small chamfers fall
    /// back to a plain box (budget).
    pub fn bevel(&mut self, c: Vec3, half: Vec3, rot: Quat, ch: f32, m: Paint3) {
        let ch = ch.min(half.min_element() * 0.45);
        if ch < MIN_BEVEL {
            self.cuboid(c, half, rot, m);
            return;
        }
        self.begin();
        let pt = |s: Vec3, a: usize| -> Vec3 {
            let mut l = (half - Vec3::splat(ch)) * s;
            l[a] = half[a] * s[a];
            c + rot * l
        };
        let ax = [Vec3::X, Vec3::Y, Vec3::Z];
        for a in 0..3 {
            for sgn in [1.0f32, -1.0] {
                let (b, cc) = ((a + 1) % 3, (a + 2) % 3);
                let quad: Vec<Vec3> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                    .iter()
                    .map(|(sb, sc)| {
                        let mut s = Vec3::ZERO;
                        s[a] = sgn;
                        s[b] = *sb;
                        s[cc] = *sc;
                        pt(s, a)
                    })
                    .collect();
                self.poly_out(&quad, m, rot * (ax[a] * sgn));
            }
        }
        let wear = m.tint(1.12);
        for a in 0..3 {
            let (b, cc) = ((a + 1) % 3, (a + 2) % 3);
            for sa in [1.0f32, -1.0] {
                for sb in [1.0f32, -1.0] {
                    let mut s0 = Vec3::ZERO;
                    s0[a] = sa;
                    s0[b] = sb;
                    s0[cc] = -1.0;
                    let mut s1 = s0;
                    s1[cc] = 1.0;
                    self.poly_out(
                        &[pt(s0, a), pt(s0, b), pt(s1, b), pt(s1, a)],
                        wear,
                        rot * (ax[a] * sa + ax[b] * sb),
                    );
                }
            }
        }
        for sx in [1.0f32, -1.0] {
            for sy in [1.0f32, -1.0] {
                for sz in [1.0f32, -1.0] {
                    let s = Vec3::new(sx, sy, sz);
                    self.poly_out(&[pt(s, 0), pt(s, 1), pt(s, 2)], wear, rot * s);
                }
            }
        }
        self.end(false);
        self.occ.push(Obb::new(c, rot, half));
    }

    /// A gable roof over a rectangle centred at `c` (eaves at c.y), ridge
    /// along local X.
    #[allow(clippy::too_many_arguments)]
    pub fn gable_roof(
        &mut self,
        c: Vec3,
        hx: f32,
        hz: f32,
        rise: f32,
        rot: Quat,
        slope: Paint3,
        slope_b: Paint3,
        gable: Paint3,
    ) {
        self.begin();
        let p = |x: f32, y: f32, z: f32| c + rot * Vec3::new(x, y, z);
        self.poly_raw(
            &[
                p(-hx, 0., hz),
                p(hx, 0., hz),
                p(hx, rise, 0.),
                p(-hx, rise, 0.),
            ],
            slope,
        );
        self.poly_raw(
            &[
                p(hx, 0., -hz),
                p(-hx, 0., -hz),
                p(-hx, rise, 0.),
                p(hx, rise, 0.),
            ],
            slope_b,
        );
        self.poly_raw(&[p(hx, 0., hz), p(hx, 0., -hz), p(hx, rise, 0.)], gable);
        self.poly_raw(&[p(-hx, 0., -hz), p(-hx, 0., hz), p(-hx, rise, 0.)], gable);
        self.end(false);
        self.occ.push(Obb::new(
            c + rot * Vec3::Y * rise * 0.4,
            rot,
            Vec3::new(hx, rise * 0.4, hz * 0.7),
        ));
    }

    /// Tile courses on a roof slope: one stepped lip per course (two thin
    /// quads), which gives the eaves and gables a real stepped edge. (The
    /// round-2 demo used a bevelled strip per course: 4x the triangles.)
    pub fn tile_courses(
        &mut self,
        eave_mid: Vec3,
        along: Vec3,
        up_slope: Vec3,
        width: f32,
        course: f32,
        m: Paint3,
    ) {
        let a = along.normalize();
        let up = up_slope.normalize();
        let mut out = a.cross(up).normalize();
        if out.y < 0.0 {
            out = -out;
        }
        let n = (up_slope.length() / course).ceil() as usize;
        for i in 0..n {
            let base = eave_mid + up * (i as f32 * course) + out * 0.02;
            let k = 0.88 + 0.16 * hash3(base);
            let lip = 0.06;
            let (l, r) = (base - a * width * 0.5, base + a * width * 0.5);
            // The course's face, then its lower lip standing out.
            self.poly_out(
                &[
                    l,
                    r,
                    r + up * course + out * lip,
                    l + up * course + out * lip,
                ],
                m.tint(k),
                out,
            );
            self.poly_out(&[l, r, r + out * lip, l + out * lip], m.tint(k * 0.7), -up);
        }
    }

    pub fn pyramid(&mut self, c: Vec3, hx: f32, hz: f32, h: f32, m: Paint3) {
        self.begin();
        let t = c + Vec3::Y * h;
        let a = c + Vec3::new(-hx, 0., hz);
        let b = c + Vec3::new(hx, 0., hz);
        let cc = c + Vec3::new(hx, 0., -hz);
        let d = c + Vec3::new(-hx, 0., -hz);
        self.poly_raw(&[a, b, t], m);
        self.poly_raw(&[b, cc, t], m);
        self.poly_raw(&[cc, d, t], m);
        self.poly_raw(&[d, a, t], m);
        self.end(false);
    }

    /// A surface of revolution around +Y through `c`: profile (radius, height).
    pub fn lathe(&mut self, c: Vec3, prof: &[(f32, f32)], seg: u32, m: Paint3) {
        self.begin();
        let base = self.pos.len() as u32;
        let np = prof.len();
        for i in 0..=seg {
            let a = i as f32 / seg as f32 * std::f32::consts::TAU;
            let d = Vec3::new(a.cos(), 0.0, a.sin());
            for j in 0..np {
                let (jn, jp) = ((j + 1).min(np - 1), j.saturating_sub(1));
                let (dr, dy) = (prof[jn].0 - prof[jp].0, prof[jn].1 - prof[jp].1);
                let n = (d * dy - Vec3::Y * dr).normalize_or_zero();
                self.vert(c + d * prof[j].0 + Vec3::Y * prof[j].1, n, m);
            }
        }
        let w = np as u32;
        for i in 0..seg {
            for j in 0..w - 1 {
                let a = base + i * w + j;
                let b = a + w;
                self.idx.extend_from_slice(&[a, a + 1, b, b, a + 1, b + 1]);
            }
        }
        self.end(true);
        let rmax = prof.iter().map(|p| p.0).fold(0.0, f32::max);
        let (y0, y1) = (
            prof.iter().map(|p| p.1).fold(f32::MAX, f32::min),
            prof.iter().map(|p| p.1).fold(f32::MIN, f32::max),
        );
        self.occ.push(Obb::new(
            c + Vec3::Y * (y0 + y1) * 0.5,
            Quat::IDENTITY,
            Vec3::new(rmax * 0.8, (y1 - y0) * 0.5, rmax * 0.8),
        ));
    }

    /// A cylinder along `axis` from `c`; smooth sides, optional flat cap.
    #[allow(clippy::too_many_arguments)]
    pub fn cylinder_axis(
        &mut self,
        c: Vec3,
        axis: Vec3,
        r0: f32,
        r1: f32,
        h: f32,
        seg: u32,
        m: Paint3,
        cap: bool,
    ) {
        self.begin();
        let rot = Quat::from_rotation_arc(Vec3::Y, axis.normalize());
        let base = self.pos.len() as u32;
        for i in 0..=seg {
            let a = i as f32 / seg as f32 * std::f32::consts::TAU;
            let d = Vec3::new(a.cos(), 0.0, a.sin());
            let n = rot * (d + Vec3::Y * ((r0 - r1) / h)).normalize();
            self.vert(c + rot * (d * r0), n, m);
            self.vert(c + rot * (d * r1 + Vec3::Y * h), n, m);
        }
        for i in 0..seg {
            let (a, b) = (base + i * 2, base + i * 2 + 2);
            self.idx.extend_from_slice(&[a, a + 1, b, b, a + 1, b + 1]);
        }
        if cap {
            let top: Vec<Vec3> = (0..seg)
                .rev()
                .map(|i| {
                    let a = i as f32 / seg as f32 * std::f32::consts::TAU;
                    c + rot * Vec3::new(a.cos() * r1, h, a.sin() * r1)
                })
                .collect();
            self.poly_raw(&top, m);
        }
        self.end(true);
    }

    pub fn cylinder(&mut self, c: Vec3, r: f32, h: f32, seg: u32, m: Paint3) {
        self.cylinder_axis(c, Vec3::Y, r, r, h, seg, m, true);
    }

    pub fn sphere(&mut self, c: Vec3, r: Vec3, rings: u32, segs: u32, m: Paint3) {
        self.blob(c, r, rings, segs, 0.0, 1.0, m);
    }

    /// A noise-displaced ellipsoid (foliage clumps, hills), smooth normals.
    #[allow(clippy::too_many_arguments)]
    pub fn blob(
        &mut self,
        c: Vec3,
        r: Vec3,
        rings: u32,
        segs: u32,
        amp: f32,
        freq: f32,
        m: Paint3,
    ) {
        self.begin();
        let base = self.pos.len() as u32;
        for j in 0..=rings {
            let th = j as f32 / rings as f32 * std::f32::consts::PI;
            for i in 0..=segs {
                let ph = (i % segs) as f32 / segs as f32 * std::f32::consts::TAU;
                let d = Vec3::new(th.sin() * ph.cos(), th.cos(), th.sin() * ph.sin());
                let k = if amp > 0.0 {
                    1.0 + amp
                        * (vnoise3(d * freq + c * 0.37) * 2.0 - 1.0
                            + 0.5 * (vnoise3(d * freq * 2.3 + c) - 0.5))
                } else {
                    1.0
                };
                self.vert(c + d * r * k, (d / r).normalize(), m);
            }
        }
        let w = segs + 1;
        let i0 = self.idx.len();
        for j in 0..rings {
            for i in 0..segs {
                let a = base + j * w + i;
                let b = a + w;
                self.idx.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
            }
        }
        if amp > 0.0 {
            // Normals from the displaced surface (the seam shares positions).
            let n0 = base as usize;
            let mut acc = vec![Vec3::ZERO; self.pos.len() - n0];
            for t in self.idx[i0..].chunks(3) {
                let (a, b, cc) = (t[0] as usize, t[1] as usize, t[2] as usize);
                let f = (self.pos[b] - self.pos[a]).cross(self.pos[cc] - self.pos[a]);
                for v in [a, b, cc] {
                    acc[v - n0] += f;
                }
            }
            let mut by_pos: HashMap<(i32, i32, i32), Vec3> = HashMap::new();
            for (k, a) in acc.iter().enumerate() {
                *by_pos.entry(key(self.pos[n0 + k])).or_default() += *a;
            }
            for k in 0..acc.len() {
                let s = by_pos[&key(self.pos[n0 + k])];
                let s = if s.dot(self.pos[n0 + k] - c) < 0.0 {
                    -s
                } else {
                    s
                };
                self.nrm[n0 + k] = s.normalize_or_zero();
            }
        }
        self.end(true);
        self.occ.push(Obb::new(c, Quat::IDENTITY, r * 0.8));
    }

    /// Per-vertex ambient occlusion against oriented boxes and the ground
    /// (all at once: tests; the game bakes a range a frame, `bake_range`).
    pub fn bake_ao(&mut self, occ: &[Obb], strength: f32) {
        let grid = AoGrid::new(occ.to_vec(), strength);
        self.bake_range(&grid, 0, self.pos.len());
    }

    pub fn vertex_count(&self) -> usize {
        self.pos.len()
    }

    /// Bakes the AO of vertices `from..to`: 12 hemisphere rays, 2.2 m reach.
    pub fn bake_range(&mut self, grid: &AoGrid, from: usize, to: usize) {
        let empty = Vec::new();
        for v in from..to.min(self.pos.len()) {
            let n = self.nrm[v];
            let p = self.pos[v] + n * 0.03;
            let rot = Quat::from_rotation_arc(Vec3::Z, n);
            let near: Vec<&Obb> = grid
                .cells
                .get(&(AoGrid::cell(p.x), AoGrid::cell(p.z)))
                .unwrap_or(&empty)
                .iter()
                .map(|&i| &grid.occ[i])
                .filter(|o| o.c.distance(p) < o.r + AO_REACH)
                .collect();
            let mut shut = 0.0;
            for d in &grid.dirs {
                let d = rot * *d;
                let mut best = AO_REACH;
                if d.y < -1e-3 && p.y > -0.01 {
                    best = best.min(p.y / -d.y);
                }
                for o in &near {
                    if let Some(t) = o.hit(p, d, best) {
                        best = best.min(t);
                    }
                }
                if best < AO_REACH {
                    shut += 1.0 - best / AO_REACH;
                }
            }
            self.ao[v] = (1.0 - shut / grid.dirs.len() as f32 * grid.strength).clamp(0.15, 1.0);
        }
    }

    pub fn tri_count(&self) -> usize {
        self.idx.len() / 3
    }

    /// Triangles that get the ink outline.
    pub fn ink_tri_count(&self) -> usize {
        self.prims
            .iter()
            .filter(|p| p.ink)
            .map(|p| {
                self.idx
                    .iter()
                    .filter(|&&i| (i as usize) >= p.a && (i as usize) < p.b)
                    .count()
                    / 3
            })
            .sum()
    }

    /// The finished mesh (uv1 from the paint surfaces; colour alpha packs
    /// kind, landmark and AO).
    pub fn finish(&self, surfaces: &[Surface]) -> Mesh3 {
        let mut m = Mesh3::new();
        m.pos = self.pos.iter().map(|p| p.to_array()).collect();
        m.nrm = self.nrm.iter().map(|n| n.to_array()).collect();
        m.uv = self.uv.iter().map(|u| u.to_array()).collect();
        m.uv1 = (0..self.pos.len())
            .map(|i| match self.surf[i] {
                s if s < 0 => [-1.0, -1.0],
                s => {
                    let sf = &surfaces[s as usize];
                    sf.uv(sf.local(self.pos[i]).0).to_array()
                }
            })
            .collect();
        m.col = (0..self.pos.len())
            .map(|i| {
                let c = self.col[i];
                let code = self.code[i];
                [
                    c.x,
                    c.y,
                    c.z,
                    ((code as f32) + 0.02 + self.ao[i] * 0.95) / 256.0,
                ]
            })
            .collect();
        m.idx = self.idx.clone();
        m
    }

    fn normal_sums(&self, a: usize, b: usize) -> HashMap<(i32, i32, i32), Vec3> {
        let mut uniq: HashMap<(i32, i32, i32), Vec<Vec3>> = HashMap::new();
        for i in a..b {
            let e = uniq.entry(key(self.pos[i])).or_default();
            if !e.iter().any(|n| n.dot(self.nrm[i]) > 0.999) {
                e.push(self.nrm[i]);
            }
        }
        uniq.into_iter()
            .map(|(k, v)| (k, v.iter().copied().sum()))
            .collect()
    }

    /// The comic ink outline: the inked primitives inflated by `d` along
    /// their (summed) normals, winding reversed so the inside shows. Drawn
    /// unlit black with ordinary back-face culling.
    pub fn outline(&self, d: f32) -> Mesh3 {
        let mut m = Mesh3::new();
        for p in self.prims.iter().filter(|p| p.ink) {
            let base = m.pos.len() as u32;
            let sums = if p.smooth {
                HashMap::new()
            } else {
                self.normal_sums(p.a, p.b)
            };
            for i in p.a..p.b {
                let off = if p.smooth {
                    self.nrm[i]
                } else {
                    let s = sums[&key(self.pos[i])];
                    if s.length() > 1.8 {
                        s.normalize() * 1.6
                    } else {
                        s
                    }
                };
                m.pos.push((self.pos[i] + off * d).to_array());
                m.nrm.push(self.nrm[i].to_array());
            }
            for t in self.idx.chunks(3) {
                if (t[0] as usize) >= p.a && (t[0] as usize) < p.b {
                    let r = |i: u32| i - p.a as u32 + base;
                    m.idx.extend_from_slice(&[r(t[0]), r(t[2]), r(t[1])]);
                }
            }
        }
        m
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colour_alpha_round_trips_kind_landmark_and_ao() {
        for (kind, lm, ao) in [(0, 0, 1.0), (7, 8, 0.15), (5, 3, 0.5), (2, 15, 0.9)] {
            let (k, l, a) = unpack_alpha(code_alpha(kind, lm, ao));
            assert_eq!((k, l), (kind, lm));
            assert!((a - ao).abs() < 0.01, "{a} vs {ao}");
        }
    }

    #[test]
    fn small_bevels_are_plain_boxes() {
        let m = p3(Vec3::ONE, K_STONE, 0, -1);
        let mut b = Builder::default();
        b.bevel(Vec3::ZERO, Vec3::splat(0.2), Quat::IDENTITY, 0.01, m);
        assert_eq!(b.tri_count(), 12);
        let mut b = Builder::default();
        b.bevel(Vec3::ZERO, Vec3::splat(0.5), Quat::IDENTITY, 0.06, m);
        assert_eq!(b.tri_count(), 6 * 2 + 12 * 2 + 8);
    }

    #[test]
    fn ao_darkens_a_corner_and_not_open_ground() {
        let m = p3(Vec3::ONE, K_STONE, 0, -1);
        let mut b = Builder::default();
        b.poly(
            &[
                Vec3::new(-5.0, 0.0, 5.0),
                Vec3::new(5.0, 0.0, 5.0),
                Vec3::new(5.0, 0.0, -5.0),
                Vec3::new(-5.0, 0.0, -5.0),
            ],
            m,
        );
        let wall = [Obb::new(
            Vec3::new(0.0, 2.0, -5.5),
            Quat::IDENTITY,
            Vec3::new(5.0, 2.0, 0.5),
        )];
        b.bake_ao(&wall, 1.3);
        let near = (0..b.pos.len())
            .filter(|&i| b.pos[i].z < -4.0)
            .map(|i| b.ao[i])
            .fold(1.0, f32::min);
        let open = (0..b.pos.len())
            .filter(|&i| b.pos[i].z > 4.0)
            .map(|i| b.ao[i])
            .fold(0.0, f32::max);
        assert!(near < 0.8 && open > 0.99, "near {near} open {open}");
    }

    #[test]
    fn the_outline_covers_only_inked_primitives_and_faces_inward() {
        let m = p3(Vec3::ONE, K_STONE, 0, -1);
        let mut b = Builder::default();
        b.cuboid(Vec3::ZERO, Vec3::splat(0.5), Quat::IDENTITY, m);
        b.ink = true;
        b.cuboid(
            Vec3::new(5.0, 0.0, 0.0),
            Vec3::splat(0.5),
            Quat::IDENTITY,
            m,
        );
        let o = b.outline(0.05);
        assert_eq!(o.idx.len() / 3, 12);
        // Reversed winding: the first face's normal from its triangle points in.
        let p = |i: u32| Vec3::from(o.pos[i as usize]);
        let n = (p(o.idx[1]) - p(o.idx[0])).cross(p(o.idx[2]) - p(o.idx[0]));
        assert!(n.dot(Vec3::from(o.nrm[o.idx[0] as usize])) < 0.0);
    }
}
