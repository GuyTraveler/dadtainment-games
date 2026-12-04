//! Mesh helpers for the lounge: lathed shapes (pins, lamp shades),
//! boxes with uvs in metres (so a texture tiles at its true size), the
//! bowling ball with its finger holes, soft glow quads. Every mesh carries
//! uvs and vertex colours, so any of them can be merged into one draw.

use dadtainment_sdk::scene3d::{Mesh3, Tf3, Vec3};
use dadtainment_sdk::{Color, Vec2, shade};

/// Every vertex `c`, and uvs if it had none (merging needs both on all).
pub fn tint(mut m: Mesh3, c: Color) -> Mesh3 {
    if m.uv.len() != m.pos.len() {
        m.uv = vec![[0.0, 0.0]; m.pos.len()];
    }
    m.colored(c)
}

/// A box centred on the origin with uvs in metres times `per_m` (a
/// texture tiles `per_m` times a metre), every vertex `c`.
pub fn slab(size: Vec3, per_m: Vec2, c: Color) -> Mesh3 {
    let mut m = Mesh3::cuboid(size);
    for f in 0..m.pos.len() / 4 {
        let p = |i: usize| Vec3::from(m.pos[f * 4 + i]);
        let (lu, lv) = (p(0).distance(p(1)), p(1).distance(p(2)));
        for i in 0..4 {
            let uv = m.uv[f * 4 + i];
            m.uv[f * 4 + i] = [uv[0] * lu * per_m.x, uv[1] * lv * per_m.y];
        }
    }
    m.colored(c)
}

/// A box standing on y = 0 (its base centred on the origin).
pub fn block(size: Vec3, per_m: Vec2, c: Color) -> Mesh3 {
    let mut m = slab(size, per_m, c);
    for p in &mut m.pos {
        p[1] += size.y * 0.5;
    }
    m
}

