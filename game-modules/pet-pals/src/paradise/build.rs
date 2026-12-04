//! The paradise's world, built once (when Pet Paradise is chosen on the
//! title) from soft shapes in the Cosy look's language: rounded, pastel,
//! a soft cocoa-and-leaf outline on the big shapes (inverted hulls), one
//! gentle highlight (assets/shaders/paradise.wgsl), a little wind in the
//! leaves, the flowers and the grass, and distance haze that melts the far
//! hills into the sky.
//!
//! The meadow in 12 m chunks (each a handful of merged meshes, so the
//! engine culls what's out of view and a frame draws a few dozen
//! batches): the ground (lawn, sandy paths, flower-bed soil, the pond's
//! and the stream's beds), the toon shapes (trees, hedges, the bridge, the
//! tunnels, the ball pit, the burrow, the nest, the blanket's basket), their
//! outlines, flat details (petals, lily pads, the gingham) and soft
//! see-through ones (shadows under the trees). The water (pond and stream)
//! is one mesh with its own shader (assets/shaders/water.wgsl), the sky a
//! dome (assets/shaders/sky.wgsl).
//!
//! Vertex colour: rgb the paint, alpha the wind (0 still, 1 the most).

use std::collections::BTreeMap;

use dadtainment_sdk::scene3d::{Mesh3, Quat, Vec3};
use dadtainment_sdk::{Color, Vec2};

use super::map;
use crate::cosy::hex;
use crate::mesh::Part;

pub const CHUNK: f32 = 12.0;
/// Beyond this from the middle, scenery goes in coarser chunks.
const NEAR_FIELD: f32 = 40.0;
const FAR_CHUNK: f32 = 60.0;

/// One chunk's meshes.
#[derive(Default, Clone)]
pub struct Chunk {
    pub ground: Part,
    pub toon: Part,
    /// The outlines' hulls (Cosy only).
    pub ink: Part,
    pub flat: Part,
    pub blend: Part,
}

impl Chunk {
    pub fn parts(&self) -> [&Part; 5] {
        [&self.ground, &self.toon, &self.ink, &self.flat, &self.blend]
    }

    /// Its meshes for a look, merged by material (three draws): the Cosy
    /// look's flat paint (the ground, the outlines, the details), its toon
    /// shapes, and the see-through; the Fluffy look's lit ground and
    /// shapes, the flat details (no outlines), and the see-through.
    pub fn merged(&self, cosy: bool) -> [Part; 3] {
        let mut a = self.ground.clone();
        let b = if cosy {
            a.add(&self.ink);
            a.add(&self.flat);
            self.toon.clone()
        } else {
            a.add(&self.toon);
            self.flat.clone()
        };
        [a, b, self.blend.clone()]
    }

    /// Its bounds (world).
    #[cfg(test)]
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for p in self.parts() {
            for q in &p.m.pos {
                lo = lo.min(Vec3::from(*q));
                hi = hi.max(Vec3::from(*q));
            }
        }
        (lo, hi)
    }

    /// Triangles drawn (with or without the outlines).
    #[cfg(test)]
    pub fn tris(&self, ink: bool) -> usize {
        self.parts()
            .iter()
            .enumerate()
            .filter(|(i, _)| ink || *i != 2)
            .map(|(_, p)| p.m.idx.len() / 3)
            .sum()
    }
}

pub struct World {
    pub chunks: Vec<Chunk>,
    pub water: Part,
    pub sky: Mesh3,
}

fn lin(c: Color, wind: f32) -> [f32; 4] {
    let mut l = c.to_linear_array();
    l[3] = wind;
    l
}

fn mixc(a: Color, b: Color, t: f32) -> Color {
    dadtainment_sdk::mix(a, b, t.clamp(0.0, 1.0))
}

fn sstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn hash(i: u32) -> f32 {
    let mut h = i.wrapping_mul(0x9e37_79b9) ^ 0x85eb_ca6b;
    h = (h ^ (h >> 15)).wrapping_mul(0xc2b2_ae35);
    ((h ^ (h >> 13)) & 0xffff) as f32 / 65535.0
}

/// Smooth value noise on the ground (0..1).
fn noise(p: Vec2) -> f32 {
    let i = p.floor();
    let f = p - i;
    let u = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let h = |x: f32, y: f32| {
        hash(
            (x as i32 as u32).wrapping_mul(73_856_093) ^ (y as i32 as u32).wrapping_mul(19_349_663),
        )
    };
    let a = h(i.x, i.y);
    let b = h(i.x + 1.0, i.y);
    let c = h(i.x, i.y + 1.0);
    let d = h(i.x + 1.0, i.y + 1.0);
    a + (b - a) * u.x + (c - a) * u.y + (a - b - c + d) * u.x * u.y
}

/// The inverted hull of a part (its outline), keeping each vertex's wind.
fn hull(p: &Part, w: f32, c: Color) -> Part {
    let mut h = p.clone();
    let col = c.to_linear_array();
    for ((q, n), k) in h.m.pos.iter_mut().zip(&p.m.nrm).zip(h.m.col.iter_mut()) {
        *q = (Vec3::from(*q) + Vec3::from(*n) * w).to_array();
        *k = [col[0], col[1], col[2], k[3]];
    }
    for t in h.m.idx.chunks_exact_mut(3) {
        t.swap(1, 2);
    }
    h
}

fn vert(p: &mut Part, pos: Vec3, n: Vec3, col: [f32; 4]) -> u32 {
    p.m.pos.push(pos.to_array());
    p.m.nrm.push(n.to_array());
    p.m.uv.push([0.0, 0.0]);
    p.m.uv1.push([0.0, 0.0]);
    p.m.col.push(col);
    (p.m.pos.len() - 1) as u32
}

/// The world being built, chunk by chunk.
#[derive(Default)]
struct B {
    chunks: BTreeMap<(i32, i32), Chunk>,
}

fn key(p: Vec3) -> (i32, i32) {
    if p.x.abs().max(p.z.abs()) > NEAR_FIELD {
        (
            1000 + (p.x / FAR_CHUNK).floor() as i32,
            1000 + (p.z / FAR_CHUNK).floor() as i32,
        )
    } else {
        ((p.x / CHUNK).floor() as i32, (p.z / CHUNK).floor() as i32)
    }
}

impl B {
    fn at(&mut self, p: Vec3) -> &mut Chunk {
        self.chunks.entry(key(p)).or_default()
    }

    /// A soft rounded toon shape, outlined in `line`.
    #[allow(clippy::too_many_arguments)]
    fn ell(
        &mut self,
        c: Vec3,
        r: Vec3,
        rot: Quat,
        col: Color,
        seg: u32,
        line: Option<(Color, f32)>,
        wind: f32,
    ) {
        let mut p = Part::new();
        let l = lin(col, 0.0);
        let rings = (seg / 2 + 1).max(4);
        // (Wind rises towards the top of the shape.)
        p.ellipsoid(c, r, rot, seg, rings, |d, _| {
            [l[0], l[1], l[2], wind * (0.5 + 0.5 * d.y).clamp(0.0, 1.0)]
        });
        self.shape(c, p, line);
    }

