//! Procedural meshes for the stills: walls, holds, rope, sky, ridges.

use dadtainment_sdk::Color;
use dadtainment_sdk::Vec2;
use dadtainment_sdk::scene3d::*;

#[derive(Clone, Debug)]
pub struct Rng(pub u32);
impl Rng {
    pub fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 % 100_000) as f32 / 100_000.0
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
}

fn hash3(x: i32, y: i32, z: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6b343)
        ^ (y as u32).wrapping_mul(0xd8163841)
        ^ (z as u32).wrapping_mul(0xcb1ab31f)
        ^ seed.wrapping_mul(0x27d4eb2d);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1e995);
    h ^= h >> 15;
    (h & 0xffffff) as f32 / 16_777_215.0
}

pub fn noise3(p: Vec3, seed: u32) -> f32 {
    let i = p.floor();
    let f = p - i;
    let u = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let (x, y, z) = (i.x as i32, i.y as i32, i.z as i32);
    let mut acc = 0.0;
    for dz in 0..2 {
        for dy in 0..2 {
            for dx in 0..2 {
                let w = (if dx == 1 { u.x } else { 1.0 - u.x })
                    * (if dy == 1 { u.y } else { 1.0 - u.y })
                    * (if dz == 1 { u.z } else { 1.0 - u.z });
                acc += w * hash3(x + dx, y + dy, z + dz, seed);
            }
        }
    }
    acc
}

pub fn fbm(p: Vec3, oct: u32, seed: u32) -> f32 {
    let (mut a, mut s, mut sum, mut norm) = (1.0, 1.0, 0.0, 0.0);
    for o in 0..oct {
        sum += a * noise3(p * s, seed + o * 31);
        norm += a;
        a *= 0.5;
        s *= 2.03;
    }
    sum / norm
}

/// A rock face roughly in the plane z = 0, facing +Z (the camera side).
#[derive(Clone, Copy)]
pub struct Wall {
    pub amp: f32,
    pub freq: f32,
    pub seed: u32,
    /// dz per metre of height (negative: a slab leaning back; positive: overhang).
    pub lean: f32,
    pub ybase: f32,
    /// A bulge (roof) at bulge_y, bulge_w tall.
    pub bulge: f32,
    pub bulge_y: f32,
    pub bulge_w: f32,
    /// The face wraps away at the sides: z -= curve * x^2 (a buttress).
    pub curve: f32,
    /// Calmer near the climbers (0..1).
    pub calm: f32,
    /// Ridged noise (sharp edges, flakes) instead of smooth.
    pub ridged: f32,
    /// Rest ledges: below each step_y the face stands `step` further out
    /// (the ledge's top at step_y; above it the face is set back), over
    /// step_w either side of x = 0. (A huge step_y: none.)
    pub step_y: [f32; 2],
    pub step: f32,
    pub step_w: f32,
}

impl Default for Wall {
    fn default() -> Self {
        Wall {
            amp: 0.5,
            freq: 0.35,
            seed: 1,
            lean: 0.0,
            ybase: 0.0,
            bulge: 0.0,
            bulge_y: 6.0,
            bulge_w: 1.5,
            curve: 0.02,
            calm: 0.6,
            ridged: 0.0,
            step_y: [-1.0e6; 2],
            step: 0.0,
            step_w: 1.0,
        }
    }
}

impl Wall {
    pub fn z(&self, x: f32, y: f32) -> f32 {
        let p = Vec3::new(x * self.freq, y * self.freq, 0.0);
        let n = fbm(p, 5, self.seed);
        let r = 1.0 - (fbm(p * 1.7, 3, self.seed + 9) * 2.0 - 1.0).abs();
        let d = (n * 2.0 - 1.0) * (1.0 - self.ridged) + (r - 0.5) * 2.0 * self.ridged;
        let near =
            (-(x * x) / 6.0 - ((y - self.ybase - 1.5) * (y - self.ybase - 1.5)) / 10.0).exp();
        let amp = self.amp * (1.0 - self.calm * near);
        let by = (y - self.bulge_y) / self.bulge_w;
        let shelf = if self.step != 0.0 {
            let w = (x / self.step_w).powi(2);
            let edge = |sy: f32| {
                let u = ((sy - y) / 0.05 + 0.5).clamp(0.0, 1.0);
                u * u * (3.0 - 2.0 * u)
            };
            self.step * (edge(self.step_y[0]) + edge(self.step_y[1])) * (-(w * w)).exp()
        } else {
            0.0
        };
        self.lean * (y - self.ybase) + self.bulge * (-(by * by)).exp() - self.curve * x * x
            + amp * d
            + shelf
    }

