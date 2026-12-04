//! Painting helpers for the kitchen's realistic look: finely tessellated
//! surfaces lit per vertex (wood grain, brushed steel, glazed tile), discs
//! shaded in rings, cylinders lit across their width, and value noise for
//! the irregularities that make food look like food.
//!
//! Everything is built once into a mesh, so detail costs vertices at load,
//! not work per frame.

use dadtainment_sdk::{Color, Shape, Vec2, mix, shade};

pub fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::srgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    rgb(r, g, b).with_alpha(a)
}

/// The default light: from the window, above and to the left.
pub fn lit(c: Color, k: f32) -> Color {
    shade(c, k)
}

fn vert(s: &mut Shape, p: Vec2, c: Color) -> u32 {
    s.pos.push([p.x, p.y]);
    s.col.push(c.0);
    (s.pos.len() - 1) as u32
}

// ---- noise -----------------------------------------------------------------

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x27d4_eb2d)
        ^ (y as u32).wrapping_mul(0x1656_67b1)
        ^ seed.wrapping_mul(0x9e37_79b9);
    h = (h ^ (h >> 15)).wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 13)).wrapping_mul(0xc2b2_ae35);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

/// Smooth value noise, 0..1, one cell per unit.
pub fn noise(p: Vec2, seed: u32) -> f32 {
    let (x0, y0) = (p.x.floor(), p.y.floor());
    let (fx, fy) = (p.x - x0, p.y - y0);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (ix, iy) = (x0 as i32, y0 as i32);
    let a = hash(ix, iy, seed);
    let b = hash(ix + 1, iy, seed);
    let c = hash(ix, iy + 1, seed);
    let d = hash(ix + 1, iy + 1, seed);
    let top = a + (b - a) * sx;
    let bottom = c + (d - c) * sx;
    top + (bottom - top) * sy
}

/// Three octaves of noise, 0..1.
pub fn fbm(p: Vec2, seed: u32) -> f32 {
    (noise(p, seed) * 0.57
        + noise(p * 2.03 + Vec2::new(5.2, 1.3), seed + 1) * 0.29
        + noise(p * 4.11 + Vec2::new(1.7, 9.2), seed + 2) * 0.14)
        .clamp(0.0, 1.0)
}

/// A random number for an index, 0..1 (scatter, sizes).
pub fn rand(i: u32, seed: u32) -> f32 {
    hash(i as i32, 7, seed)
}

// ---- surfaces ----------------------------------------------------------------

/// The point at (u, v) on a four-cornered patch (bottom-left, bottom-right,
/// top-right, top-left).
pub fn at(c: &[Vec2; 4], u: f32, v: f32) -> Vec2 {
    let bottom = c[0].lerp(c[1], u);
    let top = c[3].lerp(c[2], u);
    bottom.lerp(top, v)
}

/// A four-cornered patch (perspective trapezoids too) split into a grid,
/// coloured per vertex by `f(u, v, point)`.
pub fn patch(
    s: &mut Shape,
    c: [Vec2; 4],
    nx: usize,
    ny: usize,
    f: impl Fn(f32, f32, Vec2) -> Color,
) {
    let first = s.pos.len() as u32;
    for j in 0..=ny {
        for i in 0..=nx {
            let (u, v) = (i as f32 / nx as f32, j as f32 / ny as f32);
            let p = at(&c, u, v);
            vert(s, p, f(u, v, p));
        }
    }
    let row = nx as u32 + 1;
    for j in 0..ny as u32 {
        for i in 0..nx as u32 {
            let a = first + j * row + i;
            s.idx
                .extend([a, a + 1, a + row + 1, a, a + row + 1, a + row]);
        }
    }
}

