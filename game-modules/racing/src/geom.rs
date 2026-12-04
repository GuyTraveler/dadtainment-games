//! A small mesh toolkit: lofts
//! of superellipse sections, tubes along a path, solids of revolution about
//! X, airfoil extrusions, boxes, and flat-shaded or smooth normals.
//! Kart space: forward -Z, ground y = 0, metres.

use dadtainment_sdk::Vec2;
use dadtainment_sdk::scene3d::{Mesh3, Tf3, Vec3};

pub fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Adds a vertex with a uv (every mesh here has uvs).
pub fn add(m: &mut Mesh3, p: Vec3, uv: Vec2) -> u32 {
    m.vertex(p, Vec3::Y, Some(uv), None)
}

pub fn quad(m: &mut Mesh3, a: u32, b: u32, c: u32, d: u32) {
    m.tri(a, b, c);
    m.tri(a, c, d);
}

/// Appends `other` (no transform).
pub fn merge(m: &mut Mesh3, other: &Mesh3) {
    m.extend(other, &Tf3::IDENTITY);
}

/// Flips faces so their normals point away from `inside`.
pub fn fix_winding(m: &mut Mesh3, inside: Vec3) {
    for t in m.idx.chunks_exact_mut(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(m.pos[i as usize]));
        let n = (b - a).cross(c - a);
        let cen = (a + b + c) / 3.0 - inside;
        if n.dot(cen) < 0.0 {
            t.swap(1, 2);
        }
    }
}

/// Mirrors in x (faces flipped so they stay outward).
pub fn mirror_x(m: &Mesh3) -> Mesh3 {
    let mut o = m.clone();
    for p in o.pos.iter_mut() {
        p[0] = -p[0];
    }
    for t in o.idx.chunks_exact_mut(3) {
        t.swap(1, 2);
    }
    o
}

/// Unshares vertices (each triangle its own three) and gives every face
/// its flat normal: crisp panels and boxes.
pub fn flat(m: &Mesh3) -> Mesh3 {
    let mut o = Mesh3::new();
    let has_uv = m.uv.len() == m.pos.len();
    for t in m.idx.chunks_exact(3) {
        let p = [t[0], t[1], t[2]].map(|i| Vec3::from(m.pos[i as usize]));
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(Vec3::Y);
        for (k, &i) in t.iter().enumerate() {
            let uv = if has_uv {
                Vec2::from(m.uv[i as usize])
            } else {
                Vec2::ZERO
            };
            o.vertex(p[k], n, Some(uv), None);
        }
        let b = o.pos.len() as u32 - 3;
        o.tri(b, b + 1, b + 2);
    }
    o
}

/// Smooth normals.
pub fn smooth(mut m: Mesh3) -> Mesh3 {
    m.compute_normals();
    m
}

fn superellipse(n: usize, w: f32, h: f32, e: f32) -> Vec<(f32, f32)> {
    (0..n)
        .map(|i| {
            let t = std::f32::consts::TAU * i as f32 / n as f32;
            let (c, s) = (t.cos(), t.sin());
            (
                c.abs().powf(2.0 / e).copysign(c) * w / 2.0,
                s.abs().powf(2.0 / e).copysign(s) * h / 2.0,
            )
        })
        .collect()
}

/// A loft through sections (z, cx, cy, w, h, e): a superellipse ring in
/// XY at each z, capped at both ends unless asked not to.
pub fn loft(
    sections: &[(f32, f32, f32, f32, f32, f32)],
    n: usize,
    cap0: bool,
    cap1: bool,
) -> Mesh3 {
    let mut m = Mesh3::new();
    let mut rings = Vec::new();
    for &(z, cx, cy, w, h, e) in sections {
        let ring: Vec<u32> = superellipse(n, w, h, e)
            .iter()
            .enumerate()
            .map(|(i, &(x, y))| {
                add(
                    &mut m,
                    v3(cx + x, cy + y, z),
                    Vec2::new(i as f32 / n as f32, z),
                )
            })
            .collect();
        rings.push(ring);
    }
    for k in 0..rings.len() - 1 {
        // (Outward from the sections' own centres.)
        let (s0, s1) = (sections[k], sections[k + 1]);
        let axis = v3(
            (s0.1 + s1.1) * 0.5,
            (s0.2 + s1.2) * 0.5,
            (s0.0 + s1.0) * 0.5,
        );
        for i in 0..n {
            let j = (i + 1) % n;
            let (a, b, c) = (rings[k][i], rings[k][j], rings[k + 1][j]);
            let [pa, pb, pc] = [a, b, c].map(|q| Vec3::from(m.pos[q as usize]));
            let nn = (pb - pa).cross(pc - pa);
            let mut out = (pa + pb + pc) / 3.0 - axis;
            out.z = 0.0;
            if nn.dot(out) >= 0.0 {
                quad(
                    &mut m,
                    rings[k][i],
                    rings[k][j],
                    rings[k + 1][j],
                    rings[k + 1][i],
                );
            } else {
                quad(
                    &mut m,
                    rings[k][i],
                    rings[k + 1][i],
                    rings[k + 1][j],
                    rings[k][j],
                );
            }
        }
    }
    for (ring, cap, rev) in [
        (&rings[0], cap0, true),
        (&rings[rings.len() - 1], cap1, false),
    ] {
        if !cap {
            continue;
        }
        let c = ring
            .iter()
            .map(|&i| Vec3::from(m.pos[i as usize]))
            .sum::<Vec3>()
            / n as f32;
        let ci = add(&mut m, c, Vec2::ZERO);
        // The cap faces away from the loft: -Z at a first section with the
        // smaller z.
        let dir = if rev {
            sections[0].0 - sections[1].0
        } else {
            sections[sections.len() - 1].0 - sections[sections.len() - 2].0
        };
        for i in 0..n {
            let j = (i + 1) % n;
            let [pa, pb] = [ring[i], ring[j]].map(|q| Vec3::from(m.pos[q as usize]));
            if (pa - c).cross(pb - c).z * dir >= 0.0 {
                m.tri(ci, ring[i], ring[j]);
            } else {
                m.tri(ci, ring[j], ring[i]);
            }
        }
    }
    smooth(m)
}

