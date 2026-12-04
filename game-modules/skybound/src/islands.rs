//! The floating islands, made from code: a mossy top, a cliff band and a
//! stalactite underside, trees and glowing mushrooms merged into the same
//! mesh (one draw per island), moonlight baked into the vertex colours
//! (the island material is unlit: cheap on the phone, and the night needs
//! no real-time light), and a second, glowing mesh: mushroom caps,
//! crystal drips under the ridges, veins of light in the moss.
//!
//! Each island also has a far version of about 220 triangles (no trees or
//! glow) that the game swaps in beyond a distance (world.rs), and that the
//! cloud pass uses to know where islands stand in the clouds.

use dadtainment_sdk::scene3d::{Mesh3, Vec3, Vec4};

use crate::course::IslandKind;

/// A mesh being built: positions, colours (linear, HDR for glow) and
/// triangles; normals are made at the end.
#[derive(Default)]
pub struct Mb {
    pub pos: Vec<Vec3>,
    pub col: Vec<Vec4>,
    pub idx: Vec<u32>,
}

impl Mb {
    pub fn v(&mut self, p: Vec3, c: Vec4) -> u32 {
        self.pos.push(p);
        self.col.push(c);
        self.pos.len() as u32 - 1
    }

    /// A triangle, wound so its face looks toward `out`.
    pub fn tri(&mut self, a: u32, b: u32, c: u32, out: Vec3) {
        let (pa, pb, pc) = (
            self.pos[a as usize],
            self.pos[b as usize],
            self.pos[c as usize],
        );
        if (pb - pa).cross(pc - pa).dot(out) >= 0.0 {
            self.idx.extend([a, b, c]);
        } else {
            self.idx.extend([a, c, b]);
        }
    }

    pub fn normals(&self) -> Vec<Vec3> {
        let mut n = vec![Vec3::ZERO; self.pos.len()];
        for t in self.idx.chunks(3) {
            let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
            let f = (self.pos[b] - self.pos[a]).cross(self.pos[c] - self.pos[a]);
            n[a] += f;
            n[b] += f;
            n[c] += f;
        }
        n.iter()
            .map(|v| v.try_normalize().unwrap_or(Vec3::Y))
            .collect()
    }

    pub fn mesh(&self) -> Mesh3 {
        let n = self.normals();
        Mesh3 {
            pos: self.pos.iter().map(|p| p.to_array()).collect(),
            nrm: n.iter().map(|p| p.to_array()).collect(),
            col: self.col.iter().map(|c| c.to_array()).collect(),
            idx: self.idx.clone(),
            ..Mesh3::default()
        }
    }

    /// A closed cone from `base` to `tip`, k sides.
    pub fn cone(&mut self, base: Vec3, tip: Vec3, r: f32, k: usize, c_base: Vec4, c_tip: Vec4) {
        let axis = (tip - base).normalize();
        let side = axis.any_orthonormal_vector();
        let other = axis.cross(side);
        let t = self.v(tip, c_tip);
        let b = self.v(base - axis * r * 0.3, c_base * 0.8);
        let ring: Vec<u32> = (0..k)
            .map(|i| {
                let a = i as f32 / k as f32 * std::f32::consts::TAU;
                self.v(base + (side * a.cos() + other * a.sin()) * r, c_base)
            })
            .collect();
        for i in 0..k {
            let (p, q) = (ring[i], ring[(i + 1) % k]);
            let mid = (self.pos[p as usize] + self.pos[q as usize]) * 0.5 - base;
            self.tri(t, p, q, mid + axis * 0.2);
            self.tri(b, q, p, -axis + mid * 0.1);
        }
    }