    fn shape(&mut self, at: Vec3, p: Part, line: Option<(Color, f32)>) {
        let ch = self.at(at);
        if let Some((lc, w)) = line {
            ch.ink.add(&hull(&p, w, lc));
        }
        ch.toon.add(&p);
    }

    /// A rounded bar along a path (a trunk, a rail, a reed).
    #[allow(clippy::too_many_arguments)]
    fn bar(
        &mut self,
        path: &[Vec3],
        r: f32,
        seg: u32,
        col: Color,
        line: Option<(Color, f32)>,
        wind: (f32, f32),
    ) {
        let mut p = Part::new();
        let l = lin(col, 0.0);
        // (A long path is dense enough already: no smoothing between.)
        let steps = if path.len() >= 8 { 1 } else { 2 };
        p.tube(
            path,
            seg,
            steps,
            |_| r,
            |t, _| [l[0], l[1], l[2], wind.0 + (wind.1 - wind.0) * t],
        );
        self.shape(path[path.len() / 2], p, line);
    }

    /// A stretch of hedge along a path: a leafy band, bumpy on top.
    fn hedge(&mut self, path: &[Vec3], k: u32) {
        let line = Some((hex(0x5E9C6B), 0.035));
        for (layer, (y, r, bumps)) in [(0.5f32, 0.62f32, 0.12f32), (1.0, 0.45, 0.2)]
            .into_iter()
            .enumerate()
        {
            let pts: Vec<Vec3> = path.iter().map(|p| *p + Vec3::Y * y).collect();
            let n = pts.len() as f32;
            let mut part = Part::new();
            let (a, b) = (hex(0x8ACB86), hex(0x74BC7E));
            part.tube(
                &pts,
                7,
                1,
                |t| r + bumps * ((t * n * 0.9 + layer as f32 * 0.5 + k as f32).sin()).abs(),
                |t, _| {
                    let c = mixc(a, b, hash(k * 31 + (t * n) as u32));
                    lin(c, 0.12 + 0.1 * layer as f32)
                },
            );
            self.shape(pts[pts.len() / 2], part, line);
        }
    }

    /// A flat fan lying on the ground (a lily pad, a petal), unlit.
    fn disc(&mut self, c: Vec3, r: Vec2, rot: f32, col: Color, seg: u32, wind: f32, blend: bool) {
        let ch = self.at(c);
        let part = if blend { &mut ch.blend } else { &mut ch.flat };
        let l = lin(col, wind);
        let mid = vert(part, c, Vec3::Y, l);
        let first = part.m.pos.len() as u32;
        for i in 0..seg {
            let a = i as f32 / seg as f32 * std::f32::consts::TAU;
            let q = Vec2::from_angle(rot).rotate(Vec2::new(a.cos() * r.x, a.sin() * r.y));
            vert(part, c + Vec3::new(q.x, 0.0, q.y), Vec3::Y, l);
        }
        for i in 0..seg {
            part.m.idx.extend([mid, first + (i + 1) % seg, first + i]);
        }
    }

    /// A soft round shadow on the ground (see-through).
    fn shadow(&mut self, c: Vec3, r: Vec2, a: f32) {
        let ch = self.at(c);
        let col = hex(0x5E8C64).to_linear_array();
        let rings = 4;
        let seg = 20;
        let first = ch.blend.m.pos.len() as u32;
        for j in 0..=rings {
            let t = j as f32 / rings as f32;
            for i in 0..seg {
                let ang = i as f32 / seg as f32 * std::f32::consts::TAU;
                let k = (1.0 - t * t).powi(2);
                vert(
                    &mut ch.blend,
                    c + Vec3::new(ang.cos() * r.x * t, 0.0, ang.sin() * r.y * t),
                    Vec3::Y,
                    [col[0], col[1], col[2], a * k],
                );
            }
        }
        for j in 0..rings {
            for i in 0..seg {
                let (p, q) = (first + j * seg + i, first + j * seg + (i + 1) % seg);
                ch.blend.m.idx.extend([p, q, p + seg, q, q + seg, p + seg]);
            }
        }
    }

    // ---- the things in the meadow ---------------------------------------------------------

    /// A lollipop tree: a soft trunk, a round crown of three or four
    /// puffs, pink blossoms; the shade under it. `far`: lighter, no
    /// outline (the ring beyond the hedges).
    fn tree(&mut self, at: Vec2, s: f32, crown: Color, far: bool, k: u32) {
        let base = Vec3::new(at.x, 0.0, at.y);
        let line = if far {
            None
        } else {
            Some((hex(0x6E9C79), 0.035 * s))
        };
        let trunk_line = if far {
            None
        } else {
            Some((hex(0xA97F64), 0.03 * s))
        };
        let seg = if far { 6 } else { 8 };
        let lean = (hash(k * 7) - 0.5) * 0.25;
        // A soft, sturdy trunk, wider at its foot.
        let mut trunk = Part::new();
        let l = lin(hex(0xE2BFA4), 0.0);
        trunk.tube(
            &[
                base - Vec3::Y * 0.05,
                base + Vec3::new(lean * 0.5 * s, 1.0 * s, 0.0),
                base + Vec3::new(lean * s, 2.0 * s, 0.0),
            ],
            seg.min(10),
            2,
            |t| (0.27 - 0.07 * t) * s,
            |t, _| [l[0], l[1], l[2], 0.05 * t],
        );
        self.shape(base + Vec3::Y * s, trunk, trunk_line);
        let top = base + Vec3::new(lean * s, 2.2 * s, 0.0);
        let puffs = [
            (Vec3::new(0.0, 0.85, 0.0), 1.25),
            (Vec3::new(-0.85, 0.2, 0.2), 0.95),
            (Vec3::new(0.85, 0.25, -0.15), 0.95),
            (Vec3::new(0.1, 0.1, 0.8), 0.9),
            (Vec3::new(-0.1, 0.25, -0.8), 0.9),
        ];
        let n = if far { 2 } else { 4 };
        for (i, (o, r)) in puffs.into_iter().take(n).enumerate() {
            let shade = 0.94 + 0.12 * hash(k * 13 + i as u32);
            let c = dadtainment_sdk::shade(crown, shade);
            self.ell(
                top + o * s,
                Vec3::new(r, r * 0.85, r) * s,
                Quat::IDENTITY,
                c,
                seg + 2,
                line,
                0.35,
            );
        }
        if !far {
            // Blossoms dotted over the crown.
            for i in 0..6u32 {
                let a = hash(k * 31 + i) * std::f32::consts::TAU;
                let y = 0.2 + 1.1 * hash(k * 37 + i);
                let p = top + Vec3::new(a.cos() * 1.2, y, a.sin() * 1.2) * s;
                self.ell(
                    p,
                    Vec3::splat(0.14 * s),
                    Quat::IDENTITY,
                    hex(0xFFC2D1),
                    5,
                    None,
                    0.4,
                );
            }
            self.shadow(
                base + Vec3::new(0.3, 0.012, 0.3),
                Vec2::new(2.6, 2.3) * s,
                0.28,
            );
        }
    }