/// A tube of radius `r` along a path.
pub fn tube(path: &[Vec3], r: f32, sides: usize, caps: bool) -> Mesh3 {
    let mut m = Mesh3::new();
    let mut rings = Vec::new();
    for k in 0..path.len() {
        let a = path[k.saturating_sub(1)];
        let b = path[(k + 1).min(path.len() - 1)];
        let t = (b - a).normalize_or(Vec3::Z);
        let up = if t.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
        let n1 = up.cross(t).normalize_or(Vec3::X);
        let n2 = t.cross(n1);
        let ring: Vec<u32> = (0..sides)
            .map(|i| {
                let ang = std::f32::consts::TAU * i as f32 / sides as f32;
                let d = n1 * ang.cos() + n2 * ang.sin();
                m.vertex(
                    path[k] + d * r,
                    d,
                    Some(Vec2::new(i as f32 / sides as f32, k as f32)),
                    None,
                )
            })
            .collect();
        rings.push(ring);
    }
    for k in 0..rings.len() - 1 {
        for i in 0..sides {
            let j = (i + 1) % sides;
            quad(
                &mut m,
                rings[k][i],
                rings[k + 1][i],
                rings[k + 1][j],
                rings[k][j],
            );
        }
    }
    if caps {
        for (ring, p, rev) in [
            (&rings[0], path[0], true),
            (&rings[rings.len() - 1], path[path.len() - 1], false),
        ] {
            let c = add(&mut m, p, Vec2::ZERO);
            for i in 0..sides {
                let j = (i + 1) % sides;
                if rev {
                    m.tri(c, ring[i], ring[j]);
                } else {
                    m.tri(c, ring[j], ring[i]);
                }
            }
        }
    }
    m
}

/// A profile [(x, r)] revolved about the X axis (the profile a closed loop).
pub fn revolve_x(profile: &[(f32, f32)], n: usize) -> Mesh3 {
    let mut m = Mesh3::new();
    let rings: Vec<Vec<u32>> = profile
        .iter()
        .enumerate()
        .map(|(k, &(x, r))| {
            (0..n)
                .map(|i| {
                    let a = std::f32::consts::TAU * i as f32 / n as f32;
                    add(
                        &mut m,
                        v3(x, r * a.cos(), r * a.sin()),
                        Vec2::new(i as f32 / n as f32, k as f32 / profile.len() as f32),
                    )
                })
                .collect()
        })
        .collect();
    for k in 0..rings.len() {
        let k2 = (k + 1) % rings.len();
        for i in 0..n {
            let j = (i + 1) % n;
            quad(&mut m, rings[k][i], rings[k][j], rings[k2][j], rings[k2][i]);
        }
    }
    m
}

/// A closed airfoil outline in (z, y): leading edge at z = 0.
pub fn airfoil(chord: f32, thick: f32, camber: f32, n: usize) -> Vec<(f32, f32)> {
    let mut up = Vec::new();
    let mut lo = Vec::new();
    for i in 0..=n {
        let x = (1.0 - (std::f32::consts::PI * i as f32 / n as f32).cos()) / 2.0;
        let yt = 5.0
            * thick
            * (0.2969 * x.sqrt() - 0.126 * x - 0.3516 * x * x + 0.2843 * x.powi(3)
                - 0.1015 * x.powi(4));
        let yc = camber * 4.0 * x * (1.0 - x);
        up.push((x * chord, (yc + yt) * chord));
        lo.push((x * chord, (yc - yt) * chord));
    }
    lo.reverse();
    up.extend(lo[1..lo.len() - 1].iter().copied());
    up
}