    /// A low-poly ellipsoid, coloured from `col` underneath to `top`.
    pub fn blob(&mut self, c: Vec3, r: Vec3, col: Vec4, top: Vec4) {
        let (nu, nv) = (9, 6);
        let mut ids = Vec::new();
        for j in 0..=nv {
            let v = j as f32 / nv as f32 * std::f32::consts::PI;
            for i in 0..nu {
                let u = i as f32 / nu as f32 * std::f32::consts::TAU;
                let d = Vec3::new(v.sin() * u.cos(), v.cos(), v.sin() * u.sin());
                ids.push(self.v(c + d * r, col.lerp(top, (d.y * 0.5 + 0.5).powf(1.5))));
            }
        }
        for j in 0..nv {
            for i in 0..nu {
                let a = ids[j * nu + i];
                let b = ids[j * nu + (i + 1) % nu];
                let cc = ids[(j + 1) * nu + i];
                let d = ids[(j + 1) * nu + (i + 1) % nu];
                let out = self.pos[a as usize] - c;
                self.tri(a, b, cc, out);
                self.tri(b, d, cc, out);
            }
        }
    }
}

pub fn rnd(seed: u32, i: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B1) ^ i.wrapping_mul(0x85EB_CA77);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x & 0xff_ffff) as f32 / 16_777_215.0
}

fn vnoise2(x: f32, y: f32, s: u32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let h = |x: f32, y: f32| {
        rnd(
            s,
            ((x as i32) as u32).wrapping_mul(7919) ^ ((y as i32) as u32).wrapping_mul(104_729),
        )
    };
    let (a, b, c, d) = (
        h(ix, iy),
        h(ix + 1.0, iy),
        h(ix, iy + 1.0),
        h(ix + 1.0, iy + 1.0),
    );
    a + (b - a) * ux + (c - a) * uy + (a - b - c + d) * ux * uy
}

/// The night palette (linear): dark moss, rock, and the glows.
mod pal {
    use dadtainment_sdk::scene3d::Vec4;
    pub const MOSS: Vec4 = Vec4::new(0.02, 0.05, 0.07, 1.0);
    pub const MOSS2: Vec4 = Vec4::new(0.03, 0.09, 0.09, 1.0);
    pub const ROCK: Vec4 = Vec4::new(0.05, 0.05, 0.08, 1.0);
    pub const UNDER: Vec4 = Vec4::new(0.025, 0.02, 0.04, 1.0);
    pub const TREE: Vec4 = Vec4::new(0.02, 0.03, 0.05, 1.0);
    pub const TREE_TOP: Vec4 = Vec4::new(0.04, 0.06, 0.08, 1.0);
    pub const CYAN: Vec4 = Vec4::new(0.3, 2.6, 2.4, 1.0);
    pub const PINK: Vec4 = Vec4::new(2.4, 0.5, 3.0, 1.0);
    pub const DRIP: Vec4 = Vec4::new(0.2, 1.6, 2.2, 1.0);
    pub const VEIN: Vec4 = Vec4::new(0.1, 0.9, 1.1, 0.0);
}

pub struct IslandMeshes {
    pub body: Mesh3,
    /// The glowing parts (None far away).
    pub glow: Option<Mesh3>,
}