    /// A hedge bush: a few leafy puffs.
    fn bush(&mut self, at: Vec2, s: f32, k: u32) {
        let base = Vec3::new(at.x, 0.0, at.y);
        let g = mixc(hex(0x8ACB86), hex(0x74BC7E), hash(k));
        for i in 0..3 {
            let o = Vec3::new(
                (i as f32 - 1.0) * 0.55,
                0.45 + 0.15 * hash(k * 3 + i),
                0.15 * (hash(k * 5 + i) - 0.5),
            ) * s;
            let r = (0.6 + 0.2 * hash(k * 11 + i)) * s;
            self.ell(
                base + o,
                Vec3::new(r, r * 0.8, r * 0.85),
                Quat::IDENTITY,
                dadtainment_sdk::shade(g, 0.95 + 0.1 * hash(k + i)),
                9,
                Some((hex(0x5E9C6B), 0.03)),
                0.15,
            );
        }
    }

    /// A little flower in the grass: petals round a yellow middle (flat).
    fn flower(&mut self, at: Vec3, s: f32, petal: Color) {
        for k in 0..5 {
            let a = k as f32 * 1.2566;
            self.disc(
                at + Vec3::new(a.cos() * 0.055 * s, 0.0, a.sin() * 0.055 * s),
                Vec2::new(0.05, 0.035) * s,
                a,
                petal,
                5,
                0.6,
                false,
            );
        }
        self.disc(
            at + Vec3::Y * 0.004,
            Vec2::splat(0.03 * s),
            0.0,
            hex(0xFFD86A),
            5,
            0.6,
            false,
        );
    }

    /// A tulip on its stem (the flower beds).
    fn tulip(&mut self, at: Vec3, h: f32, col: Color) {
        self.bar(
            &[at, at + Vec3::Y * h],
            0.014,
            3,
            hex(0x6FB563),
            None,
            (0.0, 0.8),
        );
        self.ell(
            at + Vec3::Y * (h + 0.05),
            Vec3::new(0.065, 0.085, 0.065),
            Quat::IDENTITY,
            col,
            5,
            None,
            0.9,
        );
    }

    /// A grass tuft: three blades (two-sided), swaying.
    fn tuft(&mut self, at: Vec3, s: f32, k: u32) {
        let ch = self.at(at);
        let base = hex(0x7FC777).to_linear_array();
        let tip = hex(0xC2EBA0).to_linear_array();
        for b in 0..3 {
            let a = hash(k * 3 + b) * std::f32::consts::PI;
            let d = Vec3::new(a.cos(), 0.0, a.sin()) * 0.05 * s;
            let lean = Vec3::new(hash(k * 7 + b) - 0.5, 0.0, hash(k * 9 + b) - 0.5) * 0.12 * s;
            let top = at + Vec3::Y * (0.16 + 0.1 * hash(k + b)) * s + lean;
            let n = d.cross(top - at).normalize_or_zero();
            for side in [1.0f32, -1.0] {
                let i0 = vert(
                    &mut ch.flat,
                    at - d,
                    n * side,
                    [base[0], base[1], base[2], 0.0],
                );
                let i1 = vert(
                    &mut ch.flat,
                    at + d,
                    n * side,
                    [base[0], base[1], base[2], 0.0],
                );
                let i2 = vert(&mut ch.flat, top, n * side, [tip[0], tip[1], tip[2], 1.0]);
                if side > 0.0 {
                    ch.flat.m.idx.extend([i0, i1, i2]);
                } else {
                    ch.flat.m.idx.extend([i0, i2, i1]);
                }
            }
        }
    }
}

// ---- the ground -------------------------------------------------------------------------

/// The ground's shape: the pond's and the stream's beds dip under the water.
pub fn ground_height(p: Vec2) -> f32 {
    let r = map::pond_r(p);
    let pond = if r < 1.05 {
        -map::POND_DEPTH * sstep(1.02, 0.55, r)
    } else {
        0.0
    };
    let sd = map::stream_dist(p);
    let stream = -0.3 * sstep(map::STREAM_HALF + 0.15, map::STREAM_HALF * 0.35, sd);
    pond.min(stream)
}

/// The ground's paint at p.
fn ground_color(p: Vec2) -> Color {
    let n = noise(p * 0.45) * 0.6 + noise(p * 1.7) * 0.4;
    let lawn_a = hex(0xB4E39C);
    let lawn_b = hex(0x97D58A);
    let mut c = mixc(lawn_a, lawn_b, n);
    // Sunny patches and the trees' shade.
    c = mixc(
        c,
        hex(0xD3F0B4),
        sstep(0.62, 0.8, noise(p * 0.18 + Vec2::splat(7.0))) * 0.55,
    );
    for (t, s) in map::TREES {
        let d = p.distance(t + Vec2::new(0.3, 0.3)) / (2.5 * s);
        c = mixc(c, hex(0x80C07E), sstep(1.0, 0.4, d) * 0.45);
    }
    // Beyond the hedges, lighter (the haze carries on from there).
    let park = ((p - map::PARK_C) / map::PARK_R).length();
    c = mixc(c, hex(0xC6EBB0), sstep(1.0, 1.3, park));
    // Paths of soft sand.
    let path = map::PATHS
        .iter()
        .map(|l| map::to_line(p, l).0)
        .fold(f32::MAX, f32::min);
    c = mixc(
        c,
        mixc(hex(0xF4E2BE), hex(0xEBD3A8), noise(p * 2.0)),
        sstep(map::PATH_HALF + 0.12, map::PATH_HALF - 0.12, path),
    );
    // The flower beds' soil.
    for (b, r) in map::BEDS {
        let e = ((p - b) / r).length();
        c = mixc(c, hex(0xC9977B), sstep(1.02, 0.9, e));
    }
    // The burrow's bare earth round its mound.
    c = mixc(
        c,
        hex(0xD8B08A),
        sstep(2.6, 1.6, p.distance(map::BURROW)) * 0.8,
    );
    // The pond: a sandy beach on its east shore, a ring of sand all round,
    // then its bed deepening to teal.
    let r = map::pond_r(p);
    let east = sstep(-2.0, 2.0, p.x - map::POND_C.x - 1.5);
    let sand = sstep(1.12 + 0.3 * east, 0.98, r);
    c = mixc(c, mixc(hex(0xF6E6C4), hex(0xEED9B0), noise(p * 3.0)), sand);
    c = mixc(
        c,
        mixc(hex(0x8DD3CB), hex(0x55AFBB), sstep(0.95, 0.4, r)),
        sstep(1.0, 0.9, r),
    );
    // The stream's bed and banks.
    let sd = map::stream_dist(p);
    c = mixc(
        c,
        hex(0xEEDDB6),
        sstep(map::STREAM_HALF + 0.55, map::STREAM_HALF + 0.15, sd),
    );
    c = mixc(
        c,
        hex(0x6BBFC0),
        sstep(map::STREAM_HALF + 0.05, map::STREAM_HALF * 0.5, sd),
    );
    c
}