    pub fn normal(&self, x: f32, y: f32) -> Vec3 {
        let e = 0.05;
        let dx = (self.z(x + e, y) - self.z(x - e, y)) / (2.0 * e);
        let dy = (self.z(x, y + e) - self.z(x, y - e)) / (2.0 * e);
        Vec3::new(-dx, -dy, 1.0).normalize()
    }

    pub fn at(&self, x: f32, y: f32) -> Vec3 {
        Vec3::new(x, y, self.z(x, y))
    }
}

fn warp(t: f32, power: f32) -> f32 {
    let u = t * 2.0 - 1.0;
    u.signum() * u.abs().powf(power)
}

/// The wall's mesh over x0..x1, y0..y1, denser near (cx, cy).
pub fn wall_mesh(
    w: &Wall,
    x0: f32,
    x1: f32,
    y0: f32,
    y1: f32,
    nx: u32,
    ny: u32,
    cy: f32,
    flat: bool,
    color: &dyn Fn(Vec3, Vec3) -> Color,
) -> Mesh3 {
    let mut m = Mesh3::new();
    let xs: Vec<f32> = (0..=nx)
        .map(|i| warp(i as f32 / nx as f32, 1.5) * 0.5 * (x1 - x0) + 0.5 * (x1 + x0))
        .collect();
    // y: dense around cy.
    let ys: Vec<f32> = (0..=ny)
        .map(|j| {
            let t = j as f32 / ny as f32;
            let lo = cy - y0;
            let hi = y1 - cy;
            let u = warp(t, 1.6);
            if u < 0.0 { cy + u * lo } else { cy + u * hi }
        })
        .collect();
    let mut grid = Vec::with_capacity(xs.len() * ys.len());
    for &y in &ys {
        for &x in &xs {
            grid.push(w.at(x, y));
        }
    }
    let row = xs.len();
    if flat {
        for j in 0..ny as usize {
            for i in 0..nx as usize {
                let a = grid[j * row + i];
                let b = grid[j * row + i + 1];
                let c = grid[(j + 1) * row + i + 1];
                let d = grid[(j + 1) * row + i];
                for tri in [[a, b, c], [a, c, d]] {
                    let n = (tri[1] - tri[0])
                        .cross(tri[2] - tri[0])
                        .normalize_or(Vec3::Z);
                    let ctr = (tri[0] + tri[1] + tri[2]) / 3.0;
                    let col = color(ctr, n);
                    let base = m.pos.len() as u32;
                    for p in tri {
                        m.vertex(p, n, Some(Vec2::new(p.x, p.y)), Some(col));
                    }
                    m.tri(base, base + 1, base + 2);
                }
            }
        }
        return m;
    }
    for (k, &p) in grid.iter().enumerate() {
        let _ = k;
        let n = w.normal(p.x, p.y);
        m.vertex(p, n, Some(Vec2::new(p.x, p.y)), Some(color(p, n)));
    }
    for j in 0..ny as usize {
        for i in 0..nx as usize {
            let a = (j * row + i) as u32;
            let b = a + 1;
            let c = a + 1 + row as u32;
            let d = a + row as u32;
            m.idx.extend([a, b, c, a, c, d]);
        }
    }
    m
}

/// A lumpy rock (a hold or a boulder): a displaced sphere of radius 1.
pub fn lump(seed: u32, rough: f32, flat: bool) -> Mesh3 {
    let mut s = Mesh3::sphere(1.0, 14, 9);
    for p in s.pos.iter_mut() {
        let v = Vec3::from_array(*p);
        let d = 1.0 + rough * (fbm(v * 1.6 + Vec3::splat(seed as f32 * 3.7), 3, seed) - 0.5) * 2.0;
        *p = (v * d).to_array();
    }
    if flat {
        return flatten(&s);
    }
    s.compute_normals();
    s
}