/// Extrudes a closed (z, y) outline along X from x0 to x1 (capped);
/// `zt` maps (x, z, y) to the placed (z, y).
pub fn extrude_x(
    outline: &[(f32, f32)],
    x0: f32,
    x1: f32,
    zt: impl Fn(f32, f32, f32) -> (f32, f32),
) -> Mesh3 {
    let mut m = Mesh3::new();
    let n = outline.len();
    let mut ra = Vec::new();
    let mut rb = Vec::new();
    for &(z, y) in outline {
        let (z0, y0) = zt(x0, z, y);
        let (z1, y1) = zt(x1, z, y);
        ra.push(add(&mut m, v3(x0, y0, z0), Vec2::new(z, 0.0)));
        rb.push(add(&mut m, v3(x1, y1, z1), Vec2::new(z, 1.0)));
    }
    for i in 0..n {
        let j = (i + 1) % n;
        quad(&mut m, ra[i], ra[j], rb[j], rb[i]);
    }
    let ca = ra
        .iter()
        .map(|&i| Vec3::from(m.pos[i as usize]))
        .sum::<Vec3>()
        / n as f32;
    let cb = rb
        .iter()
        .map(|&i| Vec3::from(m.pos[i as usize]))
        .sum::<Vec3>()
        / n as f32;
    let (ia, ib) = (add(&mut m, ca, Vec2::ZERO), add(&mut m, cb, Vec2::ZERO));
    for i in 0..n {
        let j = (i + 1) % n;
        m.tri(ia, ra[j], ra[i]);
        m.tri(ib, rb[i], rb[j]);
    }
    m
}

/// A box (centre, size), faces outward, flat-shaded.
pub fn cube(c: Vec3, s: Vec3) -> Mesh3 {
    let mut m = Mesh3::cuboid(s);
    for p in m.pos.iter_mut() {
        *p = (Vec3::from(*p) + c).to_array();
    }
    m
}

/// A box turned about Y by `yaw` (radians) at `c`.
pub fn cube_yaw(c: Vec3, s: Vec3, yaw: f32) -> Mesh3 {
    let mut out = Mesh3::new();
    out.extend(
        &Mesh3::cuboid(s),
        &Tf3::at_v(c).rotated(dadtainment_sdk::scene3d::Quat::from_rotation_y(yaw)),
    );
    out
}

/// An upright frustum (base at y = 0), with UVs; open-ended if `caps` false.
pub fn frustum(r0: f32, r1: f32, h: f32, seg: usize, caps: bool) -> Mesh3 {
    let mut m = Mesh3::new();
    let slope = (r0 - r1) / h;
    for i in 0..=seg {
        let u = i as f32 / seg as f32;
        let a = u * std::f32::consts::TAU;
        let n = v3(a.cos(), slope, a.sin()).normalize();
        m.vertex(
            v3(a.cos() * r0, 0.0, a.sin() * r0),
            n,
            Some(Vec2::new(u, 1.0)),
            None,
        );
        m.vertex(
            v3(a.cos() * r1, h, a.sin() * r1),
            n,
            Some(Vec2::new(u, 0.0)),
            None,
        );
    }
    for i in 0..seg as u32 {
        let a = i * 2;
        m.idx.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
    }
    if caps && r1 > 0.0 {
        let c = m.vertex(v3(0.0, h, 0.0), Vec3::Y, Some(Vec2::splat(0.5)), None);
        let b = m.pos.len() as u32;
        for i in 0..=seg {
            let a = i as f32 / seg as f32 * std::f32::consts::TAU;
            m.vertex(
                v3(a.cos() * r1, h, a.sin() * r1),
                Vec3::Y,
                Some(Vec2::splat(0.5)),
                None,
            );
        }
        for i in 0..seg as u32 {
            m.tri(c, b + i + 1, b + i);
        }
    }
    m
}

/// Translates a mesh in place.
pub fn moved(mut m: Mesh3, d: Vec3) -> Mesh3 {
    for p in m.pos.iter_mut() {
        *p = (Vec3::from(*p) + d).to_array();
    }
    m
}

/// Placed with a transform.
pub fn placed(m: &Mesh3, t: &Tf3) -> Mesh3 {
    let mut o = Mesh3::new();
    o.extend(m, t);
    o
}

pub fn tris(m: &Mesh3) -> usize {
    m.idx.len() / 3
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_faces_outward() {
        let mut m = cube(Vec3::ZERO, Vec3::ONE);
        fix_winding(&mut m, Vec3::ZERO);
        for t in m.idx.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(m.pos[i as usize]));
            assert!((b - a).cross(c - a).dot((a + b + c) / 3.0) > 0.0);
        }
    }

    #[test]
    fn an_airfoil_is_closed_and_thin() {
        let a = airfoil(0.3, 0.1, 0.06, 14);
        assert!(a.len() > 20);
        assert!(
            a.iter()
                .all(|&(z, y)| (-0.01..=0.31).contains(&z) && y.abs() < 0.1)
        );
    }
}