impl B {
    /// The ground of one chunk (key), `step` metres a cell.
    fn ground(&mut self, kx: i32, kz: i32, step: f32) {
        let ch = self.chunks.entry((kx, kz)).or_default();
        let n = (CHUNK / step).round() as u32;
        let x0 = kx as f32 * CHUNK;
        let z0 = kz as f32 * CHUNK;
        let first = ch.ground.m.pos.len() as u32;
        for j in 0..=n {
            for i in 0..=n {
                let p = Vec2::new(x0 + i as f32 * step, z0 + j as f32 * step);
                let y = ground_height(p);
                // The normal from the height's slope.
                let e = 0.2;
                let dx =
                    ground_height(p + Vec2::new(e, 0.0)) - ground_height(p - Vec2::new(e, 0.0));
                let dz =
                    ground_height(p + Vec2::new(0.0, e)) - ground_height(p - Vec2::new(0.0, e));
                let nrm = Vec3::new(-dx, 2.0 * e, -dz).normalize();
                vert(
                    &mut ch.ground,
                    Vec3::new(p.x, y, p.y),
                    nrm,
                    lin(ground_color(p), 0.0),
                );
            }
        }
        for j in 0..n {
            for i in 0..n {
                let a = first + j * (n + 1) + i;
                ch.ground
                    .m
                    .idx
                    .extend([a, a + n + 1, a + 1, a + 1, a + n + 1, a + n + 2]);
            }
        }
    }
}

/// The ground beyond the chunks: a wide ring out to the horizon.
fn far_ground(b: &mut B) {
    let ch = b.chunks.entry((2000, 2000)).or_default();
    let seg = 48;
    let rings = [
        (36.0f32, 36.0f32),
        (60.0, 60.0),
        (120.0, 120.0),
        (260.0, 260.0),
    ];
    let first = ch.ground.m.pos.len() as u32;
    for (rx, rz) in rings {
        for i in 0..seg {
            let a = i as f32 / seg as f32 * std::f32::consts::TAU;
            let p = Vec2::new(a.cos() * rx, a.sin() * rz);
            let c = mixc(hex(0xC6EBB0), hex(0xD8F2C4), sstep(36.0, 140.0, rx));
            vert(
                &mut ch.ground,
                Vec3::new(p.x, -0.02, p.y),
                Vec3::Y,
                lin(c, 0.0),
            );
        }
    }
    for r in 0..rings.len() as u32 - 1 {
        for i in 0..seg {
            let a = first + r * seg + i;
            let b2 = first + r * seg + (i + 1) % seg;
            ch.ground
                .m
                .idx
                .extend([a, b2, a + seg, b2, b2 + seg, a + seg]);
        }
    }
}

// ---- the places ---------------------------------------------------------------------------

fn pond_and_stream(b: &mut B) -> Part {
    let mut water = Part::new();
    let y = map::WATER_Y;
    // The pond: rings from the middle (alpha: 1 in the middle, 0 at the shore).
    let seg = 56;
    let rings = 6;
    let first = water.m.pos.len() as u32;
    vert(
        &mut water,
        Vec3::new(map::POND_C.x, y, map::POND_C.y),
        Vec3::Y,
        [1.0, 1.0, 1.0, 1.0],
    );
    for j in 1..=rings {
        let t = j as f32 / rings as f32;
        for i in 0..seg {
            let a = i as f32 / seg as f32 * std::f32::consts::TAU;
            let p = map::POND_C
                + Vec2::new(a.cos() * map::POND_R.x, a.sin() * map::POND_R.y) * t * 1.03;
            vert(
                &mut water,
                Vec3::new(p.x, y, p.y),
                Vec3::Y,
                [1.0, 1.0, 1.0, (1.0 - t).max(0.0).powf(0.7)],
            );
        }
    }
    for i in 0..seg {
        water
            .m
            .idx
            .extend([first, first + 1 + (i + 1) % seg, first + 1 + i]);
    }
    for j in 0..rings - 1 {
        for i in 0..seg {
            let a = first + 1 + j * seg + i;
            let c = first + 1 + j * seg + (i + 1) % seg;
            water.m.idx.extend([a, c, a + seg, c, c + seg, a + seg]);
        }
    }
    // The stream: a ribbon along its line (alpha across it).
    let pts = crate::mesh::smooth3(&map::STREAM.map(|p| Vec3::new(p.x, y, p.y)), 6);
    let first = water.m.pos.len() as u32;
    for (k, p) in pts.iter().enumerate() {
        let d = (pts[(k + 1).min(pts.len() - 1)] - pts[k.saturating_sub(1)]).normalize_or(Vec3::X);
        let side = Vec3::new(-d.z, 0.0, d.x);
        for (s, a) in [(-1.0f32, 0.0f32), (-0.45, 0.8), (0.45, 0.8), (1.0, 0.0)] {
            vert(
                &mut water,
                *p + side * s * (map::STREAM_HALF + 0.15),
                Vec3::Y,
                [1.0, 1.0, 1.0, a],
            );
        }
    }
    for k in 0..pts.len() as u32 - 1 {
        for s in 0..3 {
            let a = first + k * 4 + s;
            water.m.idx.extend([a, a + 1, a + 4, a + 1, a + 5, a + 4]);
        }
    }
    // Lily pads and their flowers, reeds and cattails round the shore.
    for i in 0..9u32 {
        let a = hash(i * 17 + 3) * std::f32::consts::TAU;
        let r = 0.45 + 0.4 * hash(i * 29 + 1);
        let p = map::POND_C + Vec2::new(a.cos() * map::POND_R.x, a.sin() * map::POND_R.y) * r;
        let s = 0.28 + 0.14 * hash(i * 5);
        b.disc(
            Vec3::new(p.x, y + 0.012, p.y),
            Vec2::splat(s),
            a,
            mixc(hex(0x7CCB7A), hex(0x92D68A), hash(i)),
            10,
            0.0,
            false,
        );
        if i % 3 == 0 {
            for k in 0..6 {
                let q = Vec3::new(p.x, y + 0.05, p.y)
                    + Vec3::new((k as f32 * 1.05).cos(), 0.5, (k as f32 * 1.05).sin()) * 0.07;
                b.ell(
                    q,
                    Vec3::new(0.05, 0.035, 0.03),
                    Quat::from_rotation_y(-(k as f32) * 1.05),
                    hex(0xFFC9D8),
                    6,
                    None,
                    0.0,
                );
            }
            b.ell(
                Vec3::new(p.x, y + 0.08, p.y),
                Vec3::splat(0.035),
                Quat::IDENTITY,
                hex(0xFFE07A),
                6,
                None,
                0.0,
            );
        }
    }
    for i in 0..26u32 {
        let a = std::f32::consts::PI * (0.55 + 1.5 * hash(i * 13 + 7));
        let p = map::POND_C
            + Vec2::new(
                a.cos() * (map::POND_R.x + 0.15),
                a.sin() * (map::POND_R.y + 0.15),
            );
        if p.distance(map::NEST) < 1.5 || map::to_line(p, &map::STREAM).0 < 2.0 {
            continue;
        }
        let h = 0.6 + 0.4 * hash(i);
        let base = Vec3::new(p.x, -0.05, p.y);
        let lean = Vec3::new(hash(i * 3) - 0.5, 0.0, hash(i * 7) - 0.5) * 0.15;
        b.bar(
            &[base, base + Vec3::Y * h + lean],
            0.016,
            4,
            hex(0x8DBF6A),
            None,
            (0.0, 0.7),
        );
        if i % 2 == 0 {
            b.ell(
                base + Vec3::Y * (h - 0.05) + lean,
                Vec3::new(0.035, 0.1, 0.035),
                Quat::IDENTITY,
                hex(0x9B6A4A),
                6,
                None,
                0.7,
            );
        }
    }
    // Pebbles and a little sandcastle on the beach.
    for i in 0..10u32 {
        let p = map::POND_C
            + Vec2::new(
                map::POND_R.x + 0.4 + 0.8 * hash(i * 3),
                (hash(i * 11) - 0.5) * 4.0,
            );
        b.ell(
            Vec3::new(p.x, 0.02, p.y),
            Vec3::new(0.09, 0.05, 0.07) * (0.7 + 0.6 * hash(i)),
            Quat::from_rotation_y(hash(i * 5) * 3.0),
            mixc(hex(0xE5DCCF), hex(0xC9C2D6), hash(i * 2)),
            7,
            None,
            0.0,
        );
    }
    let castle = Vec3::new(
        map::POND_C.x + map::POND_R.x + 1.1,
        0.0,
        map::POND_C.y + 1.6,
    );
    for (o, r) in [
        (Vec3::new(0.0, 0.12, 0.0), 0.2f32),
        (Vec3::new(0.18, 0.08, 0.12), 0.12),
        (Vec3::new(-0.16, 0.08, 0.1), 0.12),
    ] {
        b.ell(
            castle + o,
            Vec3::new(r, r * 0.9, r),
            Quat::IDENTITY,
            hex(0xF1D9A8),
            8,
            Some((hex(0xC9A577), 0.012)),
            0.0,
        );
    }
    water
}