/// One island of top radius `r` (m), its origin at the rim's height.
/// `moon`: towards the moon (the baked light). `lod`: the far version.
pub fn island(seed: u32, r: f32, kind: IslandKind, moon: Vec3, lod: bool) -> IslandMeshes {
    let mut m = Mb::default();
    let mut glow = Mb::default();
    let trees = !lod && r > 14.0;
    let ns = if lod {
        14
    } else {
        ((24.0 + r * 0.35) as usize).min(72)
    };
    let nr = if lod { 3 } else { 7 };
    let nu = if lod { 4 } else { 9 };
    let tau = std::f32::consts::TAU;
    // The rim: a few periodic harmonics.
    let harm: Vec<(f32, f32, f32)> = (2..8)
        .map(|k| {
            (
                k as f32,
                (rnd(seed, k) - 0.5) * 0.56 / k as f32,
                rnd(seed, k + 50) * tau,
            )
        })
        .collect();
    let rim = |a: f32| {
        r * (1.0
            + harm
                .iter()
                .map(|(k, amp, ph)| amp * (k * a + ph).sin())
                .sum::<f32>())
    };
    let flat = kind == IslandKind::Nest;
    let hill = |x: f32, z: f32| {
        if flat {
            return 0.0;
        }
        let n = vnoise2(x / (r * 0.35) + seed as f32 * 0.37, z / (r * 0.35), seed) * 0.7
            + vnoise2(x / (r * 0.15), z / (r * 0.15), seed + 1) * 0.3;
        n * r * 0.12
    };
    let dome = if flat { 0.02 } else { 0.05 };
    // The top.
    let centre = m.v(Vec3::new(0.0, hill(0.0, 0.0) + r * dome, 0.0), pal::MOSS);
    let mut rings: Vec<Vec<u32>> = Vec::new();
    for j in 1..=nr {
        let s = j as f32 / nr as f32;
        let row = (0..ns)
            .map(|i| {
                let a = i as f32 / ns as f32 * tau;
                let rr = rim(a) * s;
                let (x, z) = (a.cos() * rr, a.sin() * rr);
                let y = hill(x, z) * (1.0 - s.powi(4)) + r * dome * (1.0 - s * s);
                let mut col = pal::MOSS.lerp(
                    pal::MOSS2,
                    vnoise2(x / (r * 0.2), z / (r * 0.2), seed + 7) * 0.8,
                );
                if lod {
                    col = col.lerp(pal::TREE, 0.35);
                }
                // The rim catches the light (baked curvature).
                m.v(
                    Vec3::new(x, y, z),
                    if j == nr {
                        (col.lerp(pal::ROCK, 0.25) * 1.15).with_w(1.0)
                    } else {
                        col
                    },
                )
            })
            .collect::<Vec<_>>();
        rings.push(row);
    }
    for i in 0..ns {
        let n = (i + 1) % ns;
        m.tri(centre, rings[0][i], rings[0][n], Vec3::Y);
        for j in 0..nr - 1 {
            let (a, b, c, d) = (rings[j][i], rings[j][n], rings[j + 1][i], rings[j + 1][n]);
            m.tri(a, b, c, Vec3::Y);
            m.tri(b, d, c, Vec3::Y);
        }
    }
    let top_verts = m.pos.len();
    // The cliff band and the underside (their own vertices: a hard rim).
    let depth = match kind {
        IslandKind::Great => r * 0.8,
        IslandKind::Nest => r * 0.9,
        IslandKind::Plain => r * (0.55 + rnd(seed, 90) * 0.6),
    };
    let ridge_k = 5.0 + (rnd(seed, 91) * 6.0).floor();
    let mut under: Vec<Vec<u32>> = Vec::new();
    for j in 0..=nu {
        let v = j as f32 / nu as f32;
        let row = (0..ns)
            .map(|i| {
                let a = i as f32 / ns as f32 * tau;
                let ridge = ((a * ridge_k + seed as f32).sin().abs() - 0.5) * 0.4
                    + ((a * ridge_k * 2.3 + 1.0).sin().abs() - 0.5) * 0.2;
                let (rr, y) = if j == 0 {
                    (rim(a), 0.0)
                } else if j == 1 {
                    (rim(a) * 1.03, -r * 0.12)
                } else {
                    let w = (v - 1.0 / nu as f32) / (1.0 - 1.0 / nu as f32);
                    (
                        rim(a) * (1.0 - w).powf(1.25) * (1.0 + ridge * w),
                        -r * 0.12 - w * depth,
                    )
                };
                let wob = (vnoise2(a * 3.0, v * 4.0, seed + 3) - 0.5) * r * (0.06 + 0.25 * v)
                    + (vnoise2(a * 9.0, v * 9.0, seed + 4) - 0.5) * r * 0.06;
                let col = if j <= 1 {
                    pal::ROCK
                } else {
                    pal::ROCK.lerp(pal::UNDER, v.powf(0.7))
                };
                m.v(
                    Vec3::new(a.cos() * (rr + wob), y, a.sin() * (rr + wob)),
                    col,
                )
            })
            .collect::<Vec<_>>();
        under.push(row);
    }
    for j in 0..nu {
        for i in 0..ns {
            let n = (i + 1) % ns;
            let (a, b, c, d) = (under[j][i], under[j][n], under[j + 1][i], under[j + 1][n]);
            let p = m.pos[a as usize];
            let out = Vec3::new(p.x, -r * 0.3, p.z);
            m.tri(a, b, c, out);
            m.tri(b, d, c, out);
        }
    }
    let tip = m.v(Vec3::new(0.0, -r * 0.12 - depth * 1.02, 0.0), pal::UNDER);
    for i in 0..ns {
        m.tri(under[nu][i], under[nu][(i + 1) % ns], tip, Vec3::NEG_Y);
    }
    // Rock spikes hanging under the island.
    let spikes = if lod {
        2
    } else {
        3 + (rnd(seed, 95) * 5.0) as u32
    };
    for k in 0..spikes {
        let a = rnd(seed, 500 + k) * tau;
        let w = 0.25 + rnd(seed, 510 + k) * 0.4;
        let rr = rim(a) * (1.0 - w).powf(1.25) * 0.85;
        let top = Vec3::new(a.cos() * rr, -r * 0.12 - w * depth + r * 0.05, a.sin() * rr);
        let len = r
            * (0.25
                + rnd(seed, 520 + k)
                    * if kind == IslandKind::Great {
                        0.15
                    } else {
                        0.45
                    });
        let lean = Vec3::new(rnd(seed, 530 + k) - 0.5, 0.0, rnd(seed, 540 + k) - 0.5) * r * 0.1;
        m.cone(
            top,
            top - Vec3::Y * len + lean,
            r * (0.07 + rnd(seed, 550 + k) * 0.08),
            6,
            pal::UNDER * 1.1,
            pal::UNDER * 0.7,
        );
    }
    // Trees, and glowing mushrooms between them.
    let mut tree_bases: Vec<(Vec3, f32)> = Vec::new();
    if trees {
        let count = ((r * 0.5) as u32).clamp(3, 60);
        for k in 0..count {
            let a = rnd(seed, 200 + k) * tau;
            let s = rnd(seed, 300 + k).sqrt() * if flat { 0.55 } else { 0.8 }
                + if flat { 0.3 } else { 0.0 };
            let (x, z) = (a.cos() * rim(a) * s, a.sin() * rim(a) * s);
            let y = hill(x, z) * (1.0 - s.powi(4)) + r * dome * (1.0 - s * s);
            let base = Vec3::new(x, y - 0.3, z);
            let sz = 0.7 + rnd(seed, 400 + k) * 0.6;
            tree_bases.push((base, 3.0 * sz));
            if k % 3 == 0 {
                // A slim dark pine in three tiers.
                let h = 9.0 * sz;
                for t in 0..3 {
                    let f = t as f32;
                    let b = base + Vec3::Y * (h * (0.15 + 0.25 * f));
                    m.cone(
                        b,
                        b + Vec3::Y * (h * (0.45 - 0.07 * f)),
                        2.0 * sz * (1.0 - 0.27 * f),
                        6,
                        pal::TREE,
                        pal::TREE_TOP,
                    );
                }
            } else {
                // A mushroom: a dark stalk under a glowing cap.
                let h = 3.0 * sz;
                m.cone(
                    base,
                    base + Vec3::Y * h,
                    0.35 * sz,
                    5,
                    pal::TREE,
                    pal::TREE_TOP,
                );
                let hue = if (seed + k).is_multiple_of(3) {
                    pal::PINK
                } else {
                    pal::CYAN
                };
                glow.blob(
                    base + Vec3::Y * h,
                    Vec3::new(1.6, 0.7, 1.6) * sz,
                    hue * 0.6,
                    hue,
                );
            }
        }
    }
    // The nest: a ring of woven twigs in the middle of the landing island.
    if kind == IslandKind::Nest && !lod {
        for k in 0..18u32 {
            let a = k as f32 / 18.0 * tau;
            let p = Vec3::new(a.cos() * 7.0, r * dome + 0.4, a.sin() * 7.0);
            m.blob(
                p,
                Vec3::new(1.9, 0.9, 1.2),
                pal::TREE_TOP * 1.5,
                pal::ROCK * 2.0,
            );
        }
        for k in 0..10u32 {
            let a = k as f32 / 10.0 * tau + 0.3;
            glow.blob(
                Vec3::new(a.cos() * 11.0, r * dome + 0.6, a.sin() * 11.0),
                Vec3::splat(0.5),
                pal::CYAN,
                pal::CYAN * 1.5,
            );
        }
    }
    // Baked ambient occlusion: the moss darkens round tree bases.
    for i in 0..top_verts {
        let p = m.pos[i];
        let ao = tree_bases.iter().fold(1.0f32, |ao, (b, rr)| {
            ao * (1.0 - 0.45 * (-(p - *b).length_squared() / (rr * rr * 2.0)).exp())
        });
        m.col[i] = (m.col[i] * ao).with_w(1.0);
    }
    // Crystal drips along the underside ridges (many under the Great
    // Island: its grotto glows).
    if !lod {
        let count = match kind {
            IslandKind::Great => 160,
            _ => ((r * 0.5) as u32).clamp(6, 60),
        };
        for k in 0..count {
            let a = rnd(seed, 600 + k) * tau;
            let w = 0.1 + rnd(seed, 700 + k) * 0.6;
            let rr = rim(a) * (1.0 - w).powf(1.25) * 1.02;
            let p = Vec3::new(a.cos() * rr, -r * 0.12 - w * depth, a.sin() * rr);
            let c = pal::DRIP * (0.5 + rnd(seed, 800 + k));
            let len = 1.5 + rnd(seed, 900 + k) * if kind == IslandKind::Great { 9.0 } else { 4.0 };
            glow.cone(p, p - Vec3::Y * len, 0.35 + len * 0.04, 4, c, c * 0.3);
        }
    }
    // Moonlight, baked (the material is unlit), and veins of light in the
    // moss on top.
    let normals = m.normals();
    for (i, (c, n)) in m.col.iter_mut().zip(&normals).enumerate() {
        let p = m.pos[i];
        let l = n.dot(moon).max(0.0);
        let lit = Vec4::new(0.06, 0.08, 0.13, 1.0) + Vec4::new(0.35, 0.45, 0.75, 0.0) * l;
        let mut out = *c * lit * 6.0;
        if n.y > 0.6 && p.y > -1.0 && !lod {
            let v = vnoise2(p.x / (r * 0.12), p.z / (r * 0.12), seed + 11);
            let vein = (1.0 - (v - 0.5).abs() / 0.045).max(0.0);
            out += pal::VEIN * vein * 1.4;
        }
        *c = out.with_w(1.0);
    }
    IslandMeshes {
        body: m.mesh(),
        glow: (!glow.pos.is_empty()).then(|| glow.mesh()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_far_version_is_small() {
        let moon = Vec3::new(0.3, 0.6, -0.7).normalize();
        let near = island(3, 120.0, IslandKind::Plain, moon, false);
        let far = island(3, 120.0, IslandKind::Plain, moon, true);
        let tris =
            |m: &IslandMeshes| (m.body.idx.len() + m.glow.as_ref().map_or(0, |g| g.idx.len())) / 3;
        assert!(tris(&far) < 300, "{}", tris(&far));
        assert!(tris(&near) > 10 * tris(&far));
        assert!(far.glow.is_none());
    }

    #[test]
    fn meshes_are_well_formed() {
        let moon = Vec3::Y;
        for kind in [IslandKind::Plain, IslandKind::Great, IslandKind::Nest] {
            let m = island(9, 60.0, kind, moon, false);
            let n = m.body.pos.len() as u32;
            assert!(m.body.idx.iter().all(|&i| i < n));
            assert_eq!(m.body.idx.len() % 3, 0);
            assert_eq!(m.body.col.len(), m.body.pos.len());
            assert!(m.body.nrm.iter().all(|v| v.iter().all(|x| x.is_finite())));
        }
    }

    #[test]
    fn the_nest_top_is_flat_enough_to_stand_on() {
        let m = island(202, 46.0, IslandKind::Nest, Vec3::Y, false);
        // The first vertices are the top's centre and its innermost ring.
        let ring = &m.body.pos[..20];
        assert!(ring.iter().all(|p| p[1].abs() < 1.5), "{ring:?}");
    }
}
