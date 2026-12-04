//! The storybook world's modelled pieces (made in code, vertex-coloured,
//! one draw each under the toon material): the friendly face every pet and
//! creature wears, the meadow's lollipop and blossom trees, the white
//! picket fence, the sandy path, toadstools, the open storybook the
//! question sits in, and the pond's lily pads, lotus flowers, reeds and
//! dock.
//!
//! Surfaces of revolution (`lathe`) and swept tubes (`tube`) give soft,
//! rounded shapes instead of bare primitives, with enough segments to stay
//! smooth on a TV yet small enough for the phones (each prop is a few
//! hundred to a couple of thousand triangles; the whole set is built once).

use std::f32::consts::{PI, TAU};

use dadtainment_sdk::scene3d::{Mesh3, Quat, Tf3, Vec3};
use dadtainment_sdk::{Color, Vec2, mix};

use crate::art::c;

fn at(x: f32, y: f32, z: f32) -> Tf3 {
    Tf3::at(x, y, z)
}

fn tf(pos: Vec3, rot: Quat, scale: Vec3) -> Tf3 {
    Tf3 { pos, rot, scale }
}

/// Flips any triangle whose face points against its vertices' normals
/// (hand-built pieces then always face outwards).
pub fn orient(m: &mut Mesh3) {
    for t in m.idx.chunks_exact_mut(3) {
        let [a, b, cc] = [t[0], t[1], t[2]].map(|i| Vec3::from(m.pos[i as usize]));
        let face = (b - a).cross(cc - a);
        let n: Vec3 = [t[0], t[1], t[2]]
            .iter()
            .map(|&i| Vec3::from(m.nrm[i as usize]))
            .sum();
        if face.dot(n) < 0.0 {
            t.swap(1, 2);
        }
    }
}