fn bridge(b: &mut B) {
    let d = map::BRIDGE_DIR.normalize();
    let n = Vec2::new(-d.y, d.x);
    let wood = hex(0xE8B98A);
    let rail = hex(0xF6D7B0);
    let line = Some((hex(0xA97B5A), 0.018));
    // The deck: planks along the arch.
    let planks = 13;
    for i in 0..planks {
        let u = (i as f32 + 0.5) / planks as f32 * 2.0 - 1.0;
        let along = u * map::BRIDGE_HALF_LEN;
        let p = map::BRIDGE_C + d * along;
        let y = map::ground_y(p) - 0.05;
        let slope = -2.0 * map::BRIDGE_RISE * u / map::BRIDGE_HALF_LEN;
        let rot = Quat::from_rotation_y(-d.x.atan2(-d.y)) * Quat::from_rotation_x(slope.atan());
        let shade = 0.95 + 0.1 * hash(i as u32);
        let mut part = Part::new();
        let half = Vec3::new(
            map::BRIDGE_HALF_W,
            0.04,
            map::BRIDGE_HALF_LEN / planks as f32 * 0.92,
        );
        part.ellipsoid(
            Vec3::ZERO,
            half * Vec3::new(1.0, 1.0, 1.0),
            Quat::IDENTITY,
            8,
            4,
            |_, _| lin(dadtainment_sdk::shade(wood, shade), 0.0),
        );
        // Squared off: the ellipsoid flattened into a plank.
        for q in part.m.pos.iter_mut() {
            let v = Vec3::from(*q);
            let s = Vec3::new(
                v.x.signum() * (v.x.abs() / half.x).powf(0.35) * half.x,
                v.y,
                v.z.signum() * (v.z.abs() / half.z).powf(0.35) * half.z,
            );
            *q = (rot * s + Vec3::new(p.x, y, p.y)).to_array();
        }
        for q in part.m.nrm.iter_mut() {
            *q = (rot * Vec3::from(*q)).to_array();
        }
        b.shape(Vec3::new(p.x, y, p.y), part, line);
    }
    // Rails on posts each side, following the arch.
    for side in [-1.0f32, 1.0] {
        let pts: Vec<Vec3> = (0..=10)
            .map(|i| {
                let u = i as f32 / 10.0 * 2.0 - 1.0;
                let p = map::BRIDGE_C
                    + d * u * (map::BRIDGE_HALF_LEN + 0.1)
                    + n * side * (map::BRIDGE_HALF_W - 0.05);
                Vec3::new(p.x, map::ground_y(p).max(0.1) + 0.62, p.y)
            })
            .collect();
        b.bar(&pts, 0.045, 8, rail, line, (0.0, 0.0));
        for i in [0, 3, 7, 10] {
            let top = pts[i];
            b.bar(
                &[Vec3::new(top.x, 0.0, top.z), top],
                0.055,
                8,
                wood,
                line,
                (0.0, 0.0),
            );
            b.ell(
                top + Vec3::Y * 0.05,
                Vec3::splat(0.08),
                Quat::IDENTITY,
                rail,
                8,
                line,
                0.0,
            );
        }
    }
}