/// Unshares vertices: faceted (flat) shading.
pub fn flatten(m: &Mesh3) -> Mesh3 {
    let mut o = Mesh3::new();
    for t in m.idx.chunks(3) {
        let p: Vec<Vec3> = t
            .iter()
            .map(|&i| Vec3::from_array(m.pos[i as usize]))
            .collect();
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(Vec3::Y);
        let b = o.pos.len() as u32;
        for (k, &i) in t.iter().enumerate() {
            let col = m
                .col
                .get(i as usize)
                .map(|c| Color::linear_rgba(c[0], c[1], c[2], c[3]));
            let uv = m.uv.get(i as usize).map(|u| Vec2::new(u[0], u[1]));
            o.vertex(p[k], n, uv, col);
        }
        o.tri(b, b + 1, b + 2);
    }
    o
}

/// A torus in the XY plane (facing +Z): highlight rings.
pub fn torus(r: f32, tube: f32, seg: u32, sides: u32) -> Mesh3 {
    let mut m = Mesh3::new();
    for i in 0..=seg {
        let a = i as f32 / seg as f32 * core::f32::consts::TAU;
        let c = Vec3::new(a.cos(), a.sin(), 0.0);
        for j in 0..=sides {
            let b = j as f32 / sides as f32 * core::f32::consts::TAU;
            let n = c * b.cos() + Vec3::Z * b.sin();
            m.vertex(c * r + n * tube, n, None, None);
        }
    }
    let s = sides + 1;
    for i in 0..seg {
        for j in 0..sides {
            let a = i * s + j;
            m.idx.extend([a, a + s, a + s + 1, a, a + s + 1, a + 1]);
        }
    }
    m
}

/// An upright cone (base at y = 0), for pines and spires.
pub fn cone(r: f32, h: f32, seg: u32) -> Mesh3 {
    let mut m = Mesh3::new();
    let slope = r / h;
    for i in 0..seg {
        let a0 = i as f32 / seg as f32 * core::f32::consts::TAU;
        let a1 = (i + 1) as f32 / seg as f32 * core::f32::consts::TAU;
        let am = (a0 + a1) * 0.5;
        let n = Vec3::new(am.cos(), slope, am.sin()).normalize();
        let b = m.pos.len() as u32;
        m.vertex(Vec3::new(a0.cos() * r, 0.0, a0.sin() * r), n, None, None);
        m.vertex(Vec3::new(0.0, h, 0.0), n, None, None);
        m.vertex(Vec3::new(a1.cos() * r, 0.0, a1.sin() * r), n, None, None);
        m.tri(b, b + 1, b + 2);
    }
    m
}

/// A tube along a polyline (rope).
pub fn tube(pts: &[Vec3], r: f32, sides: u32) -> Mesh3 {
    let mut m = Mesh3::new();
    for (i, &p) in pts.iter().enumerate() {
        let d = if i + 1 < pts.len() {
            pts[i + 1] - p
        } else {
            p - pts[i - 1]
        }
        .normalize_or(Vec3::Y);
        let side = d.cross(Vec3::Z).normalize_or(Vec3::X);
        let up = side.cross(d);
        for j in 0..=sides {
            let a = j as f32 / sides as f32 * core::f32::consts::TAU;
            let n = side * a.cos() + up * a.sin();
            m.vertex(p + n * r, n, None, None);
        }
    }
    let s = sides + 1;
    for i in 0..pts.len() as u32 - 1 {
        for j in 0..sides {
            let a = i * s + j;
            m.idx.extend([a, a + 1, a + s + 1, a, a + s + 1, a + s]);
        }
    }
    m
}

/// A sky dome (radius 1; scale it), vertex coloured: bottom, horizon, top,
/// plus a glow towards the sun.
pub fn sky(
    bottom: Color,
    horizon: Color,
    top: Color,
    sun_dir: Vec3,
    glow: Color,
    glow_power: f32,
) -> Mesh3 {
    let mut s = Mesh3::sphere(1.0, 48, 24);
    s.col.clear();
    let sd = sun_dir.normalize();
    let hc = horizon.to_linear_array();
    let tc = top.to_linear_array();
    let bc = bottom.to_linear_array();
    let gc = glow.to_linear_array();
    for p in &s.pos {
        let v = Vec3::from_array(*p).normalize();
        let mut c = [0.0f32; 4];
        let t = if v.y >= 0.0 { v.y.powf(0.55) } else { 0.0 };
        let b = if v.y < 0.0 {
            (-v.y * 4.0).min(1.0)
        } else {
            0.0
        };
        let g = v.dot(sd).max(0.0).powf(glow_power) * gc[3];
        for k in 0..3 {
            c[k] = hc[k] + (tc[k] - hc[k]) * t;
            c[k] = c[k] + (bc[k] - c[k]) * b;
            c[k] += gc[k] * g;
        }
        c[3] = 1.0;
        s.col.push(c);
    }
    s
}