/// A grid laid out by `pos(u, v)` (any shape a grid can bend into: a knife
/// blade, a pan's wall), coloured by `f(u, v, point)`.
pub fn mapped(
    s: &mut Shape,
    nx: usize,
    ny: usize,
    pos: impl Fn(f32, f32) -> Vec2,
    f: impl Fn(f32, f32, Vec2) -> Color,
) {
    let first = s.pos.len() as u32;
    for j in 0..=ny {
        for i in 0..=nx {
            let (u, v) = (i as f32 / nx as f32, j as f32 / ny as f32);
            let p = pos(u, v);
            vert(s, p, f(u, v, p));
        }
    }
    let row = nx as u32 + 1;
    for j in 0..ny as u32 {
        for i in 0..nx as u32 {
            let a = first + j * row + i;
            s.idx
                .extend([a, a + 1, a + row + 1, a, a + row + 1, a + row]);
        }
    }
}

/// An axis-aligned rectangle as a patch.
pub fn rect(
    s: &mut Shape,
    min: Vec2,
    max: Vec2,
    nx: usize,
    ny: usize,
    f: impl Fn(f32, f32, Vec2) -> Color,
) {
    patch(
        s,
        [min, Vec2::new(max.x, min.y), max, Vec2::new(min.x, max.y)],
        nx,
        ny,
        f,
    );
}

/// A disc (ellipse) in rings, its edge pushed in and out by `edge(angle)`
/// (1 = round), coloured by `f(point, radius 0..1, angle)`.
pub fn blob(
    s: &mut Shape,
    centre: Vec2,
    radii: Vec2,
    rings: usize,
    segs: usize,
    edge: impl Fn(f32) -> f32,
    f: impl Fn(Vec2, f32, f32) -> Color,
) {
    let c = vert(s, centre, f(centre, 0.0, 0.0));
    let first = s.pos.len() as u32;
    for k in 1..=rings {
        let r = k as f32 / rings as f32;
        for i in 0..segs {
            let a = i as f32 / segs as f32 * std::f32::consts::TAU;
            let p = centre + Vec2::new(a.cos() * radii.x, a.sin() * radii.y) * r * edge(a);
            vert(s, p, f(p, r, a));
        }
    }
    let n = segs as u32;
    for i in 0..n {
        s.idx.extend([c, first + i, first + (i + 1) % n]);
    }
    for k in 0..rings as u32 - 1 {
        let inner = first + k * n;
        let outer = inner + n;
        for i in 0..n {
            let j = (i + 1) % n;
            s.idx.extend([
                inner + i,
                outer + i,
                outer + j,
                inner + i,
                outer + j,
                inner + j,
            ]);
        }
    }
}

pub fn disc(
    s: &mut Shape,
    centre: Vec2,
    radii: Vec2,
    rings: usize,
    f: impl Fn(Vec2, f32, f32) -> Color,
) {
    blob(s, centre, radii, rings, 48, |_| 1.0, f);
}

/// A ring (annulus) between two radii fractions, coloured by `f(t across
/// 0..1 from inner to outer, angle)`.
pub fn ring(
    s: &mut Shape,
    centre: Vec2,
    radii: Vec2,
    inner: f32,
    outer: f32,
    across: usize,
    f: impl Fn(f32, f32) -> Color,
) {
    let segs = 56;
    let first = s.pos.len() as u32;
    for k in 0..=across {
        let t = k as f32 / across as f32;
        let r = inner + (outer - inner) * t;
        for i in 0..segs {
            let a = i as f32 / segs as f32 * std::f32::consts::TAU;
            vert(
                s,
                centre + Vec2::new(a.cos() * radii.x, a.sin() * radii.y) * r,
                f(t, a),
            );
        }
    }
    let n = segs as u32;
    for k in 0..across as u32 {
        let a0 = first + k * n;
        let b0 = a0 + n;
        for i in 0..n {
            let j = (i + 1) % n;
            s.idx
                .extend([a0 + i, b0 + i, b0 + j, a0 + i, b0 + j, a0 + j]);
        }
    }
}