fn play_area(b: &mut B) {
    let line = Some((hex(0x6E5450), 0.02));
    // The ball pit: a soft round rim, full of coloured balls.
    let c = map::BALL_PIT;
    let rim: Vec<Vec3> = (0..=28)
        .map(|i| {
            let a = i as f32 / 28.0 * std::f32::consts::TAU;
            Vec3::new(
                c.x + a.cos() * map::BALL_PIT_R,
                0.28,
                c.y + a.sin() * map::BALL_PIT_R,
            )
        })
        .collect();
    b.bar(&rim, 0.17, 10, hex(0x8AC7F0), line, (0.0, 0.0));
    b.disc(
        Vec3::new(c.x, 0.05, c.y),
        Vec2::splat(map::BALL_PIT_R),
        0.0,
        hex(0x9AD3FF),
        20,
        0.0,
        false,
    );
    let cols = [
        hex(0xFF9FB2),
        hex(0xFFE07A),
        hex(0x9AD3FF),
        hex(0xC9B3E6),
        hex(0xA8E6CF),
        hex(0xFFB98A),
    ];
    for i in 0..34u32 {
        let a = hash(i * 7 + 1) * std::f32::consts::TAU;
        let r = (map::BALL_PIT_R - 0.18) * hash(i * 13 + 5).sqrt();
        let y = 0.14 + 0.1 * hash(i * 3);
        b.ell(
            Vec3::new(c.x + a.cos() * r, y, c.y + a.sin() * r),
            Vec3::splat(0.12),
            Quat::IDENTITY,
            cols[i as usize % 6],
            6,
            None,
            0.0,
        );
    }
    // Two striped tunnels (half rings with thickness).
    for (k, (tc, ang)) in map::TUNNELS.into_iter().enumerate() {
        let d = Vec2::from_angle(ang);
        let (ca, cb) = if k == 0 {
            (hex(0xFF9FB2), hex(0xFFF1DC))
        } else {
            (hex(0x9AD3FF), hex(0xFFFDF8))
        };
        let mut part = Part::new();
        let steps = 10;
        let around = 12;
        for outer in [true, false] {
            let r = map::TUNNEL_R + if outer { 0.05 } else { 0.0 };
            let first = part.m.pos.len() as u32;
            for i in 0..=steps {
                let u = i as f32 / steps as f32 - 0.5;
                let stripe = if ((u + 0.5) * 6.0) as i32 % 2 == 0 {
                    ca
                } else {
                    cb
                };
                for j in 0..=around {
                    let a = j as f32 / around as f32 * std::f32::consts::PI;
                    let off = Vec2::new(-d.y, d.x) * a.cos() * r;
                    let p = tc + d * u * map::TUNNEL_LEN + off;
                    let nrm = (Vec3::new(-d.y, 0.0, d.x) * a.cos() + Vec3::Y * a.sin())
                        * if outer { 1.0 } else { -1.0 };
                    vert(
                        &mut part,
                        Vec3::new(p.x, a.sin() * r, p.y),
                        nrm,
                        lin(stripe, 0.0),
                    );
                }
            }
            let row = around + 1;
            for i in 0..steps {
                for j in 0..around {
                    let a = first + i * row + j;
                    if outer {
                        part.m
                            .idx
                            .extend([a, a + row, a + 1, a + 1, a + row, a + row + 1]);
                    } else {
                        part.m
                            .idx
                            .extend([a, a + 1, a + row, a + 1, a + row + 1, a + row]);
                    }
                }
            }
        }
        // Soft rims at each end.
        for e in [-0.5f32, 0.5] {
            let pts: Vec<Vec3> = (0..=12)
                .map(|j| {
                    let a = j as f32 / 12.0 * std::f32::consts::PI;
                    let p = tc
                        + d * e * map::TUNNEL_LEN
                        + Vec2::new(-d.y, d.x) * a.cos() * (map::TUNNEL_R + 0.025);
                    Vec3::new(p.x, a.sin() * (map::TUNNEL_R + 0.025), p.y)
                })
                .collect();
            b.bar(&pts, 0.05, 6, ca, line, (0.0, 0.0));
        }
        b.shape(Vec3::new(tc.x, 0.2, tc.y), part, None);
        b.shadow(Vec3::new(tc.x, 0.01, tc.y), Vec2::new(1.3, 0.7), 0.18);
    }
    // An agility hoop on two posts, and a basket of toys.
    let hoop = Vec2::new(10.2, 6.6);
    let ring: Vec<Vec3> = (0..=24)
        .map(|i| {
            let a = i as f32 / 24.0 * std::f32::consts::TAU;
            Vec3::new(hoop.x + a.cos() * 0.45, 0.75 + a.sin() * 0.45, hoop.y)
        })
        .collect();
    b.bar(&ring, 0.04, 8, hex(0xFFE07A), line, (0.0, 0.0));
    for s in [-1.0f32, 1.0] {
        b.bar(
            &[
                Vec3::new(hoop.x + s * 0.55, 0.0, hoop.y),
                Vec3::new(hoop.x + s * 0.55, 1.25, hoop.y),
            ],
            0.045,
            8,
            hex(0xFFFDF8),
            line,
            (0.0, 0.0),
        );
    }
    let basket = Vec3::new(14.6, 0.0, 2.6);
    b.ell(
        basket + Vec3::Y * 0.2,
        Vec3::new(0.38, 0.22, 0.3),
        Quat::IDENTITY,
        hex(0xE7B98B),
        12,
        line,
        0.0,
    );
    for (o, col) in [
        (Vec3::new(-0.12, 0.42, 0.0), hex(0xFF9FB2)),
        (Vec3::new(0.12, 0.43, 0.06), hex(0x9AD3FF)),
        (Vec3::new(0.0, 0.46, -0.1), hex(0xFFE07A)),
    ] {
        b.ell(
            basket + o,
            Vec3::splat(0.12),
            Quat::IDENTITY,
            col,
            8,
            None,
            0.0,
        );
    }
}

fn burrow(b: &mut B) {
    let c = map::BURROW;
    let base = Vec3::new(c.x, 0.0, c.y);
    // A grassy mound, earth showing round its holes.
    b.ell(
        base + Vec3::new(0.0, -0.15, -0.5),
        Vec3::new(1.3, 0.75, 1.0),
        Quat::IDENTITY,
        hex(0x9DD48C),
        16,
        Some((hex(0x5E9C6B), 0.03)),
        0.0,
    );
    for (o, r) in [
        (Vec2::new(0.0, 0.3), 0.36f32),
        (Vec2::new(-0.85, 0.05), 0.2),
        (Vec2::new(0.8, 0.1), 0.18),
    ] {
        let p = base + Vec3::new(o.x, 0.04, o.y);
        b.ell(
            p,
            Vec3::new(r * 1.25, r * 0.55, r * 0.9),
            Quat::IDENTITY,
            hex(0xC99A72),
            10,
            None,
            0.0,
        );
        b.disc(
            p + Vec3::new(0.0, r * 0.4, 0.06),
            Vec2::new(r, r * 0.6),
            0.0,
            hex(0x4A3530),
            12,
            0.0,
            false,
        );
    }
    for i in 0..8u32 {
        let a = hash(i * 3 + 2) * std::f32::consts::TAU;
        let p = base + Vec3::new(a.cos() * 1.5, 0.0, a.sin() * 1.2);
        b.tuft(p, 1.4, 500 + i);
    }
    // A carrot patch beside it.
    for i in 0..5 {
        let p = base + Vec3::new(1.7 + 0.3 * i as f32, 0.0, 0.9 + 0.12 * (i % 2) as f32);
        b.bar(
            &[p, p + Vec3::new(0.0, 0.22, 0.03)],
            0.03,
            4,
            hex(0x7CC46E),
            None,
            (0.0, 0.8),
        );
        b.ell(
            p + Vec3::Y * 0.03,
            Vec3::new(0.05, 0.04, 0.05),
            Quat::IDENTITY,
            hex(0xFF9A4D),
            6,
            None,
            0.0,
        );
    }
}

fn nest(b: &mut B) {
    let c = map::NEST;
    let base = Vec3::new(c.x, 0.0, c.y);
    // A soft straw bowl with a twiggy rim.
    b.ell(
        base + Vec3::Y * 0.02,
        Vec3::new(0.55, 0.12, 0.5),
        Quat::IDENTITY,
        hex(0xF2D58A),
        14,
        None,
        0.0,
    );
    let rim: Vec<Vec3> = (0..=24)
        .map(|i| {
            let a = i as f32 / 24.0 * std::f32::consts::TAU;
            base + Vec3::new(a.cos() * 0.55, 0.12 + 0.02 * (a * 5.0).sin(), a.sin() * 0.5)
        })
        .collect();
    b.bar(
        &rim,
        0.09,
        8,
        hex(0xC49A6C),
        Some((hex(0x8E6A4A), 0.015)),
        (0.0, 0.0),
    );
    for i in 0..10u32 {
        let a = hash(i * 7) * std::f32::consts::TAU;
        let p = base + Vec3::new(a.cos() * 0.58, 0.16, a.sin() * 0.52);
        let d = Vec3::new(-a.sin(), 0.1, a.cos()) * 0.18;
        b.bar(&[p - d, p + d], 0.012, 4, hex(0x9B7A55), None, (0.0, 0.0));
    }
    b.shadow(base + Vec3::Y * 0.01, Vec2::new(0.8, 0.7), 0.2);
}