/// A shape turned on a lathe about +Y: `profile` is (radius, height) from
/// the bottom up; `color` by height. Smooth normals, u around, v up.
pub fn lathe(profile: &[(f32, f32)], segments: u32, color: impl Fn(f32) -> Color) -> Mesh3 {
    let mut m = Mesh3::new();
    let n = segments as usize;
    let top = profile.last().map_or(1.0, |p| p.1).max(1e-3);
    for &(r, y) in profile {
        for i in 0..=n {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            let p = Vec3::new(a.cos() * r, y, a.sin() * r);
            m.vertex(
                p,
                Vec3::Y,
                Some(Vec2::new(i as f32 / n as f32, y / top)),
                Some(color(y)),
            );
        }
    }
    let w = (n + 1) as u32;
    for j in 0..profile.len() as u32 - 1 {
        for i in 0..n as u32 {
            let (a, b) = (j * w + i, (j + 1) * w + i);
            m.idx.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    m.compute_normals();
    m
}

/// A tenpin: 15 inches tall, its widest 4.77 in, with two red neck
/// stripes (base at y = 0).
pub fn pin() -> Mesh3 {
    let profile = [
        (0.0, 0.0),
        (0.026, 0.0),
        (0.034, 0.012),
        (0.046, 0.04),
        (0.056, 0.08),
        (0.0605, 0.115),
        (0.057, 0.15),
        (0.047, 0.19),
        (0.033, 0.225),
        (0.0235, 0.252),
        (0.0228, 0.27),
        (0.027, 0.296),
        (0.032, 0.322),
        (0.031, 0.345),
        (0.024, 0.366),
        (0.012, 0.378),
        (0.0, 0.381),
    ];
    let white = Color::srgb(0.98, 0.96, 0.92);
    let red = Color::srgb(0.82, 0.08, 0.1);
    lathe(&profile, 16, |y| {
        if (0.236..0.25).contains(&y) || (0.258..0.272).contains(&y) {
            red
        } else {
            white
        }
    })
}

/// A bowling ball of radius `r`: white (the material gives its colour), a
/// soft marbling, and three finger holes on top.
pub fn ball(r: f32) -> Mesh3 {
    let mut m = Mesh3::sphere(r, 28, 18);
    let holes = [
        Vec3::new(0.0, 0.93, -0.36),
        Vec3::new(-0.22, 0.86, 0.46),
        Vec3::new(0.22, 0.86, 0.46),
    ]
    .map(|v| v.normalize());
    let cols: Vec<[f32; 4]> = m
        .nrm
        .iter()
        .map(|n| {
            let n = Vec3::from(*n);
            let hole = holes.iter().any(|h| n.dot(*h) > 0.985);
            if hole {
                return Color::srgb(0.06, 0.06, 0.07).to_linear_array();
            }
            let swirl = ((n.x * 5.0 + n.y * 3.0).sin() * (n.z * 4.0 - n.y * 2.0).cos()) * 0.5 + 0.5;
            let k = 0.78 + 0.22 * swirl;
            Color::srgb(k, k, k).to_linear_array()
        })
        .collect();
    m.col = cols;
    m
}

/// A flat disc on y = 0 facing +Y: a centre colour fading to the rim's
/// (glows, shadows, rings).
pub fn disc(r: f32, segments: u32, centre: Color, rim: Color) -> Mesh3 {
    let mut m = Mesh3::new();
    let c = m.vertex(Vec3::ZERO, Vec3::Y, Some(Vec2::splat(0.5)), Some(centre));
    for i in 0..=segments {
        let a = i as f32 / segments as f32 * std::f32::consts::TAU;
        m.vertex(
            Vec3::new(a.cos() * r, 0.0, a.sin() * r),
            Vec3::Y,
            Some(Vec2::new(0.5 + a.cos() * 0.5, 0.5 + a.sin() * 0.5)),
            Some(rim),
        );
    }
    for i in 0..segments {
        m.tri(c, c + 2 + i, c + 1 + i);
    }
    m
}

/// A ring on y = 0 (inner to outer radius), the colour fading out at both
/// edges (a glow ring under a bowler's feet).
pub fn ring(inner: f32, outer: f32, segments: u32, c: Color) -> Mesh3 {
    let mut m = Mesh3::new();
    let mid = (inner + outer) * 0.5;
    let clear = Color::srgba(0.0, 0.0, 0.0, 0.0);
    for i in 0..=segments {
        let a = i as f32 / segments as f32 * std::f32::consts::TAU;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        for (r, col) in [(inner, clear), (mid, c), (outer, clear)] {
            m.vertex(
                d * r,
                Vec3::Y,
                Some(Vec2::new(i as f32 / segments as f32, r)),
                Some(col),
            );
        }
    }
    for i in 0..segments {
        let (a, b) = (i * 3, (i + 1) * 3);
        for k in 0..2 {
            m.idx
                .extend([a + k, a + k + 1, b + k, b + k, a + k + 1, b + k + 1]);
        }
    }
    m
}

/// A soft streak on y = 0 along -Z from the origin: full colour at the
/// head (z = 0) fading to nothing `len` behind (+Z), `w` wide with soft
/// sides (a rolling ball's trail, drawn additive).
pub fn streak(w: f32, len: f32, c: Color) -> Mesh3 {
    let mut m = Mesh3::new();
    let clear = Color::srgba(0.0, 0.0, 0.0, 0.0);
    let rows = 6;
    for j in 0..=rows {
        let t = j as f32 / rows as f32;
        let fade = (1.0 - t).powf(1.6);
        let mid = shade(c, fade);
        for (x, col) in [(-0.5, clear), (0.0, mid), (0.5, clear)] {
            m.vertex(
                Vec3::new(x * w, 0.0, t * len),
                Vec3::Y,
                Some(Vec2::new(x + 0.5, t)),
                Some(col),
            );
        }
    }
    for j in 0..rows {
        let (a, b) = (j * 3, (j + 1) * 3);
        for k in 0..2 {
            m.idx
                .extend([a + k, b + k, a + k + 1, a + k + 1, b + k, b + k + 1]);
        }
    }
    m
}

/// A retro starburst: a flat star facing +Z (on z = 0).
pub fn starburst(r: f32, points: u32, c: Color) -> Mesh3 {
    let mut m = Mesh3::new();
    let ctr = m.vertex(Vec3::ZERO, Vec3::Z, Some(Vec2::splat(0.5)), Some(c));
    let n = points * 2;
    for i in 0..=n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU + std::f32::consts::FRAC_PI_2;
        let rr = if i % 2 == 0 { r } else { r * 0.42 };
        m.vertex(
            Vec3::new(a.cos() * rr, a.sin() * rr, 0.0),
            Vec3::Z,
            Some(Vec2::ZERO),
            Some(c),
        );
    }
    for i in 0..n {
        m.tri(ctr, ctr + 1 + i, ctr + 2 + i);
    }
    m
}

/// A pendant lamp: an open conical shade (rim at y = 0, top at `h`) over
/// a bulb, hung from its flex. Shade and bulb are separate meshes (the
/// bulb glows); the flex goes with the shade.
pub fn lamp_shade(r: f32, h: f32, flex: f32) -> Mesh3 {
    let mut m = lathe(
        &[(r, 0.0), (r * 0.98, 0.01), (r * 0.3, h), (0.012, h + 0.01)],
        20,
        |_| Color::WHITE,
    );
    let cord = tint(Mesh3::cylinder(0.006, flex, 6), Color::srgb(0.2, 0.2, 0.2));
    m.extend(&cord, &Tf3::at(0.0, h, 0.0));
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn whole(m: &Mesh3) {
        assert!(!m.idx.is_empty());
        assert_eq!(m.nrm.len(), m.pos.len());
        assert_eq!(m.uv.len(), m.pos.len());
        assert_eq!(m.col.len(), m.pos.len());
        assert!(m.idx.iter().all(|&i| (i as usize) < m.pos.len()));
        assert!(m.pos.iter().flatten().all(|v| v.is_finite()));
    }

    #[test]
    fn meshes_are_whole_and_mergeable() {
        for m in [
            pin(),
            ball(0.109),
            disc(0.5, 16, Color::WHITE, Color::BLACK),
            ring(0.3, 0.5, 24, Color::WHITE),
            streak(0.2, 2.0, Color::WHITE),
            starburst(0.3, 8, Color::WHITE),
            lamp_shade(0.3, 0.3, 0.6),
            slab(Vec3::ONE, Vec2::ONE, Color::WHITE),
            block(Vec3::ONE, Vec2::ONE, Color::WHITE),
        ] {
            whole(&m);
        }
        let mut merged = pin();
        merged.extend(
            &slab(Vec3::ONE, Vec2::ONE, Color::WHITE),
            &Tf3::at(1.0, 0.0, 0.0),
        );
        whole(&merged);
    }

    #[test]
    fn the_pin_is_regulation_size() {
        let m = pin();
        let top = m.pos.iter().map(|p| p[1]).fold(0.0, f32::max);
        let wide = m
            .pos
            .iter()
            .map(|p| (p[0] * p[0] + p[2] * p[2]).sqrt())
            .fold(0.0, f32::max);
        assert!((top - 0.381).abs() < 1e-3 && (wide - 0.0605).abs() < 1e-3);
    }

    #[test]
    fn slab_uvs_are_in_metres() {
        let m = slab(Vec3::new(2.0, 1.0, 4.0), Vec2::ONE, Color::WHITE);
        let max_u = m.uv.iter().map(|uv| uv[0].max(uv[1])).fold(0.0, f32::max);
        assert!((max_u - 4.0).abs() < 1e-4);
    }
}