/// A soft shadow on the surface below something.
pub fn shadow(s: &mut Shape, centre: Vec2, radii: Vec2, strength: f32) {
    s.glow(
        centre,
        radii,
        Color::srgba(0.05, 0.03, 0.02, strength),
        Color::srgba(0.05, 0.03, 0.02, 0.0),
    );
}

/// A soft light (or a highlight) blended over what's below.
pub fn sheen(s: &mut Shape, centre: Vec2, radii: Vec2, color: Color, strength: f32) {
    s.glow(
        centre,
        radii,
        color.with_alpha(strength),
        color.with_alpha(0.0),
    );
}

// ---- tubes -------------------------------------------------------------------

/// A strip along a path, `width(t)` wide (t 0..1 along it), split `across`
/// times so it can be lit like a cylinder: `f(t, side)` with side -1 on the
/// right of the direction of travel, +1 on the left.
pub fn tube(
    s: &mut Shape,
    path: &[Vec2],
    across: usize,
    width: impl Fn(f32) -> f32,
    f: impl Fn(f32, f32) -> Color,
) {
    let n = path.len();
    if n < 2 {
        return;
    }
    let first = s.pos.len() as u32;
    for i in 0..n {
        let t = i as f32 / (n - 1) as f32;
        let prev = path[i.saturating_sub(1)];
        let next = path[(i + 1).min(n - 1)];
        let normal = (next - prev).normalize_or_zero().perp();
        let w = width(t) * 0.5;
        for k in 0..=across {
            let side = -1.0 + 2.0 * k as f32 / across as f32;
            vert(s, path[i] + normal * w * side, f(t, side));
        }
    }
    let row = across as u32 + 1;
    for i in 0..n as u32 - 1 {
        for k in 0..across as u32 {
            let a = first + i * row + k;
            s.idx
                .extend([a, a + row, a + row + 1, a, a + row + 1, a + 1]);
        }
    }
}

/// Cylinder lighting across a tube (side -1..1, the left of travel lit),
/// with a specular streak of strength `spec`.
pub fn cyl(base: Color, side: f32, spec: f32) -> Color {
    let facing = (1.0 - side * side).max(0.0).sqrt();
    let light = (0.62 * facing + 0.5 * side).clamp(0.0, 1.0);
    let c = shade(base, 0.42 + 0.78 * light);
    let streak = (-(side - 0.42).powi(2) / 0.01).exp() * spec;
    mix(c, Color::WHITE, streak)
}

/// A gentle curve through points (Catmull-Rom), `per` points per span.
pub fn smooth(points: &[Vec2], per: usize) -> Vec<Vec2> {
    let n = points.len();
    let mut out = Vec::with_capacity(n * per);
    for i in 0..n - 1 {
        let p0 = points[i.saturating_sub(1)];
        let p1 = points[i];
        let p2 = points[i + 1];
        let p3 = points[(i + 2).min(n - 1)];
        for k in 0..per {
            let t = k as f32 / per as f32;
            let t2 = t * t;
            let t3 = t2 * t;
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

/// A line with a soft edge either side (a drawn line that doesn't look cut
/// out): the core `width` wide, fading out over `soft`.
pub fn soft_line(s: &mut Shape, path: &[Vec2], width: f32, soft: f32, color: Color) {
    let total = width + 2.0 * soft;
    let core = width / total;
    tube(
        s,
        path,
        4,
        |_| total,
        |_, side| {
            let a = if side.abs() <= core {
                1.0
            } else {
                1.0 - (side.abs() - core) / (1.0 - core)
            };
            color.with_alpha(color.alpha() * a.clamp(0.0, 1.0))
        },
    );
}

/// Brushed metal: base colour with fine streaks along x and a broad soft
/// reflection, at a point.
pub fn brushed(base: Color, p: Vec2, seed: u32) -> Color {
    let streak = noise(Vec2::new(p.x * 0.004, p.y * 0.45), seed) * 0.6
        + noise(Vec2::new(p.x * 0.01, p.y * 1.3), seed + 3) * 0.4;
    shade(base, 0.9 + 0.2 * streak)
}