fn picnic(b: &mut B) {
    let c = map::PICNIC;
    // The gingham blanket (unlit, like the visits' garden).
    let ch = b.at(Vec3::new(c.x, 0.0, c.y));
    let (w, d) = (3.0f32, 2.4f32);
    let (nx, nz) = (30u32, 24u32);
    let first = ch.flat.m.pos.len() as u32;
    for j in 0..=nz {
        for i in 0..=nx {
            let (x, z) = (
                -w * 0.5 + w * i as f32 / nx as f32,
                -d * 0.5 + d * j as f32 / nz as f32,
            );
            let cx = ((x / 0.2).floor() as i32).rem_euclid(2);
            let cz = ((z / 0.2).floor() as i32).rem_euclid(2);
            let col = match cx + cz {
                0 => hex(0xFFFDF8),
                1 => hex(0xF9B8C4),
                _ => hex(0xF28FA2),
            };
            // A soft rumple.
            let y = 0.012 + 0.006 * (x * 5.0).sin() * (z * 4.0).cos();
            vert(
                &mut ch.flat,
                Vec3::new(c.x + x, y, c.y + z),
                Vec3::Y,
                lin(col, 0.0),
            );
        }
    }
    for j in 0..nz {
        for i in 0..nx {
            let a = first + j * (nx + 1) + i;
            ch.flat
                .m
                .idx
                .extend([a, a + nx + 1, a + 1, a + 1, a + nx + 1, a + nx + 2]);
        }
    }
    let line = Some((hex(0x6E5450), 0.015));
    let basket = Vec3::new(c.x + 1.2, 0.0, c.y - 0.9);
    b.ell(
        basket + Vec3::Y * 0.17,
        Vec3::new(0.32, 0.18, 0.24),
        Quat::IDENTITY,
        hex(0xE2B07E),
        12,
        line,
        0.0,
    );
    let handle: Vec<Vec3> = (0..=10)
        .map(|i| {
            let a = i as f32 / 10.0 * std::f32::consts::PI;
            basket + Vec3::new(a.cos() * 0.26, 0.3 + a.sin() * 0.22, 0.0)
        })
        .collect();
    b.bar(&handle, 0.025, 6, hex(0xC98F5E), line, (0.0, 0.0));
    // Cupcakes and a jug of lemonade.
    for (k, o) in [
        Vec3::new(-0.6, 0.0, -0.4),
        Vec3::new(-0.2, 0.0, -0.55),
        Vec3::new(0.5, 0.0, 0.3),
    ]
    .into_iter()
    .enumerate()
    {
        let p = Vec3::new(c.x, 0.02, c.y) + o;
        b.ell(
            p + Vec3::Y * 0.04,
            Vec3::new(0.06, 0.05, 0.06),
            Quat::IDENTITY,
            hex(0xE8B58A),
            8,
            line,
            0.0,
        );
        b.ell(
            p + Vec3::Y * 0.1,
            Vec3::new(0.065, 0.045, 0.065),
            Quat::IDENTITY,
            [hex(0xFFC9D8), hex(0xFFF1DC), hex(0xC9B3E6)][k],
            8,
            line,
            0.0,
        );
        b.ell(
            p + Vec3::Y * 0.15,
            Vec3::splat(0.018),
            Quat::IDENTITY,
            hex(0xF2556F),
            6,
            None,
            0.0,
        );
    }
    let jug = Vec3::new(c.x + 0.2, 0.02, c.y - 0.2);
    b.ell(
        jug + Vec3::Y * 0.13,
        Vec3::new(0.09, 0.14, 0.09),
        Quat::IDENTITY,
        hex(0xFFF3A8),
        10,
        line,
        0.0,
    );
}

fn beds(b: &mut B) {
    let cols = [
        hex(0xFF8FA8),
        hex(0xFFC2D1),
        hex(0xFFE07A),
        hex(0xC9B3E6),
        hex(0xFFFFFF),
        hex(0xFFA97A),
    ];
    for (k, (c, r)) in map::BEDS.into_iter().enumerate() {
        // A low stone edge.
        let pts: Vec<Vec3> = (0..=24)
            .map(|i| {
                let a = i as f32 / 24.0 * std::f32::consts::TAU;
                Vec3::new(c.x + a.cos() * r.x * 1.02, 0.05, c.y + a.sin() * r.y * 1.02)
            })
            .collect();
        b.bar(
            &pts,
            0.07,
            5,
            hex(0xEDE3D8),
            Some((hex(0xB8A898), 0.012)),
            (0.0, 0.0),
        );
        let n = (r.x * r.y * 6.5) as u32;
        for i in 0..n {
            let h = (k as u32) * 1000 + i;
            let a = hash(h * 3) * std::f32::consts::TAU;
            let rr = hash(h * 7 + 1).sqrt() * 0.85;
            let p = Vec3::new(c.x + a.cos() * r.x * rr, 0.0, c.y + a.sin() * r.y * rr);
            b.tulip(
                p,
                0.18 + 0.14 * hash(h * 11),
                cols[(k + i as usize) % cols.len()],
            );
        }
    }
}