/// A distant mountain ridge on an arc around the origin, facing it.
pub fn ridge(
    radius: f32,
    a0: f32,
    a1: f32,
    base: f32,
    height: f32,
    jag: f32,
    seed: u32,
    top: Color,
    low: Color,
    n: u32,
) -> Mesh3 {
    let mut m = Mesh3::new();
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let a = (a0 + (a1 - a0) * t).to_radians();
        let h = base
            + height
                * (fbm(Vec3::new(t * 6.0, 0.5, seed as f32), 5, seed).powf(1.3) * 1.6
                    + jag
                        * (1.0 - (noise3(Vec3::new(t * 40.0, 0.0, 1.0), seed) * 2.0 - 1.0).abs())
                        * 0.15);
        let dir = Vec3::new(a.sin(), 0.0, -a.cos());
        let nrm = (-dir + Vec3::Y * 0.4).normalize();
        m.vertex(dir * radius + Vec3::Y * h, nrm, None, Some(top));
        m.vertex(
            dir * radius + Vec3::Y * (base - 200.0),
            nrm,
            None,
            Some(low),
        );
        if i > 0 {
            let b = i * 2;
            m.idx.extend([b - 2, b - 1, b + 1, b - 2, b + 1, b]);
        }
    }
    m
}

/// A tapered rock spire (karst tower, sea stack), base at y = 0.
pub fn spire(r: f32, h: f32, seed: u32, color: &dyn Fn(f32) -> Color) -> Mesh3 {
    let mut m = Mesh3::new();
    let (seg, rings) = (14u32, 18u32);
    for j in 0..=rings {
        let v = j as f32 / rings as f32;
        let rr = r
            * (1.0 - v.powf(2.2) * 0.75)
            * if v > 0.93 {
                ((1.0 - v) / 0.07).sqrt() * 0.9 + 0.1
            } else {
                1.0
            };
        for i in 0..=seg {
            let a = i as f32 / seg as f32 * core::f32::consts::TAU;
            let d = Vec3::new(a.cos(), 0.0, a.sin());
            let k = 1.0
                + 0.35 * (fbm(d * 1.5 + Vec3::new(0.0, v * 4.0, seed as f32), 3, seed) - 0.5) * 2.0;
            m.vertex(d * rr * k + Vec3::Y * v * h, d, None, Some(color(v)));
        }
    }
    let s = seg + 1;
    for j in 0..rings {
        for i in 0..seg {
            let a = j * s + i;
            m.idx.extend([a, a + s, a + s + 1, a, a + s + 1, a + 1]);
        }
    }
    m.compute_normals();
    m
}

/// A floating island: a grassy top and a jagged rock root (top at y = 0).
pub fn island(r: f32, depth: f32, seed: u32, top: Color, rock: Color, under: Color) -> Mesh3 {
    let mut m = Mesh3::new();
    let seg = 20u32;
    let rings = 8u32;
    // Top cap.
    let c = m.vertex(Vec3::ZERO, Vec3::Y, None, Some(top));
    let mut rim = Vec::new();
    for i in 0..seg {
        let a = i as f32 / seg as f32 * core::f32::consts::TAU;
        let k = 1.0
            + 0.25
                * (noise3(Vec3::new(a.cos() * 2.0, a.sin() * 2.0, seed as f32), seed) - 0.5)
                * 2.0;
        rim.push(Vec3::new(a.cos() * r * k, 0.0, a.sin() * r * k));
        m.vertex(rim[i as usize], Vec3::Y, None, Some(top));
    }
    for i in 0..seg {
        m.tri(c, c + 1 + (i + 1) % seg, c + 1 + i);
    }
    // Root: rings shrinking to a point.
    let base = m.pos.len() as u32;
    for j in 0..=rings {
        let v = j as f32 / rings as f32;
        for i in 0..=seg {
            let p = rim[(i % seg) as usize];
            let shrink = (1.0 - v).powf(0.7);
            let jag = 1.0
                + 0.3
                    * (noise3(Vec3::new(i as f32 * 0.9, v * 5.0, seed as f32), seed + 3) - 0.5)
                    * 2.0;
            let col = dadtainment_sdk::mix(rock, under, v);
            let q = Vec3::new(
                p.x * shrink * jag,
                -v.powf(1.3) * depth - if j == 0 { 0.15 } else { 0.0 },
                p.z * shrink * jag,
            );
            m.vertex(
                q,
                Vec3::new(p.x, 0.0, p.z).normalize_or(Vec3::X),
                None,
                Some(col),
            );
        }
    }
    let s = seg + 1;
    for j in 0..rings {
        for i in 0..seg {
            let a = base + j * s + i;
            m.idx.extend([a, a + 1, a + s + 1, a, a + s + 1, a + s]);
        }
    }
    let mut f = flatten(&m);
    f.gen_tangents = false;
    f
}