/// A surface of revolution round +y: `profile` is (radius, height) from the
/// top down; smooth normals.
pub fn lathe(profile: &[(f32, f32)], seg: u32, col: impl Fn(f32) -> Color) -> Mesh3 {
    let mut m = Mesh3::new();
    let rows = profile.len() as u32;
    for (j, &(r, y)) in profile.iter().enumerate() {
        let v = j as f32 / (rows - 1).max(1) as f32;
        for i in 0..=seg {
            let u = i as f32 / seg as f32;
            let a = u * TAU;
            m.vertex(
                Vec3::new(a.cos() * r, y, a.sin() * r),
                Vec3::Y,
                Some(Vec2::new(u, v)),
                Some(col(v)),
            );
        }
    }
    let w = seg + 1;
    for j in 0..rows - 1 {
        for i in 0..seg {
            let (a, b) = (j * w + i, (j + 1) * w + i);
            m.idx.extend([a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    m.compute_normals();
    orient_out(&mut m);
    m
}

/// Lathe normals point away from the axis (and up on caps): fix winding.
fn orient_out(m: &mut Mesh3) {
    // compute_normals follows the winding; if most point inwards, flip all.
    let mut score = 0.0;
    for (p, n) in m.pos.iter().zip(&m.nrm) {
        let r = Vec3::new(p[0], 0.0, p[2]);
        score += r.dot(Vec3::from(*n));
    }
    if score < 0.0 {
        for t in m.idx.chunks_exact_mut(3) {
            t.swap(1, 2);
        }
        for n in &mut m.nrm {
            *n = (-Vec3::from(*n)).to_array();
        }
    }
}

/// A tube along `path` (rounded ends), `r` thick.
pub fn tube(path: &[Vec3], r: f32, sides: u32, col: Color) -> Mesh3 {
    let mut m = Mesh3::new();
    let n = path.len();
    let mut prev_side = Vec3::X;
    for (k, &p) in path.iter().enumerate() {
        let dir = if k + 1 < n {
            path[k + 1] - p
        } else {
            p - path[k - 1]
        }
        .normalize_or(Vec3::Y);
        let mut side = prev_side - dir * prev_side.dot(dir);
        if side.length_squared() < 1e-6 {
            side = dir.any_orthonormal_vector();
        }
        let side = side.normalize();
        prev_side = side;
        let up = dir.cross(side);
        for i in 0..=sides {
            let b = i as f32 / sides as f32 * TAU;
            let nn = side * b.cos() + up * b.sin();
            m.vertex(
                p + nn * r,
                nn,
                Some(Vec2::new(i as f32 / sides as f32, k as f32 / n as f32)),
                Some(col),
            );
        }
    }
    let w = sides + 1;
    for k in 0..n as u32 - 1 {
        for i in 0..sides {
            let (a, b) = (k * w + i, (k + 1) * w + i);
            m.idx.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    orient(&mut m);
    for &end in [path[0], path[n - 1]].iter() {
        m.extend(
            &Mesh3::sphere(r, 8, 6).colored(col),
            &at(end.x, end.y, end.z),
        );
    }
    m
}

/// The wide U smile (corners up), on a face looking along +z, centred on
/// `centre`: `width` across, `depth` from the corners down to its middle.
pub fn smile(centre: Vec3, width: f32, depth: f32, thick: f32, col: Color) -> Mesh3 {
    let pts: Vec<Vec3> = (0..=12)
        .map(|i| {
            let t = -1.0 + 2.0 * i as f32 / 12.0;
            // (A U, not a V: flat at the bottom, curling up at the ends.)
            let y = -depth * (1.0 - t * t).powf(0.8);
            Vec3::new(t * width * 0.5, y, -0.02 * width * t * t)
        })
        .map(|p| centre + p)
        .collect();
    tube(&pts, thick, 6, col)
}

/// The friendly face (always smiling): big glossy eyes with two sparkles,
/// the wide U smile, rosy cheeks. Laid on a face looking along +z, the eyes
/// `spread` apart at height `eye_y`, `front` the face's surface there;
/// `size` scales it all. `blush`: how rosy (0 pale .. 1).
pub fn face(m: &mut Mesh3, eye_y: f32, front: f32, spread: f32, size: f32, blush: f32) {
    let ink = c(0.13, 0.08, 0.12);
    let white = Color::WHITE;
    let er = 0.05 * size;
    for s in [-1.0f32, 1.0] {
        let x = s * spread;
        m.extend(
            &Mesh3::sphere(er, 16, 10).colored(ink),
            &tf(
                Vec3::new(x, eye_y, front),
                Quat::IDENTITY,
                Vec3::new(0.9, 1.2, 0.55),
            ),
        );
        // Two sparkles: a big one up and in, a small one below.
        m.extend(
            &Mesh3::sphere(er * 0.36, 8, 6).colored(white),
            &at(
                x - s * er * 0.25 + er * 0.1,
                eye_y + er * 0.42,
                front + er * 0.45,
            ),
        );
        m.extend(
            &Mesh3::sphere(er * 0.15, 6, 4).colored(white),
            &at(x + er * 0.38, eye_y + er * 0.05, front + er * 0.45),
        );
        let rose = mix(c(1.0, 0.82, 0.85), c(1.0, 0.52, 0.62), blush);
        m.extend(
            &Mesh3::sphere(er * 0.8, 10, 6).colored(rose),
            &tf(
                Vec3::new(
                    s * (spread + er * 1.5),
                    eye_y - er * 1.35,
                    front - er * 0.25,
                ),
                Quat::IDENTITY,
                Vec3::new(1.0, 0.55, 0.35),
            ),
        );
    }
    m.extend(
        &smile(
            Vec3::new(0.0, eye_y - er * 1.3, front + er * 0.1),
            spread * 1.15,
            er * 0.95,
            er * 0.2,
            c(0.45, 0.12, 0.2),
        ),
        &Tf3::IDENTITY,
    );
}

// ---- the meadow ------------------------------------------------------------

/// A storybook tree: a slightly curved, tapering trunk and a big round
/// crown (a few soft lobes), green or blossom pink. Origin at its foot.
pub fn lollipop_tree(seed: u32, blossom: bool) -> Mesh3 {
    let mut s = seed.wrapping_mul(2_654_435_761) | 1;
    let mut rnd = move || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        (s % 1000) as f32 / 1000.0
    };
    let bark = c(0.6, 0.4, 0.27);
    let bark2 = c(0.5, 0.33, 0.22);
    let h = 2.0 + rnd() * 0.6;
    let mut m = lathe(
        &[
            (0.0, h + 0.1),
            (0.13, h),
            (0.15, h * 0.5),
            (0.2, 0.15),
            (0.3, 0.0),
            (0.0, 0.0),
        ],
        12,
        |v| mix(bark, bark2, v),
    );
    let (a, b) = if blossom {
        (c(0.98, 0.66, 0.76), c(0.93, 0.52, 0.66))
    } else {
        (c(0.47, 0.76, 0.33), c(0.36, 0.64, 0.27))
    };
    let r = 1.15 + rnd() * 0.3;
    let top = h + r * 0.75;
    m.extend(
        &Mesh3::sphere(r, 24, 16).colored(a),
        &tf(
            Vec3::new(0.0, top, 0.0),
            Quat::IDENTITY,
            Vec3::new(1.0, 0.92, 1.0),
        ),
    );
    for k in 0..3 {
        let ang = k as f32 * 2.2 + rnd();
        let rr = r * (0.55 + rnd() * 0.15);
        m.extend(
            &Mesh3::sphere(rr, 16, 10).colored(if k == 1 { b } else { a }),
            &at(
                ang.cos() * r * 0.6,
                top + (rnd() - 0.6) * r * 0.5,
                ang.sin() * r * 0.45,
            ),
        );
    }
    if blossom {
        // A few white flowers dotted on the crown.
        for k in 0..10 {
            let th = k as f32 * 2.39996;
            let ph = 0.6 + (k % 4) as f32 * 0.25;
            let n = Vec3::new(ph.sin() * th.cos(), ph.cos(), ph.sin() * th.sin());
            m.extend(
                &Mesh3::sphere(0.07, 6, 4).colored(c(1.0, 0.97, 0.95)),
                &at(n.x * r, top + n.y * r * 0.92, n.z * r),
            );
        }
    }
    m
}

/// A white picket fence `len` long along +x from the origin.
pub fn fence(len: f32) -> Mesh3 {
    let mut m = Mesh3::new();
    let white = c(0.98, 0.96, 0.9);
    let shade = c(0.9, 0.88, 0.84);
    let n = (len / 0.3).round() as usize;
    for k in 0..=n {
        let x = k as f32 * len / n as f32;
        m.extend(
            &Mesh3::cuboid(Vec3::new(0.09, 0.62, 0.04)).colored(white),
            &at(x, 0.31, 0.0),
        );
        // A pointed top.
        m.extend(
            &crate::art::cone(0.065, 0.09, 4, white),
            &tf(
                Vec3::new(x, 0.62, 0.0),
                Quat::from_rotation_y(PI * 0.25),
                Vec3::new(1.0, 1.0, 0.45),
            ),
        );
    }
    for y in [0.2f32, 0.46] {
        m.extend(
            &Mesh3::cuboid(Vec3::new(len + 0.1, 0.07, 0.035)).colored(shade),
            &at(len * 0.5, y, -0.035),
        );
    }
    m
}

/// The sandy path winding back from the players' lawn into the hills: a
/// ribbon on the ground with softer edges.
pub fn path() -> Mesh3 {
    let mut m = Mesh3::new();
    let sand = c(0.94, 0.84, 0.64);
    let edge = c(0.84, 0.78, 0.55);
    let steps = 40;
    let mut prev: Option<[u32; 4]> = None;
    for k in 0..=steps {
        let t = k as f32 / steps as f32;
        let z = 1.5 - t * 26.0;
        let x = (t * 3.2).sin() * 1.6 * t + t * 2.0;
        let w = 0.75 * (1.0 - t * 0.55);
        let ids = [
            m.vertex(
                Vec3::new(x - w * 1.25, 0.008, z),
                Vec3::Y,
                Some(Vec2::new(0.0, t)),
                Some(edge),
            ),
            m.vertex(
                Vec3::new(x - w, 0.012, z),
                Vec3::Y,
                Some(Vec2::new(0.2, t)),
                Some(sand),
            ),
            m.vertex(
                Vec3::new(x + w, 0.012, z),
                Vec3::Y,
                Some(Vec2::new(0.8, t)),
                Some(sand),
            ),
            m.vertex(
                Vec3::new(x + w * 1.25, 0.008, z),
                Vec3::Y,
                Some(Vec2::new(1.0, t)),
                Some(edge),
            ),
        ];
        if let Some(p) = prev {
            for j in 0..3 {
                m.idx
                    .extend([p[j], ids[j], p[j + 1], p[j + 1], ids[j], ids[j + 1]]);
            }
        }
        prev = Some(ids);
    }
    orient(&mut m);
    m
}

/// A toadstool: a cream stalk and a red cap with white spots.
pub fn toadstool() -> Mesh3 {
    let mut m = lathe(
        &[
            (0.0, 0.2),
            (0.05, 0.19),
            (0.06, 0.05),
            (0.075, 0.0),
            (0.0, 0.0),
        ],
        10,
        |_| c(0.98, 0.94, 0.86),
    );
    let cap = lathe(
        &[
            (0.0, 0.32),
            (0.08, 0.31),
            (0.15, 0.26),
            (0.18, 0.2),
            (0.16, 0.17),
            (0.0, 0.18),
        ],
        14,
        |_| c(0.92, 0.3, 0.28),
    );
    m.extend(&cap, &Tf3::IDENTITY);
    for k in 0..6 {
        let a = k as f32 * 1.1;
        let rr = if k == 0 { 0.0 } else { 0.1 };
        m.extend(
            &Mesh3::sphere(0.022, 6, 4).colored(Color::WHITE),
            &at(
                a.cos() * rr,
                if k == 0 { 0.32 } else { 0.285 },
                a.sin() * rr,
            ),
        );
    }
    m
}

/// A flower clump for the meadow: a few stems with round five-petal heads
/// (kind picks the colours).
pub fn flower_clump(kind: usize) -> Mesh3 {
    let mut m = Mesh3::new();
    let (petal, centre) = [
        (c(1.0, 0.55, 0.7), c(1.0, 0.85, 0.3)),
        (c(1.0, 0.88, 0.35), c(0.95, 0.55, 0.2)),
        (c(1.0, 1.0, 0.98), c(1.0, 0.82, 0.25)),
        (c(0.68, 0.62, 1.0), c(1.0, 0.95, 0.6)),
    ][kind % 4];
    let green = c(0.36, 0.66, 0.28);
    for (k, (x, z, h)) in [
        (0.0f32, 0.0f32, 0.24f32),
        (0.09, 0.05, 0.18),
        (-0.07, 0.06, 0.2),
    ]
    .into_iter()
    .enumerate()
    {
        m.extend(&Mesh3::cylinder(0.008, h, 5).colored(green), &at(x, 0.0, z));
        for p in 0..5 {
            let a = p as f32 / 5.0 * TAU + k as f32;
            m.extend(
                &Mesh3::sphere(0.035, 8, 5).colored(petal),
                &tf(
                    Vec3::new(x + a.cos() * 0.035, h, z + a.sin() * 0.035),
                    Quat::IDENTITY,
                    Vec3::new(1.0, 0.45, 1.0),
                ),
            );
        }
        m.extend(
            &Mesh3::sphere(0.022, 8, 5).colored(centre),
            &at(x, h + 0.01, z),
        );
    }
    m.extend(
        &Mesh3::sphere(0.09, 8, 5).colored(green),
        &tf(
            Vec3::new(0.0, 0.02, 0.03),
            Quat::IDENTITY,
            Vec3::new(1.4, 0.4, 1.0),
        ),
    );
    m
}

/// Where the storybook's spine sits (book units, -0.5..0.5): near its left
/// edge, so the question and its picture have one big page to themselves
/// (nothing ever crosses the spine), with the left page's edge curling up
/// beside it.
pub const SPINE: f32 = -0.36;
/// The middle of the big right page (book units).
pub const PAGE_MIDDLE: f32 = (SPINE + 0.5) * 0.5;

/// The open storybook the question sits in, facing +z, 1 wide and 0.62
/// high (scaled to the board): a red cloth cover, two cream pages that
/// curve up from the spine at [`SPINE`] (a narrow left page, the big right
/// one), page edges. Origin at its middle.
pub fn storybook() -> Mesh3 {
    let mut m = Mesh3::new();
    let cover = c(0.82, 0.32, 0.27);
    let cover2 = c(0.68, 0.24, 0.22);
    let paper = c(1.0, 0.97, 0.9);
    let edge = c(0.92, 0.86, 0.74);
    // The cover, a little bigger than the pages.
    for (x0, x1) in [(-0.52f32, SPINE), (SPINE, 0.52)] {
        let w = x1 - x0;
        let s = if x0 < SPINE { -1.0 } else { 1.0 };
        m.extend(
            &Mesh3::cuboid(Vec3::new(w, 0.66, 0.025)).colored(cover),
            &tf(
                Vec3::new((x0 + x1) * 0.5, 0.0, -0.03),
                Quat::from_rotation_y(-s * 0.04),
                Vec3::ONE,
            ),
        );
    }
    m.extend(
        &Mesh3::cylinder(0.035, 0.66, 10).colored(cover2),
        &at(SPINE, -0.33, -0.05),
    );
    // Each page block: a stack (the edges) and a curved top page.
    for (s, w) in [(-1.0f32, SPINE + 0.5), (1.0, 0.5 - SPINE)] {
        let mut page = Mesh3::new();
        let (nx, ny) = (16u32, 2u32);
        for j in 0..=ny {
            for i in 0..=nx {
                let u = i as f32 / nx as f32;
                let v = j as f32 / ny as f32;
                // Rises from the spine, then lies flat, curling at the edge.
                let x = SPINE + s * (0.012 + u * (w - 0.03));
                let z = -0.04 * (1.0 - (u * 7.0).min(1.0)).powi(2)
                    + 0.03 * (u * PI).sin() * w.min(0.5) * 2.0
                    + 0.01 * u.powi(6);
                let y = (v - 0.5) * 0.6;
                let n = Vec3::new(-s * 0.2 * (PI * u).cos(), 0.0, 1.0).normalize();
                page.vertex(
                    Vec3::new(x, y, z + 0.02),
                    n,
                    Some(Vec2::new(u, v)),
                    Some(mix(paper, edge, (1.0 - (u * 5.0).min(1.0)) * 0.6)),
                );
            }
        }
        let wv = nx + 1;
        for j in 0..ny {
            for i in 0..nx {
                let (a, b) = (j * wv + i, (j + 1) * wv + i);
                page.idx.extend([a, a + 1, b, a + 1, b + 1, b]);
            }
        }
        orient(&mut page);
        m.extend(&page, &Tf3::IDENTITY);
        m.extend(
            &Mesh3::cuboid(Vec3::new(w - 0.04, 0.6, 0.03)).colored(edge),
            &tf(
                Vec3::new(SPINE + s * w * 0.5, 0.0, 0.0),
                Quat::from_rotation_y(-s * 0.04),
                Vec3::ONE,
            ),
        );
    }
    m
}

/// The book's stand: two wooden posts with round knobs, 1 high (scaled to
/// reach the ground), 0.8 apart; origin between their feet.
pub fn book_stand() -> Mesh3 {
    let wood = c(0.66, 0.45, 0.3);
    let mut m = Mesh3::new();
    for s in [-1.0f32, 1.0] {
        let post = lathe(
            &[
                (0.0, 1.02),
                (0.04, 1.0),
                (0.045, 0.5),
                (0.055, 0.04),
                (0.08, 0.0),
                (0.0, 0.0),
            ],
            10,
            |_| wood,
        );
        m.extend(&post, &at(s * 0.4, 0.0, 0.0));
    }
    m
}

// ---- the pond ----------------------------------------------------------------

/// A lily pad: a flat disc with its notch, a lighter rim and veins, lying
/// on the water (origin at its middle, 1 across).
pub fn lily_pad(shade: f32) -> Mesh3 {
    let mut m = Mesh3::new();
    let a = mix(c(0.3, 0.62, 0.26), c(0.4, 0.72, 0.3), shade);
    let rim = mix(a, c(0.72, 0.86, 0.4), 0.45);
    let seg = 28u32;
    let notch = 0.42;
    let centre = m.vertex(
        Vec3::new(0.0, 0.012, 0.0),
        Vec3::Y,
        Some(Vec2::splat(0.5)),
        Some(mix(a, Color::BLACK, 0.12)),
    );
    let mut ring = Vec::new();
    for i in 0..=seg {
        let ang = notch * 0.5 + i as f32 / seg as f32 * (TAU - notch);
        let p = Vec3::new(ang.cos() * 0.5, 0.0, ang.sin() * 0.5);
        let col = if i % 4 == 0 {
            mix(a, c(0.75, 0.88, 0.45), 0.35)
        } else {
            rim
        };
        ring.push(m.vertex(p, Vec3::Y, Some(Vec2::new(0.5 + p.x, 0.5 + p.z)), Some(col)));
    }
    for i in 0..seg as usize {
        m.tri(centre, ring[i + 1], ring[i]);
    }
    orient(&mut m);
    m
}

/// A lotus flower: two rings of pointed pink petals round a golden heart.
pub fn lotus() -> Mesh3 {
    let mut m = Mesh3::new();
    for (ring, (n, len, tilt)) in [(8usize, 0.13f32, 0.55f32), (6, 0.1, 1.0)]
        .into_iter()
        .enumerate()
    {
        for k in 0..n {
            let a = k as f32 / n as f32 * TAU + ring as f32 * 0.3;
            let col = if ring == 0 {
                c(1.0, 0.72, 0.82)
            } else {
                c(1.0, 0.86, 0.9)
            };
            let mut p = Mesh3::sphere(1.0, 10, 6).colored(col);
            // A pointed petal: squash a ball and pull its tip out.
            for v in &mut p.pos {
                let x = v[0];
                v[0] = (x + 1.0) * 0.5 * len;
                let taper = 1.0 - (x + 1.0) * 0.4;
                v[1] *= 0.02 * taper;
                v[2] *= len * 0.32 * taper;
            }
            p.compute_normals();
            orient_up(&mut p);
            m.extend(
                &p,
                &tf(
                    Vec3::new(0.0, 0.03, 0.0),
                    Quat::from_rotation_y(-a) * Quat::from_rotation_z(tilt),
                    Vec3::ONE,
                ),
            );
        }
    }
    m.extend(
        &Mesh3::sphere(0.035, 8, 6).colored(c(1.0, 0.86, 0.3)),
        &at(0.0, 0.06, 0.0),
    );
    m
}

fn orient_up(m: &mut Mesh3) {
    let s: f32 = m
        .nrm
        .iter()
        .zip(&m.pos)
        .map(|(n, p)| Vec3::from(*n).dot(Vec3::from(*p)))
        .sum();
    if s < 0.0 {
        for t in m.idx.chunks_exact_mut(3) {
            t.swap(1, 2);
        }
        for n in &mut m.nrm {
            *n = (-Vec3::from(*n)).to_array();
        }
    }
}

/// A clump of reeds with cattails (origin at its foot in the water).
pub fn reeds(seed: u32) -> Mesh3 {
    let mut s = seed.wrapping_mul(747_796_405) | 1;
    let mut rnd = move || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        (s % 1000) as f32 / 1000.0
    };
    let mut m = Mesh3::new();
    let greens = [c(0.42, 0.6, 0.24), c(0.5, 0.66, 0.28), c(0.36, 0.52, 0.22)];
    for k in 0..9 {
        let (x, z) = ((rnd() - 0.5) * 0.7, (rnd() - 0.5) * 0.5);
        let h = 0.9 + rnd() * 0.8;
        let lean = (rnd() - 0.5) * 0.35;
        let pts: Vec<Vec3> = (0..5)
            .map(|i| {
                let t = i as f32 / 4.0;
                Vec3::new(x + lean * t * t, h * t, z + lean * 0.4 * t * t)
            })
            .collect();
        m.extend(&tube(&pts, 0.016, 4, greens[k % 3]), &Tf3::IDENTITY);
        if k % 3 == 0 {
            let top = pts[3] + (pts[4] - pts[3]) * 0.4;
            m.extend(
                &lathe(
                    &[(0.0, 0.2), (0.035, 0.17), (0.04, 0.05), (0.0, 0.0)],
                    8,
                    |_| c(0.45, 0.27, 0.15),
                ),
                &at(top.x, top.y - 0.12, top.z),
            );
        }
    }
    m
}

/// The wooden dock the players stand on: planks across, a darker edge,
/// posts down into the water. `w` wide, `d` deep, top at y = 0.
pub fn dock(w: f32, d: f32) -> Mesh3 {
    let mut m = Mesh3::new();
    let woods = [c(0.7, 0.5, 0.32), c(0.64, 0.45, 0.29), c(0.74, 0.54, 0.35)];
    let n = (d / 0.26).round() as usize;
    for k in 0..n {
        let z = -d * 0.5 + (k as f32 + 0.5) * d / n as f32;
        m.extend(
            &Mesh3::cuboid(Vec3::new(w, 0.07, d / n as f32 - 0.025)).colored(woods[k % 3]),
            &at(0.0, -0.035, z),
        );
    }
    for x in [-w * 0.5 + 0.2, -w * 0.2, w * 0.2, w * 0.5 - 0.2] {
        for z in [-d * 0.5 + 0.15, d * 0.5 - 0.15] {
            m.extend(
                &lathe(
                    &[(0.0, 0.16), (0.09, 0.15), (0.1, -0.9), (0.0, -0.9)],
                    10,
                    |_| c(0.55, 0.38, 0.24),
                ),
                &at(x, 0.0, z),
            );
        }
    }
    m
}

// ---- the sky islands ---------------------------------------------------------

/// A floating island: a grassy top (a soft dome edge) over a craggy,
/// tapering rock underside with a few ledges; `r` across, origin at the
/// middle of its top.
pub fn sky_island(r: f32, seed: u32) -> Mesh3 {
    let mut s = seed.wrapping_mul(2_654_435_761) | 1;
    let mut rnd = move || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        (s % 1000) as f32 / 1000.0
    };
    let grass = c(0.48, 0.8, 0.36);
    let grass2 = c(0.4, 0.72, 0.3);
    let rock = c(0.72, 0.6, 0.5);
    let rock2 = c(0.58, 0.47, 0.4);
    let mut m = lathe(
        &[
            (0.0, 0.06),
            (r * 0.7, 0.05),
            (r * 0.97, 0.0),
            (r, -0.12),
            (r * 0.98, -0.22),
        ],
        28,
        |v| mix(grass, grass2, v),
    );
    let depth = r * (1.1 + rnd() * 0.5);
    let under = lathe(
        &[
            (r * 0.98, -0.2),
            (r * 0.9, -depth * 0.25),
            (r * 0.62, -depth * 0.5),
            (r * 0.35, -depth * 0.78),
            (r * 0.08, -depth),
            (0.0, -depth * 1.02),
        ],
        14,
        |v| mix(rock, rock2, v),
    );
    m.extend(&under, &Tf3::IDENTITY);
    // Ledges and crags on the underside.
    for k in 0..6 {
        let a = k as f32 * 1.1 + rnd();
        let y = -depth * (0.25 + rnd() * 0.45);
        let rr = r * (0.75 - (-y / depth) * 0.5);
        m.extend(
            &Mesh3::sphere(r * 0.18, 10, 6).colored(rock2),
            &tf(
                Vec3::new(a.cos() * rr, y, a.sin() * rr),
                Quat::IDENTITY,
                Vec3::new(1.2, 0.7, 1.0),
            ),
        );
    }
    m
}

/// A puffy cloud: a cluster of soft balls, flat underneath (origin at its
/// middle bottom), about 1 across.
pub fn cloud_puff(seed: u32) -> Mesh3 {
    let mut s = seed.wrapping_mul(747_796_405) | 1;
    let mut rnd = move || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        (s % 1000) as f32 / 1000.0
    };
    let white = c(1.0, 1.0, 1.0);
    let shade = c(0.9, 0.93, 1.0);
    let mut m = Mesh3::new();
    for k in 0..6 {
        let x = (k as f32 / 5.0 - 0.5) * 0.9 + (rnd() - 0.5) * 0.1;
        let r = 0.18 + rnd() * 0.16 + if (1..5).contains(&k) { 0.08 } else { 0.0 };
        m.extend(
            &Mesh3::sphere(r, 14, 9).colored(if k % 2 == 0 { white } else { shade }),
            &tf(
                Vec3::new(x, r * 0.6, (rnd() - 0.5) * 0.2),
                Quat::IDENTITY,
                Vec3::new(1.0, 0.85, 0.9),
            ),
        );
    }
    m
}

/// A kite: a diamond of two colours with a bowed tail (origin at its
/// middle, facing +z).
pub fn kite() -> Mesh3 {
    let mut m = cutout(
        &[
            Vec2::new(0.0, 0.55),
            Vec2::new(0.38, 0.0),
            Vec2::new(0.0, -0.75),
            Vec2::new(-0.38, 0.0),
        ],
        Vec2::ZERO,
        0.02,
        c(1.0, 0.45, 0.4),
    );
    m.extend(
        &cutout(
            &[
                Vec2::new(0.0, 0.55),
                Vec2::new(0.38, 0.0),
                Vec2::new(0.0, 0.0),
            ],
            Vec2::new(0.12, 0.18),
            0.02,
            c(1.0, 0.85, 0.3),
        ),
        &Tf3::at(0.0, 0.0, 0.012),
    );
    m.extend(
        &cutout(
            &[
                Vec2::new(0.0, -0.75),
                Vec2::new(-0.38, 0.0),
                Vec2::new(0.0, 0.0),
            ],
            Vec2::new(-0.12, -0.25),
            0.02,
            c(0.4, 0.7, 1.0),
        ),
        &Tf3::at(0.0, 0.0, 0.012),
    );
    let tail: Vec<Vec3> = (0..10)
        .map(|i| {
            let t = i as f32 / 9.0;
            Vec3::new((t * 7.0).sin() * 0.12, -0.75 - t * 1.4, 0.0)
        })
        .collect();
    m.extend(&tube(&tail, 0.012, 4, c(0.95, 0.95, 0.9)), &Tf3::IDENTITY);
    for (k, p) in tail.iter().enumerate().skip(2).step_by(2) {
        let col = [c(1.0, 0.5, 0.6), c(0.5, 0.8, 1.0), c(1.0, 0.85, 0.3)][k % 3];
        m.extend(
            &cutout(
                &[
                    Vec2::new(-0.07, 0.04),
                    Vec2::new(0.0, 0.0),
                    Vec2::new(-0.07, -0.04),
                ],
                Vec2::new(-0.03, 0.0),
                0.01,
                col,
            ),
            &Tf3::at(p.x, p.y, 0.0),
        );
        m.extend(
            &cutout(
                &[
                    Vec2::new(0.07, 0.04),
                    Vec2::new(0.0, 0.0),
                    Vec2::new(0.07, -0.04),
                ],
                Vec2::new(0.03, 0.0),
                0.01,
                col,
            ),
            &Tf3::at(p.x, p.y, 0.0),
        );
    }
    m
}

/// A waterfall pouring off an island's edge into the clouds: a curved
/// ribbon, white at its lip, blue below, misting out (origin at its lip).
pub fn waterfall(h: f32) -> Mesh3 {
    let mut m = Mesh3::new();
    let steps = 14;
    let mut prev: Option<[u32; 3]> = None;
    for k in 0..=steps {
        let t = k as f32 / steps as f32;
        let y = -t * h;
        let z = 0.6 * (t * 2.0).min(1.0).sqrt();
        let w = 0.35 + t * 0.25;
        let col = mix(c(0.95, 0.98, 1.0), c(0.55, 0.78, 1.0), (t * 3.0).min(1.0));
        let col = mix(col, c(0.95, 0.97, 1.0), ((t - 0.75) * 4.0).max(0.0));
        let n = Vec3::new(0.0, 0.2, 1.0).normalize();
        let ids = [
            m.vertex(Vec3::new(-w, y, z), n, Some(Vec2::new(0.0, t)), Some(col)),
            m.vertex(
                Vec3::new(0.0, y, z + 0.06),
                n,
                Some(Vec2::new(0.5, t)),
                Some(mix(col, Color::WHITE, 0.3)),
            ),
            m.vertex(Vec3::new(w, y, z), n, Some(Vec2::new(1.0, t)), Some(col)),
        ];
        if let Some(p) = prev {
            for j in 0..2 {
                m.idx
                    .extend([p[j], ids[j], p[j + 1], p[j + 1], ids[j], ids[j + 1]]);
            }
        }
        prev = Some(ids);
    }
    orient(&mut m);
    m
}

/// A low-poly pine (the sky's tree): three faceted tiers on a short trunk.
pub fn sky_pine(seed: u32) -> Mesh3 {
    let greens = [c(0.3, 0.62, 0.42), c(0.36, 0.7, 0.46), c(0.26, 0.56, 0.4)];
    let col = greens[seed as usize % 3];
    let mut m = lathe(
        &[(0.0, 0.5), (0.09, 0.48), (0.11, 0.0), (0.0, 0.0)],
        6,
        |_| c(0.55, 0.4, 0.3),
    );
    for (k, (y, r, h)) in [
        (0.35f32, 0.62f32, 0.9f32),
        (0.85, 0.48, 0.8),
        (1.3, 0.32, 0.7),
    ]
    .into_iter()
    .enumerate()
    {
        let mut tier = crate::art::cone(r, h, 7, mix(col, Color::WHITE, k as f32 * 0.06));
        tier.compute_normals();
        m.extend(
            &tier,
            &Tf3 {
                pos: Vec3::new(0.0, y, 0.0),
                rot: Quat::from_rotation_y(k as f32 * 0.4 + seed as f32),
                scale: Vec3::ONE,
            },
        );
    }
    m
}

/// A bunch of party balloons tied to a little stake (origin at the stake's
/// foot): round, glossy-looking, on curly strings.
pub fn balloons(seed: u32) -> Mesh3 {
    let cols = [
        c(1.0, 0.42, 0.45),
        c(1.0, 0.82, 0.3),
        c(0.42, 0.68, 1.0),
        c(0.6, 0.86, 0.5),
        c(0.9, 0.55, 1.0),
    ];
    let mut m = lathe(
        &[(0.0, 0.32), (0.025, 0.3), (0.03, 0.0), (0.0, 0.0)],
        6,
        |_| c(0.6, 0.45, 0.3),
    );
    let tops = [
        Vec3::new(-0.28, 1.75, 0.0),
        Vec3::new(0.05, 2.05, 0.08),
        Vec3::new(0.32, 1.7, -0.05),
    ];
    for (k, top) in tops.into_iter().enumerate() {
        let col = cols[(seed as usize + k) % cols.len()];
        let string: Vec<Vec3> = (0..8)
            .map(|i| {
                let t = i as f32 / 7.0;
                Vec3::new(
                    top.x * t + (t * 9.0).sin() * 0.03,
                    0.3 + (top.y - 0.55 - 0.3) * t,
                    top.z * t,
                )
            })
            .collect();
        m.extend(
            &tube(&string, 0.006, 4, c(0.95, 0.95, 0.92)),
            &Tf3::IDENTITY,
        );
        // A balloon: a ball a little taller than wide, with its knot.
        m.extend(
            &Mesh3::sphere(0.24, 18, 12).colored(col),
            &tf(
                top + Vec3::new(0.0, -0.3, 0.0),
                Quat::IDENTITY,
                Vec3::new(1.0, 1.18, 1.0),
            ),
        );
        m.extend(
            &crate::art::cone(0.04, 0.06, 6, col),
            &tf(top + Vec3::new(0.0, -0.6, 0.0), Quat::IDENTITY, Vec3::ONE),
        );
        m.extend(
            &Mesh3::sphere(0.05, 8, 6).colored(Color::WHITE),
            &at(top.x - 0.08, top.y - 0.18, top.z + 0.16),
        );
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sane(m: &Mesh3) {
        assert!(!m.idx.is_empty());
        assert_eq!(m.pos.len(), m.nrm.len());
        assert_eq!(m.pos.len(), m.col.len());
        assert_eq!(m.pos.len(), m.uv.len());
        assert!(m.idx.iter().all(|&i| (i as usize) < m.pos.len()));
        assert!(m.pos.iter().flatten().all(|v| v.is_finite()));
    }

    #[test]
    fn every_prop_is_a_whole_mesh_within_budget() {
        let mut f = Mesh3::new();
        face(&mut f, 0.3, 0.2, 0.08, 1.0, 1.0);
        let props = [
            lollipop_tree(1, false),
            lollipop_tree(2, true),
            fence(3.0),
            path(),
            toadstool(),
            flower_clump(0),
            storybook(),
            book_stand(),
            lily_pad(0.5),
            lotus(),
            reeds(3),
            dock(8.0, 3.0),
            f,
            paper_hills(20.0, 4.0, 4, 1, Color::WHITE),
            paper_tree(0),
            paper_tree(1),
            paper_sun(),
            paper_cloud(),
            sky_island(4.0, 2),
            cloud_puff(1),
            kite(),
            waterfall(6.0),
            sky_pine(1),
            balloons(2),
        ];
        for p in &props {
            sane(p);
            // (Phone budget: every prop well under 10k triangles.)
            assert!(p.idx.len() / 3 < 10_000, "{}", p.idx.len() / 3);
        }
    }

    #[test]
    fn the_smile_curves_up_at_its_corners() {
        // Never a frown: the middle of the mouth is the lowest point.
        let m = smile(Vec3::ZERO, 0.2, 0.05, 0.01, Color::WHITE);
        let low = m.pos.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        let mid: Vec<&[f32; 3]> = m.pos.iter().filter(|p| p[0].abs() < 0.02).collect();
        let ends: Vec<&[f32; 3]> = m.pos.iter().filter(|p| p[0].abs() > 0.09).collect();
        let mid_y = mid.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        let end_y = ends.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        assert!(
            (mid_y - low).abs() < 0.015 && end_y > mid_y + 0.03,
            "{mid_y} {end_y} {low}"
        );
    }
}

// ---- the paper woods (a pop-up book) -----------------------------------------

/// A flat paper cut-out: the 2D outline `pts` (x right, y up; star-shaped
/// round its first point's... round `centre`) extruded `depth` thick along
/// z, front facing +z, in one colour, the edge a little darker.
pub fn cutout(pts: &[Vec2], centre: Vec2, depth: f32, col: Color) -> Mesh3 {
    let mut m = Mesh3::new();
    // (A cut paper edge reads lighter: the card's white core.)
    let edge = mix(col, c(1.0, 0.98, 0.94), 0.55);
    let n = pts.len();
    for (z, nz) in [(depth * 0.5, 1.0f32), (-depth * 0.5, -1.0)] {
        let c = m.vertex(
            Vec3::new(centre.x, centre.y, z),
            Vec3::new(0.0, 0.0, nz),
            Some(Vec2::new(0.5, 0.5)),
            Some(col),
        );
        let ring: Vec<u32> = pts
            .iter()
            .map(|p| {
                m.vertex(
                    Vec3::new(p.x, p.y, z),
                    Vec3::new(0.0, 0.0, nz),
                    Some(Vec2::new(p.x, p.y)),
                    Some(col),
                )
            })
            .collect();
        for i in 0..n {
            m.tri(c, ring[i], ring[(i + 1) % n]);
        }
    }
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        let d = b - a;
        let nn = Vec3::new(d.y, -d.x, 0.0).normalize_or(Vec3::X);
        let q = [
            m.vertex(
                Vec3::new(a.x, a.y, depth * 0.5),
                nn,
                Some(Vec2::ZERO),
                Some(edge),
            ),
            m.vertex(
                Vec3::new(b.x, b.y, depth * 0.5),
                nn,
                Some(Vec2::X),
                Some(edge),
            ),
            m.vertex(
                Vec3::new(b.x, b.y, -depth * 0.5),
                nn,
                Some(Vec2::ONE),
                Some(edge),
            ),
            m.vertex(
                Vec3::new(a.x, a.y, -depth * 0.5),
                nn,
                Some(Vec2::Y),
                Some(edge),
            ),
        ];
        m.tri(q[0], q[1], q[2]);
        m.tri(q[0], q[2], q[3]);
    }
    orient(&mut m);
    m
}

/// A layer of paper hills `w` wide, up to `h` high, with a few soft bumps
/// (origin at its bottom middle).
pub fn paper_hills(w: f32, h: f32, bumps: usize, seed: u32, col: Color) -> Mesh3 {
    let mut s = seed.wrapping_mul(2_654_435_761) | 1;
    let mut rnd = move || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        (s % 1000) as f32 / 1000.0
    };
    let phase: Vec<f32> = (0..bumps).map(|_| rnd()).collect();
    let mut pts = vec![Vec2::new(w * 0.5, 0.0)];
    let steps = 48;
    for i in 0..=steps {
        let u = 1.0 - i as f32 / steps as f32;
        let x = (u - 0.5) * w;
        let mut y = 0.0f32;
        for (k, p) in phase.iter().enumerate() {
            let c = (k as f32 + 0.5) / bumps as f32;
            let d = (u - c) * bumps as f32 * 1.6;
            y = y.max((1.0 - d * d).max(0.0).sqrt() * (0.55 + 0.45 * p));
        }
        pts.push(Vec2::new(x, h * (0.12 + 0.88 * y)));
    }
    pts.push(Vec2::new(-w * 0.5, 0.0));
    cutout(&pts, Vec2::new(0.0, 0.01), 0.04, col)
}

/// A pop-up paper tree on a little fold-out stand: a pine (three
/// triangles) or a round tree, in one of a few paper colours.
pub fn paper_tree(kind: usize) -> Mesh3 {
    let greens = [
        c(0.42, 0.68, 0.36),
        c(0.94, 0.62, 0.3),
        c(0.36, 0.58, 0.4),
        c(0.98, 0.78, 0.36),
    ];
    let col = greens[kind % greens.len()];
    let trunk = c(0.62, 0.44, 0.3);
    let mut m = cutout(
        &[
            Vec2::new(-0.07, 0.0),
            Vec2::new(0.07, 0.0),
            Vec2::new(0.06, 0.7),
            Vec2::new(-0.06, 0.7),
        ],
        Vec2::new(0.0, 0.35),
        0.03,
        trunk,
    );
    if kind % 2 == 0 {
        for (k, (y, w)) in [(0.45f32, 0.75f32), (0.85, 0.6), (1.2, 0.45)]
            .into_iter()
            .enumerate()
        {
            let tri = [
                Vec2::new(-w, y),
                Vec2::new(w, y),
                Vec2::new(0.0, y + 0.75 - k as f32 * 0.1),
            ];
            m.extend(
                &cutout(
                    &tri,
                    Vec2::new(0.0, y + 0.2),
                    0.035,
                    mix(col, Color::WHITE, k as f32 * 0.06),
                ),
                &Tf3::at(0.0, 0.0, 0.01 * k as f32),
            );
        }
    } else {
        let ring: Vec<Vec2> = (0..28)
            .map(|i| {
                let a = i as f32 / 28.0 * TAU;
                Vec2::new(a.cos() * 0.6, 1.25 + a.sin() * 0.62)
            })
            .collect();
        m.extend(
            &cutout(&ring, Vec2::new(0.0, 1.25), 0.035, col),
            &Tf3::at(0.0, 0.0, 0.01),
        );
    }
    // The fold-out stand behind it (a pop-up's tab).
    m.extend(
        &cutout(
            &[
                Vec2::new(-0.05, 0.0),
                Vec2::new(0.05, 0.0),
                Vec2::new(0.02, 0.5),
                Vec2::new(-0.02, 0.5),
            ],
            Vec2::new(0.0, 0.2),
            0.02,
            mix(trunk, Color::WHITE, 0.3),
        ),
        &Tf3 {
            pos: Vec3::new(0.0, 0.0, -0.18),
            rot: Quat::from_rotation_x(-0.5),
            scale: Vec3::ONE,
        },
    );
    m
}

/// A paper sun: a disc with pointed rays (origin at its middle).
pub fn paper_sun() -> Mesh3 {
    let pts: Vec<Vec2> = (0..32)
        .map(|i| {
            let a = i as f32 / 32.0 * TAU;
            let r = if i % 2 == 0 { 1.0 } else { 0.78 };
            Vec2::new(a.cos() * r, a.sin() * r)
        })
        .collect();
    let mut m = cutout(&pts, Vec2::ZERO, 0.05, c(1.0, 0.8, 0.3));
    let disc: Vec<Vec2> = (0..28)
        .map(|i| {
            let a = i as f32 / 28.0 * TAU;
            Vec2::new(a.cos() * 0.62, a.sin() * 0.62)
        })
        .collect();
    m.extend(
        &cutout(&disc, Vec2::ZERO, 0.05, c(1.0, 0.9, 0.5)),
        &Tf3::at(0.0, 0.0, 0.03),
    );
    m
}

/// A paper cloud cut-out: the upper edge of a few round puffs.
pub fn paper_cloud() -> Mesh3 {
    let puffs = [
        (-0.6f32, 0.0f32, 0.35f32),
        (-0.15, 0.1, 0.45),
        (0.35, 0.06, 0.38),
        (0.75, -0.02, 0.28),
    ];
    let mut outline = vec![Vec2::new(1.03, 0.0)];
    for i in 0..=40 {
        let x = 1.03 - i as f32 / 40.0 * 1.98;
        let y = puffs
            .iter()
            .map(|&(cx, cy, r)| {
                let d = x - cx;
                if d.abs() < r {
                    (r * r - d * d).sqrt() + cy
                } else {
                    0.0
                }
            })
            .fold(0.0f32, f32::max);
        outline.push(Vec2::new(x, y.max(0.02)));
    }
    outline.push(Vec2::new(-0.95, 0.0));
    cutout(&outline, Vec2::new(0.0, 0.05), 0.04, c(1.0, 0.98, 0.95))
}