fn hedges_and_beyond(b: &mut B) {
    // The hedge all round the park, in stretches (a gap in the south where
    // the path comes in, and a bush either side of it).
    let gap = 0.075;
    let start = std::f32::consts::FRAC_PI_2 + gap;
    let span = std::f32::consts::TAU - 2.0 * gap;
    let stretches = 10;
    for s in 0..stretches {
        let pts: Vec<Vec3> = (0..=14)
            .map(|i| {
                let a = start + span * (s as f32 + i as f32 / 14.0) / stretches as f32;
                let p = map::PARK_C
                    + Vec2::new(a.cos() * map::PARK_R.x, a.sin() * map::PARK_R.y) * 1.03;
                Vec3::new(p.x, 0.0, p.y)
            })
            .collect();
        b.hedge(&pts, s);
    }
    for (i, x) in [-1.9f32, 1.9].into_iter().enumerate() {
        b.bush(
            Vec2::new(x, map::PARK_C.y + map::PARK_R.y * 1.02),
            1.15,
            i as u32,
        );
    }
    // A ring of trees beyond, and rolling hills on the horizon.
    let crowns = [hex(0xA8DEB8), hex(0x9AD7A2), hex(0xBFE5C2), hex(0x8FCF9E)];
    for i in 0..24u32 {
        let a = i as f32 / 24.0 * std::f32::consts::TAU + hash(i) * 0.15;
        let f = 1.18 + 0.25 * hash(i * 3);
        let p = map::PARK_C + Vec2::new(a.cos() * map::PARK_R.x, a.sin() * map::PARK_R.y) * f;
        b.tree(
            p,
            0.9 + 0.5 * hash(i * 5),
            crowns[i as usize % 4],
            true,
            100 + i,
        );
    }
    for i in 0..9u32 {
        let a = i as f32 / 9.0 * std::f32::consts::TAU + 0.3;
        let r = 95.0 + 25.0 * hash(i * 7);
        let p = Vec3::new(a.cos() * r, -6.0, a.sin() * r);
        let w = 34.0 + 14.0 * hash(i);
        b.ell(
            p,
            Vec3::new(w, 16.0 + 8.0 * hash(i * 3), w * 0.6),
            Quat::from_rotation_y(-a),
            mixc(hex(0xB9E4B5), hex(0xA6DAAE), hash(i * 2)),
            14,
            None,
            0.0,
        );
    }
    // Puffy clouds.
    for i in 0..9u32 {
        let a = i as f32 / 9.0 * std::f32::consts::TAU + 0.6;
        let r = 120.0 + 20.0 * hash(i * 11);
        let c = Vec3::new(a.cos() * r, 32.0 + 12.0 * hash(i * 3), a.sin() * r);
        let s = 6.0 + 4.0 * hash(i * 5);
        for (x, y, rr) in [
            (-1.6f32, 0.0f32, 1.1f32),
            (-0.5, 0.5, 1.4),
            (0.8, 0.3, 1.2),
            (1.8, -0.1, 0.9),
        ] {
            let o =
                Quat::from_rotation_y(-a + std::f32::consts::FRAC_PI_2) * Vec3::new(x, y, 0.0) * s;
            b.ell(
                c + o,
                Vec3::new(rr, rr * 0.8, rr * 0.7) * s,
                Quat::IDENTITY,
                hex(0xFFFDFB),
                8,
                None,
                0.0,
            );
        }
    }
}

/// The sky dome (a sphere seen from inside; sky.wgsl paints it).
fn sky() -> Mesh3 {
    let mut m = Mesh3::sphere(300.0, 32, 16);
    for t in m.idx.chunks_exact_mut(3) {
        t.swap(1, 2);
    }
    for n in m.nrm.iter_mut() {
        *n = [-n[0], -n[1], -n[2]];
    }
    m
}

/// Builds the whole paradise (pure: the tests count it).
pub fn world() -> World {
    let mut b = B::default();
    // The ground: fine where people walk, coarser round the edge.
    for kz in -3..3 {
        for kx in -3..3 {
            let inner = (-2..=1).contains(&kx) && (-2..=1).contains(&kz);
            b.ground(kx, kz, if inner { 1.0 } else { 3.0 });
        }
    }
    far_ground(&mut b);
    let water = pond_and_stream(&mut b);
    bridge(&mut b);
    play_area(&mut b);
    burrow(&mut b);
    nest(&mut b);
    picnic(&mut b);
    beds(&mut b);
    // The shady trees (Pepper's the biggest, with her branch).
    let crowns = [hex(0x9FD8A8), hex(0xA8DEB8), hex(0x8FCF9E), hex(0xB4E2B0)];
    for (i, (t, s)) in map::TREES.into_iter().enumerate() {
        b.tree(t, s, crowns[i % 4], false, i as u32);
    }
    let kt = map::KITTEN_TREE;
    let branch = [
        Vec3::new(kt.x, 1.2, kt.y),
        Vec3::new(kt.x + 0.55, map::BRANCH_Y - 0.12, kt.y + 0.25),
        Vec3::new(kt.x + 1.25, map::BRANCH_Y - 0.08, kt.y + 0.5),
    ];
    b.bar(
        &branch,
        0.11,
        10,
        hex(0xE2BFA4),
        Some((hex(0xA97F64), 0.03)),
        (0.0, 0.1),
    );
    hedges_and_beyond(&mut b);
    // Little flowers and grass tufts over the meadow (not on the paths).
    let petals = [Color::WHITE, hex(0xFFC9D8), hex(0xD8CBFF), hex(0xFFF1A8)];
    let mut placed = 0u32;
    for i in 0..900u32 {
        let p = Vec2::new(
            -24.0 + 48.0 * hash(i * 2 + 1),
            -23.0 + 42.0 * hash(i * 2 + 2),
        );
        if !map::in_park(p)
            || map::in_pond(p, 0.8)
            || map::stream_dist(p) < 2.0
            || map::PATHS.iter().any(|l| map::to_line(p, l).0 < 1.0)
            || map::BEDS
                .iter()
                .any(|(c, r)| ((p - *c) / (*r + Vec2::splat(0.5))).length() < 1.0)
        {
            continue;
        }
        if p.distance(map::PICNIC) < 2.4 || p.distance(map::BALL_PIT) < 2.2 || map::on_bridge(p) {
            continue;
        }
        let at = Vec3::new(p.x, 0.008, p.y);
        if i % 3 == 0 {
            b.flower(at, 1.0 + 0.6 * hash(i * 5), petals[(i / 3) as usize % 4]);
        } else {
            b.tuft(at, 1.0 + 0.5 * hash(i * 7), i);
        }
        placed += 1;
    }
    let _ = placed;
    let chunks = b
        .chunks
        .into_values()
        .filter(|c| c.parts().iter().any(|p| !p.m.idx.is_empty()))
        .collect();
    World {
        chunks,
        water,
        sky: sky(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_world_is_a_few_dozen_light_chunks() {
        let t0 = std::time::Instant::now();
        let w = world();
        eprintln!(
            "paradise world built in {:.0} ms",
            t0.elapsed().as_secs_f32() * 1000.0
        );
        let total: usize = w.chunks.iter().map(|c| c.tris(true)).sum();
        let draws: usize = w
            .chunks
            .iter()
            .map(|c| c.parts().iter().filter(|p| !p.m.idx.is_empty()).count())
            .sum();
        eprintln!(
            "paradise world: {} chunks, {draws} meshes, {total} triangles (water {}, sky {})",
            w.chunks.len(),
            w.water.m.idx.len() / 3,
            w.sky.idx.len() / 3
        );
        assert!(w.chunks.len() < 70, "{} chunks", w.chunks.len());
        assert!(total < 400_000, "{total} triangles in all");
        for c in &w.chunks {
            assert!(
                c.tris(true) < 40_000,
                "a chunk of {} triangles",
                c.tris(true)
            );
            for p in c.parts() {
                assert_eq!(p.m.pos.len(), p.m.col.len());
                assert!(p.m.idx.iter().all(|i| (*i as usize) < p.m.pos.len()));
            }
        }
    }

    #[test]
    fn the_ground_dips_under_the_water_and_is_flat_where_people_walk() {
        assert!(ground_height(map::POND_C) < map::WATER_Y - 0.15);
        assert!(ground_height(map::PICNIC).abs() < 1e-4);
        assert!(ground_height(map::STREAM[2]) < map::WATER_Y - 0.1);
        for w in map::WAYS {
            assert!(ground_height(w).abs() < 0.02, "{w:?}");
        }
    }
}