/// A mesh's vertex colours set to one colour.
pub fn tint(mut m: Mesh3, c: Color) -> Mesh3 {
    let a = c.to_linear_array();
    m.col = vec![a; m.pos.len()];
    m
}

/// A billboard transform: a quad at `pos` turned to face `cam`.
pub fn facing(pos: Vec3, cam: Vec3, scale: Vec3) -> Tf3 {
    let mut d = pos - cam;
    d.y = 0.0;
    Tf3 {
        pos,
        rot: look_rotation(d.normalize_or(-Vec3::Z), Vec3::Y),
        scale,
    }
}

/// Something round the rope must pass outside of (a hold, a feature).
#[derive(Clone, Copy, Debug)]
pub struct Bump {
    pub center: Vec3,
    pub radius: f32,
}

/// How far off the face a point must be at (x, y): the wall's surface (and
/// anything round on it) plus `clearance`. `surface` gives the face's z at
/// (x, y), or None where there is no face (above the top).
pub fn rope_floor(
    p: Vec3,
    surface: &dyn Fn(f32, f32) -> Option<f32>,
    bumps: &[Bump],
    clearance: f32,
) -> f32 {
    let mut z = surface(p.x, p.y).map_or(f32::NEG_INFINITY, |s| s + clearance);
    for b in bumps {
        let r = b.radius + clearance;
        let d2 = (p.x - b.center.x).powi(2) + (p.y - b.center.y).powi(2);
        if d2 < r * r {
            z = z.max(b.center.z + (r * r - d2).sqrt());
        }
    }
    z
}

/// The rope through a list of points (harness, clips, anchor): each
/// straight run is sampled every `step` and pushed out to clear the face
/// and the bumps, then relaxed so it bends smoothly over them (and pushed
/// out again, so it still clears). `sag[i]`: how far the run after point i
/// hangs down in its middle (slack).
pub fn rope_route(
    points: &[Vec3],
    sag: &[f32],
    surface: &dyn Fn(f32, f32) -> Option<f32>,
    bumps: &[Bump],
    clearance: f32,
    step: f32,
) -> Vec<Vec3> {
    let mut out: Vec<Vec3> = Vec::new();
    let mut pinned = Vec::new();
    for (i, w) in points.windows(2).enumerate() {
        let n = ((w[1] - w[0]).length() / step).ceil().max(1.0) as usize;
        for k in 0..n {
            let t = k as f32 / n as f32;
            let s = sag.get(i).copied().unwrap_or(0.0) * 4.0 * t * (1.0 - t);
            out.push(w[0].lerp(w[1], t) - Vec3::Y * s);
            pinned.push(k == 0);
        }
    }
    if let Some(&last) = points.last() {
        out.push(last);
        pinned.push(true);
    }
    let push = |out: &mut Vec<Vec3>, pinned: &[bool]| {
        for (p, &pin) in out.iter_mut().zip(pinned) {
            if !pin {
                p.z = p.z.max(rope_floor(*p, surface, bumps, clearance));
            }
        }
    };
    push(&mut out, &pinned);
    for _ in 0..3 {
        let prev = out.clone();
        for i in 1..out.len().saturating_sub(1) {
            if !pinned[i] {
                out[i].z = prev[i].z * 0.5 + (prev[i - 1].z + prev[i + 1].z) * 0.25;
            }
        }
        push(&mut out, &pinned);
    }
    // Where a straight run between two samples still cuts a corner (a
    // shelf's edge, a hold's side), add the worst point, pushed out.
    for _ in 0..4 {
        let mut refined = vec![out[0]];
        let mut changed = false;
        for w in out.windows(2) {
            let mut worst: Option<(f32, Vec3)> = None;
            for k in 1..8 {
                let q = w[0].lerp(w[1], k as f32 / 8.0);
                let floor = rope_floor(q, surface, bumps, clearance);
                let short = floor - q.z;
                if short > 0.002 && worst.map_or(true, |(s, _)| short > s) {
                    worst = Some((short, Vec3::new(q.x, q.y, floor)));
                }
            }
            if let Some((_, q)) = worst {
                refined.push(q);
                changed = true;
            }
            refined.push(w[1]);
        }
        out = refined;
        if !changed {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Samples every rope segment finely against the face and the bumps.
    fn worst_clearance(
        rope: &[Vec3],
        surface: &dyn Fn(f32, f32) -> Option<f32>,
        bumps: &[Bump],
    ) -> f32 {
        let mut worst = f32::INFINITY;
        for w in rope.windows(2) {
            for k in 0..=20 {
                let p = w[0].lerp(w[1], k as f32 / 20.0);
                let floor = rope_floor(p, surface, bumps, 0.0);
                worst = worst.min(p.z - floor);
            }
        }
        worst
    }

    #[test]
    fn the_rope_clears_the_wall_and_the_holds() {
        let clearance = 0.03;
        let tolerance = 0.015;
        for seed in 1..12u32 {
            // Some faces with a shelf (a step out below y = 3).
            let step = if seed % 3 == 0 { 0.6 } else { 0.0 };
            let wall = Wall {
                seed,
                amp: 0.7,
                ridged: 0.4,
                step_y: [3.0, -1.0e6],
                step,
                step_w: 1.7,
                ..Wall::default()
            };
            let mut rng = Rng(seed * 7 + 1);
            // Holds and features everywhere but on the bolt line (the game
            // keeps that clear too).
            let bumps: Vec<Bump> = (0..80)
                .map(|_| {
                    let (x, y) = (rng.range(-1.5, 1.5), rng.range(-1.0, 6.0));
                    let r = rng.range(0.04, 0.14);
                    Bump {
                        center: Vec3::new(x, y, wall.z(x, y)),
                        radius: r,
                    }
                })
                .filter(|b| (b.center.x - 0.35).abs() > b.radius + 0.06)
                .collect();
            let surface = |x: f32, y: f32| if y > 5.0 { None } else { Some(wall.z(x, y)) };
            // Harness off the face, clips on it, the anchor at the top.
            let harness = Vec3::new(0.0, 1.0, wall.z(0.0, 1.0) + 0.2);
            let clips: Vec<Vec3> = [2.0f32, 3.2, 4.4]
                .iter()
                .map(|&y| Vec3::new(0.35, y, wall.z(0.35, y) + 0.05))
                .collect();
            let anchor = Vec3::new(0.3, 5.05, wall.z(0.3, 5.0) + 0.08);
            let mut pts = vec![harness];
            pts.extend(clips.iter().copied());
            pts.push(anchor);
            let up = rope_route(&pts, &[], &surface, &bumps, clearance, 0.05);
            let below = Vec3::new(0.35, 0.2, wall.z(0.35, 0.2) + 0.05);
            let slack = rope_route(
                &[
                    harness,
                    below,
                    Vec3::new(0.35, -3.0, wall.z(0.35, -3.0) + 0.05),
                ],
                &[0.25, 0.0],
                &surface,
                &bumps,
                clearance,
                0.05,
            );
            for (name, rope) in [("up", &up), ("slack", &slack)] {
                // The end points are fixed (clips sit on the face), so only
                // the runs between them are held to the clearance.
                let inner = &rope[1..rope.len() - 1];
                let w = worst_clearance(inner, &surface, &bumps);
                assert!(
                    w >= clearance - tolerance,
                    "seed {seed} {name}: the rope comes within {w:.3} m of the face (want {clearance} - {tolerance})"
                );
            }
        }
    }
}
