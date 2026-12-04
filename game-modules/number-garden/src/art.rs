//! The garden's 3D pieces, made in code: plants (one kind per strand of
//! the ladder), the buddy and its accessories, the answer bubbles' seeds,
//! the meadow's trees, hills and wild flowers, the garden beds. Every
//! piece is a vertex-coloured mesh under a shared material (vertex colours
//! multiply the base colour), so a whole plant is one draw.

use std::f32::consts::{PI, TAU};

use dadtainment_sdk::Color;
use dadtainment_sdk::scene3d::{Mesh3, Quat, Tf3, Vec3};

use crate::skills::Strand;

/// A colour from sRGB 0..1.
pub fn c(r: f32, g: f32, b: f32) -> Color {
    Color::srgb(r, g, b)
}

pub fn ball(r: f32, col: Color) -> Mesh3 {
    // (Smooth enough for the close-up creatures from the play camera.)
    Mesh3::sphere(r, 26, 16).colored(col)
}

fn small_ball(r: f32, col: Color) -> Mesh3 {
    Mesh3::sphere(r, 10, 6).colored(col)
}

/// A cone (base at y = 0, tip up), with uvs (merges with the rest).
pub fn cone(r: f32, h: f32, seg: u32, col: Color) -> Mesh3 {
    let mut m = Mesh3::new();
    let slope = (r / h).atan();
    for i in 0..seg {
        let (a0, a1) = (
            i as f32 / seg as f32 * TAU,
            (i + 1) as f32 / seg as f32 * TAU,
        );
        let n = |a: f32| Vec3::new(a.cos() * slope.cos(), slope.sin(), a.sin() * slope.cos());
        let p0 = m.vertex(
            Vec3::new(a0.cos() * r, 0.0, a0.sin() * r),
            n(a0),
            Some([0.0, 1.0].into()),
            Some(col),
        );
        let p1 = m.vertex(
            Vec3::new(a1.cos() * r, 0.0, a1.sin() * r),
            n(a1),
            Some([1.0, 1.0].into()),
            Some(col),
        );
        let tip = m.vertex(
            Vec3::new(0.0, h, 0.0),
            n((a0 + a1) * 0.5),
            Some([0.5, 0.0].into()),
            Some(col),
        );
        m.tri(p0, tip, p1);
    }
    m
}

/// A ring (torus) round the y axis.
pub fn torus(big: f32, small: f32, seg: u32, col: Color) -> Mesh3 {
    let mut m = Mesh3::new();
    let ring = 8u32;
    for i in 0..=seg {
        let a = i as f32 / seg as f32 * TAU;
        let centre = Vec3::new(a.cos() * big, 0.0, a.sin() * big);
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        for j in 0..=ring {
            let b = j as f32 / ring as f32 * TAU;
            let n = out * b.cos() + Vec3::Y * b.sin();
            m.vertex(
                centre + n * small,
                n,
                Some([i as f32 / seg as f32, j as f32 / ring as f32].into()),
                Some(col),
            );
        }
    }
    let w = ring + 1;
    for i in 0..seg {
        for j in 0..ring {
            let (a, b) = (i * w + j, (i + 1) * w + j);
            m.idx.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    m
}

fn cyl(r: f32, h: f32, col: Color) -> Mesh3 {
    Mesh3::cylinder(r, h, 8).colored(col)
}

fn at(x: f32, y: f32, z: f32) -> Tf3 {
    Tf3::at(x, y, z)
}

fn tf(pos: Vec3, rot: Quat, scale: Vec3) -> Tf3 {
    Tf3 { pos, rot, scale }
}

/// A petal or a leaf: a flattened ball, pointing along +x from the origin.
fn petal(len: f32, wide: f32, col: Color) -> Mesh3 {
    let mut m = Mesh3::new();
    m.extend(
        &small_ball(1.0, col),
        &tf(
            Vec3::new(len * 0.5, 0.0, 0.0),
            Quat::IDENTITY,
            Vec3::new(len * 0.5, wide * 0.12, wide * 0.5),
        ),
    );
    m
}

/// A ring of `n` petals round +y at height y, tilted up by `tilt`.
fn petals(
    m: &mut Mesh3,
    n: usize,
    y: f32,
    len: f32,
    wide: f32,
    tilt: f32,
    col: impl Fn(usize) -> Color,
) {
    for k in 0..n {
        let a = k as f32 / n as f32 * TAU;
        let rot = Quat::from_rotation_y(-a) * Quat::from_rotation_z(tilt);
        m.extend(
            &petal(len, wide, col(k)),
            &tf(Vec3::new(0.0, y, 0.0), rot, Vec3::ONE),
        );
    }
}

fn stem(m: &mut Mesh3, h: f32) {
    let green = c(0.24, 0.55, 0.2);
    m.extend(&cyl(0.012, h, green), &at(0.0, 0.0, 0.0));
    // Two leaves.
    for (y, a) in [(h * 0.3, 0.4f32), (h * 0.55, PI + 0.6)] {
        m.extend(
            &petal(0.09, 0.05, c(0.3, 0.62, 0.22)),
            &tf(
                Vec3::new(0.0, y, 0.0),
                Quat::from_rotation_y(a) * Quat::from_rotation_z(0.5),
                Vec3::ONE,
            ),
        );
    }
}

/// The plant each strand grows when one of its skills is mastered
/// (`glow`: the decimals' lanterns also have a glowing part).
pub fn plant(strand: Strand) -> (Mesh3, Option<Mesh3>) {
    let mut m = Mesh3::new();
    let mut glow = None;
    match strand {
        // A daisy: white petals round a golden middle.
        Strand::Counting => {
            stem(&mut m, 0.34);
            petals(&mut m, 12, 0.34, 0.075, 0.04, 0.25, |_| c(0.98, 0.97, 0.94));
            m.extend(
                &small_ball(0.032, c(1.0, 0.78, 0.12)),
                &tf(
                    Vec3::new(0.0, 0.345, 0.0),
                    Quat::IDENTITY,
                    Vec3::new(1.0, 0.6, 1.0),
                ),
            );
        }
        // A tulip: a cup of petals.
        Strand::AddSub => {
            stem(&mut m, 0.38);
            petals(&mut m, 6, 0.36, 0.1, 0.07, 1.2, |k| {
                if k % 2 == 0 {
                    c(0.95, 0.3, 0.42)
                } else {
                    c(0.98, 0.42, 0.52)
                }
            });
        }
        // A sunflower: tall, a big face turned to the players.
        Strand::PlaceValue => {
            stem(&mut m, 0.62);
            let face = Quat::from_rotation_x(PI * 0.5 - 0.25);
            let mut head = Mesh3::new();
            petals(&mut head, 16, 0.0, 0.1, 0.05, 0.05, |k| {
                if k % 2 == 0 {
                    c(1.0, 0.8, 0.1)
                } else {
                    c(1.0, 0.7, 0.05)
                }
            });
            head.extend(
                &small_ball(0.06, c(0.42, 0.24, 0.1)),
                &tf(Vec3::ZERO, Quat::IDENTITY, Vec3::new(1.0, 0.45, 1.0)),
            );
            m.extend(&head, &tf(Vec3::new(0.0, 0.64, 0.0), face, Vec3::ONE));
        }
        // A little fruit tree: a round crown with oranges.
        Strand::Times => {
            m.extend(&cyl(0.025, 0.36, c(0.45, 0.3, 0.17)), &at(0.0, 0.0, 0.0));
            m.extend(
                &ball(0.2, c(0.28, 0.6, 0.24)),
                &tf(
                    Vec3::new(0.0, 0.48, 0.0),
                    Quat::IDENTITY,
                    Vec3::new(1.0, 0.85, 1.0),
                ),
            );
            for k in 0..7 {
                let a = k as f32 / 7.0 * TAU;
                let y = 0.42 + (k % 3) as f32 * 0.06;
                m.extend(
                    &small_ball(0.035, c(1.0, 0.55, 0.12)),
                    &at(a.cos() * 0.18, y, a.sin() * 0.18),
                );
            }
        }
        // A pinwheel flower: petals in two colours, like slices of a
        // fraction.
        Strand::Fractions => {
            stem(&mut m, 0.4);
            let face = Quat::from_rotation_x(PI * 0.5 - 0.2);
            let mut head = Mesh3::new();
            petals(&mut head, 8, 0.0, 0.11, 0.08, 0.0, |k| {
                if k < 3 {
                    c(0.62, 0.38, 0.95)
                } else {
                    c(0.98, 0.86, 1.0)
                }
            });
            head.extend(&small_ball(0.03, c(1.0, 0.9, 0.3)), &Tf3::IDENTITY);
            m.extend(&head, &tf(Vec3::new(0.0, 0.42, 0.0), face, Vec3::ONE));
        }
        // A lantern flower: a bell hanging from a curved stem, glowing.
        Strand::Decimals => {
            stem(&mut m, 0.42);
            m.extend(
                &cyl(0.01, 0.12, c(0.24, 0.55, 0.2)),
                &tf(
                    Vec3::new(0.0, 0.42, 0.0),
                    Quat::from_rotation_z(-1.1),
                    Vec3::ONE,
                ),
            );
            let mut g = Mesh3::new();
            g.extend(
                &cone(0.07, 0.11, 10, c(1.0, 0.82, 0.4)),
                &tf(Vec3::new(0.11, 0.32, 0.0), Quat::IDENTITY, Vec3::ONE),
            );
            g.extend(&small_ball(0.03, c(1.0, 0.95, 0.7)), &at(0.11, 0.32, 0.0));
            glow = Some(g);
        }
        // Bluebells for reading: little bells nodding along a stem.
        Strand::Words => {
            stem(&mut m, 0.4);
            for k in 0..4 {
                let a = k as f32 * 1.7;
                let (x, z, y) = (a.cos() * 0.06, a.sin() * 0.06, 0.4 - k as f32 * 0.06);
                m.extend(
                    &cone(0.035, 0.07, 8, c(0.42, 0.5, 0.98)),
                    &tf(
                        Vec3::new(x, y - 0.06, z),
                        Quat::from_rotation_z(0.25),
                        Vec3::ONE,
                    ),
                );
            }
        }
        // A shape flower for shapes: a gem of a bud, all faces and corners.
        Strand::Shapes => {
            stem(&mut m, 0.36);
            let gem = c(0.3, 0.85, 0.8);
            m.extend(&cone(0.07, 0.09, 6, gem), &at(0.0, 0.4, 0.0));
            m.extend(
                &cone(0.07, 0.06, 6, dadtainment_sdk::mix(gem, Color::WHITE, 0.3)),
                &tf(
                    Vec3::new(0.0, 0.4, 0.0),
                    Quat::from_rotation_x(PI),
                    Vec3::ONE,
                ),
            );
        }
    }
    (m, glow)
}

/// A seedling: where they're learning now.
pub fn sprout() -> Mesh3 {
    let mut m = Mesh3::new();
    m.extend(
        &small_ball(0.07, c(0.36, 0.24, 0.14)),
        &tf(Vec3::ZERO, Quat::IDENTITY, Vec3::new(1.0, 0.35, 1.0)),
    );
    m.extend(&cyl(0.01, 0.1, c(0.35, 0.68, 0.25)), &Tf3::IDENTITY);
    for a in [0.3f32, PI + 0.3] {
        m.extend(
            &petal(0.07, 0.06, c(0.42, 0.78, 0.3)),
            &tf(
                Vec3::new(0.0, 0.1, 0.0),
                Quat::from_rotation_y(a) * Quat::from_rotation_z(0.45),
                Vec3::ONE,
            ),
        );
    }
    m
}

/// A garden bed: dark soil inside a low wooden rim.
pub fn bed(w: f32, d: f32) -> Mesh3 {
    let mut m = Mesh3::new();
    let wood = c(0.55, 0.37, 0.22);
    let wood2 = c(0.48, 0.31, 0.18);
    m.extend(
        &Mesh3::cuboid(Vec3::new(w, 0.1, d)).colored(c(0.3, 0.2, 0.13)),
        &at(0.0, 0.05, 0.0),
    );
    let t = 0.08;
    for (x, z, sx, sz, col) in [
        (0.0, d * 0.5, w + t, t, wood),
        (0.0, -d * 0.5, w + t, t, wood2),
        (w * 0.5, 0.0, t, d, wood),
        (-w * 0.5, 0.0, t, d, wood2),
    ] {
        m.extend(
            &Mesh3::cuboid(Vec3::new(sx, 0.16, sz)).colored(col),
            &at(x, 0.08, z),
        );
    }
    m
}

// ---- the buddy ---------------------------------------------------------

/// The buddy's body in its colour: a round, soft little creature with a
/// paler belly, eyes, rosy cheeks, feet and a sprout on its head. Its
/// origin is between its feet; it's 0.5 m tall at scale 1.
pub fn buddy(col: Color) -> Mesh3 {
    let mut m = Mesh3::new();
    let pale = dadtainment_sdk::mix(col, Color::WHITE, 0.55);
    m.extend(
        &Mesh3::sphere(0.22, 28, 18).colored(col),
        &tf(
            Vec3::new(0.0, 0.25, 0.0),
            Quat::IDENTITY,
            Vec3::new(1.0, 0.95, 0.92),
        ),
    );
    m.extend(
        &Mesh3::sphere(0.15, 20, 12).colored(pale),
        &tf(
            Vec3::new(0.0, 0.19, 0.09),
            Quat::IDENTITY,
            Vec3::new(1.0, 0.95, 0.7),
        ),
    );
    for x in [-0.08f32, 0.08] {
        // Feet.
        m.extend(
            &small_ball(0.06, dadtainment_sdk::mix(col, Color::BLACK, 0.15)),
            &tf(
                Vec3::new(x * 1.1, 0.035, 0.05),
                Quat::IDENTITY,
                Vec3::new(1.0, 0.55, 1.3),
            ),
        );
        // Little arms, up and out (always pleased to see you).
        let s = x.signum();
        m.extend(
            &Mesh3::sphere(0.05, 12, 8).colored(col),
            &tf(
                Vec3::new(s * 0.23, 0.31, 0.02),
                Quat::from_rotation_z(s * 0.9),
                Vec3::new(0.62, 1.5, 0.62),
            ),
        );
    }
    // The face: big sparkly eyes, the wide U smile, rosy cheeks (it reads
    // as a smile from the low, close camera too: never a frown).
    crate::props::face(&mut m, 0.3, 0.2, 0.072, 0.95, 1.0);
    // The sprout on its head.
    m.extend(&cyl(0.009, 0.09, c(0.3, 0.6, 0.22)), &at(0.0, 0.45, 0.0));
    for a in [0.2f32, PI + 0.2] {
        m.extend(
            &petal(0.1, 0.07, c(0.4, 0.78, 0.3)),
            &tf(
                Vec3::new(0.0, 0.53, 0.0),
                Quat::from_rotation_y(a) * Quat::from_rotation_z(0.45),
                Vec3::ONE,
            ),
        );
    }
    m
}

/// The family pet at its stage (pet.rs), in its colour, with its ears
/// (0 leaf, 1 round, 2 floppy). The same origin and size as `buddy` (its
/// accessories fit), growing extras as it grows: a bud, then a flower on
/// its head, a leaf tail, a petal collar, and at the last a leafy mane with
/// glowing tips.
pub fn pet(stage: u8, col: Color, ears: usize) -> Mesh3 {
    let mut m = Mesh3::new();
    let leaf = c(0.4, 0.78, 0.3);
    if stage == 0 {
        // A seedling: a round seed with a face and a sprout, no arms yet.
        let pale = dadtainment_sdk::mix(col, Color::WHITE, 0.5);
        m.extend(
            &Mesh3::sphere(0.2, 24, 16).colored(col),
            &tf(
                Vec3::new(0.0, 0.22, 0.0),
                Quat::IDENTITY,
                Vec3::new(0.95, 1.1, 0.9),
            ),
        );
        m.extend(
            &Mesh3::sphere(0.12, 16, 10).colored(pale),
            &tf(
                Vec3::new(0.0, 0.17, 0.1),
                Quat::IDENTITY,
                Vec3::new(1.0, 1.0, 0.6),
            ),
        );
        crate::props::face(&mut m, 0.28, 0.185, 0.065, 0.85, 1.0);
        m.extend(&cyl(0.008, 0.1, c(0.3, 0.6, 0.22)), &at(0.0, 0.43, 0.0));
        m.extend(
            &petal(0.07, 0.05, leaf),
            &tf(
                Vec3::new(0.0, 0.52, 0.0),
                Quat::from_rotation_z(0.6),
                Vec3::ONE,
            ),
        );
        return m;
    }
    m.extend(&buddy(col), &Tf3::IDENTITY);
    // Ears.
    let ear_col = dadtainment_sdk::mix(col, Color::WHITE, 0.15);
    for s in [-1.0f32, 1.0] {
        match ears % 3 {
            0 => m.extend(
                &petal(0.13, 0.08, dadtainment_sdk::mix(col, leaf, 0.5)),
                &tf(
                    Vec3::new(s * 0.13, 0.4, 0.0),
                    Quat::from_rotation_z(if s > 0.0 { 0.9 } else { PI - 0.9 }),
                    Vec3::ONE,
                ),
            ),
            1 => {
                m.extend(
                    &small_ball(0.06, ear_col),
                    &tf(
                        Vec3::new(s * 0.15, 0.42, 0.0),
                        Quat::IDENTITY,
                        Vec3::new(1.0, 1.0, 0.6),
                    ),
                );
                m.extend(
                    &small_ball(0.035, c(1.0, 0.7, 0.75)),
                    &tf(
                        Vec3::new(s * 0.15, 0.42, 0.03),
                        Quat::IDENTITY,
                        Vec3::new(1.0, 1.0, 0.4),
                    ),
                );
            }
            _ => m.extend(
                &petal(0.16, 0.09, ear_col),
                &tf(
                    Vec3::new(s * 0.18, 0.4, 0.0),
                    Quat::from_rotation_z(if s > 0.0 { -1.2 } else { PI + 1.2 }),
                    Vec3::ONE,
                ),
            ),
        }
    }
    // A bud (stage 2), then a flower (3+), on its head.
    if stage == 2 {
        m.extend(
            &ball(0.05, c(1.0, 0.55, 0.7)),
            &tf(
                Vec3::new(0.0, 0.58, 0.0),
                Quat::IDENTITY,
                Vec3::new(0.8, 1.3, 0.8),
            ),
        );
    } else if stage >= 3 {
        let mut head = Mesh3::new();
        petals(&mut head, 7, 0.0, 0.07, 0.06, 0.5, |k| {
            if k % 2 == 0 {
                c(1.0, 0.55, 0.72)
            } else {
                c(1.0, 0.7, 0.82)
            }
        });
        head.extend(&small_ball(0.03, c(1.0, 0.85, 0.3)), &at(0.0, 0.01, 0.0));
        m.extend(&head, &at(0.0, 0.57, 0.0));
    }
    // A leaf tail and a petal collar (4+).
    if stage >= 4 {
        for (k, a) in [-0.5f32, 0.0, 0.5].into_iter().enumerate() {
            m.extend(
                &petal(0.12 + k as f32 * 0.02, 0.07, leaf),
                &tf(
                    Vec3::new(0.0, 0.14, -0.18),
                    Quat::from_rotation_y(PI * 0.5 + a) * Quat::from_rotation_z(0.6),
                    Vec3::ONE,
                ),
            );
        }
        let mut collar = Mesh3::new();
        petals(&mut collar, 10, 0.0, 0.06, 0.05, -0.3, |k| {
            if k % 2 == 0 {
                c(1.0, 0.95, 0.6)
            } else {
                c(1.0, 0.85, 0.45)
            }
        });
        m.extend(
            &collar,
            &tf(
                Vec3::new(0.0, 0.1, 0.0),
                Quat::IDENTITY,
                Vec3::new(2.4, 1.0, 2.2),
            ),
        );
    }
    // A leafy mane and little branch horns with glowing tips (5).
    if stage >= 5 {
        for k in 0..9 {
            let a = PI * (0.1 + 0.8 * k as f32 / 8.0);
            m.extend(
                &petal(0.1, 0.06, c(0.3, 0.7, 0.3)),
                &tf(
                    Vec3::new(a.cos() * 0.2, 0.25 + a.sin() * 0.2, -0.05),
                    Quat::from_rotation_z(a),
                    Vec3::ONE,
                ),
            );
        }
        for s in [-1.0f32, 1.0] {
            m.extend(
                &cyl(0.012, 0.12, c(0.5, 0.35, 0.2)),
                &tf(
                    Vec3::new(s * 0.07, 0.44, 0.0),
                    Quat::from_rotation_z(-s * 0.4),
                    Vec3::ONE,
                ),
            );
            m.extend(
                &small_ball(0.022, c(1.0, 0.95, 0.6)),
                &at(s * 0.12, 0.56, 0.0),
            );
        }
    }
    m
}

/// A creature on the trail (adventure.rs), as cheered up as `cheer`
/// (0 shy: paler; 1 bright and rosy; always smiling). Origin
/// between its feet, about half a metre tall.
pub fn creature(look: crate::adventure::Look, body: Color, accent: Color, cheer: f32) -> Mesh3 {
    use crate::adventure::Look::*;
    // Shy is paler (a soft pastel of its colours), never grey or sad.
    let pale = c(0.97, 0.96, 0.95);
    let k = 0.78 + 0.22 * cheer.clamp(0.0, 1.0);
    let b = dadtainment_sdk::mix(pale, body, k);
    let a = dadtainment_sdk::mix(pale, accent, k);
    let mut m = Mesh3::new();
    // The body, and where its face goes (eye height, front).
    let (eye_y, front, eye_x) = match look {
        Cloud => {
            for (x, y, r) in [
                (0.0f32, 0.28f32, 0.2f32),
                (-0.17, 0.22, 0.14),
                (0.17, 0.22, 0.14),
                (-0.08, 0.38, 0.12),
                (0.1, 0.37, 0.13),
            ] {
                m.extend(&ball(r, b), &at(x, y, 0.0));
            }
            m.extend(
                &ball(0.08, a),
                &tf(
                    Vec3::new(0.0, 0.08, 0.0),
                    Quat::IDENTITY,
                    Vec3::new(2.4, 0.5, 1.4),
                ),
            );
            (0.3, 0.19, 0.07)
        }
        Bean => {
            m.extend(
                &ball(0.2, b),
                &tf(
                    Vec3::new(0.0, 0.24, 0.0),
                    Quat::IDENTITY,
                    Vec3::new(1.0, 1.15, 0.9),
                ),
            );
            // (Its bee stripes, dark at any cheer: it always reads as a bee.)
            for y in [0.15f32, 0.25] {
                m.extend(
                    &torus(0.198, 0.026, 20, accent),
                    &tf(
                        Vec3::new(0.0, y, 0.0),
                        Quat::IDENTITY,
                        Vec3::new(1.0, 1.0, 0.92),
                    ),
                );
            }
            for s in [-1.0f32, 1.0] {
                m.extend(
                    &petal(0.14, 0.12, c(0.92, 0.96, 1.0)),
                    &tf(
                        Vec3::new(s * 0.08, 0.38, -0.1),
                        Quat::from_rotation_z(if s > 0.0 { 0.7 } else { PI - 0.7 }),
                        Vec3::ONE,
                    ),
                );
            }
            (0.32, 0.17, 0.07)
        }
        Snail => {
            // (Its head in the middle, facing us; the shell behind it.)
            m.extend(
                &ball(0.12, b),
                &tf(
                    Vec3::new(0.0, 0.08, 0.06),
                    Quat::IDENTITY,
                    Vec3::new(1.8, 0.6, 1.0),
                ),
            );
            m.extend(&ball(0.1, b), &at(0.0, 0.25, 0.09));
            m.extend(
                &torus(0.11, 0.06, 18, a),
                &tf(
                    Vec3::new(-0.04, 0.26, -0.1),
                    Quat::from_rotation_x(PI * 0.5),
                    Vec3::ONE,
                ),
            );
            m.extend(&ball(0.06, a), &at(-0.04, 0.26, -0.1));
            for s in [-0.045f32, 0.045] {
                m.extend(
                    &cyl(0.008, 0.1, b),
                    &tf(
                        Vec3::new(s, 0.33, 0.09),
                        Quat::from_rotation_z(-s * 4.0),
                        Vec3::ONE,
                    ),
                );
                m.extend(&small_ball(0.016, b), &at(s * 1.9, 0.43, 0.09));
            }
            (0.27, 0.185, 0.045)
        }
        Hopper => {
            m.extend(
                &ball(0.2, b),
                &tf(
                    Vec3::new(0.0, 0.18, 0.0),
                    Quat::IDENTITY,
                    Vec3::new(1.2, 0.85, 1.0),
                ),
            );
            m.extend(
                &ball(0.12, a),
                &tf(
                    Vec3::new(0.0, 0.13, 0.08),
                    Quat::IDENTITY,
                    Vec3::new(1.4, 0.8, 0.8),
                ),
            );
            for s in [-1.0f32, 1.0] {
                m.extend(&ball(0.065, b), &at(s * 0.1, 0.33, 0.04));
                m.extend(
                    &ball(0.07, b),
                    &tf(
                        Vec3::new(s * 0.2, 0.04, 0.05),
                        Quat::IDENTITY,
                        Vec3::new(1.2, 0.5, 1.4),
                    ),
                );
            }
            // (Its wide smile on the front of its body, under the eyes.)
            m.extend(
                &crate::props::smile(
                    Vec3::new(0.0, 0.245, 0.196),
                    0.16,
                    0.04,
                    0.008,
                    c(0.45, 0.12, 0.2),
                ),
                &Tf3::IDENTITY,
            );
            (0.34, 0.1, 0.1)
        }
        Duck => {
            m.extend(
                &ball(0.18, b),
                &tf(
                    Vec3::new(0.0, 0.18, 0.0),
                    Quat::IDENTITY,
                    Vec3::new(1.1, 1.0, 1.2),
                ),
            );
            m.extend(&ball(0.12, b), &at(0.0, 0.38, 0.04));
            // (A little beak, and the smile below it: a duckling smiles too.)
            m.extend(
                &cone(0.035, 0.07, 8, a),
                &tf(
                    Vec3::new(0.0, 0.37, 0.145),
                    Quat::from_rotation_x(PI * 0.5 - 0.15),
                    Vec3::new(1.4, 1.0, 0.55),
                ),
            );
            m.extend(
                &crate::props::smile(
                    Vec3::new(0.0, 0.335, 0.157),
                    0.075,
                    0.022,
                    0.006,
                    c(0.45, 0.12, 0.2),
                ),
                &Tf3::IDENTITY,
            );
            for s in [-1.0f32, 1.0] {
                m.extend(
                    &petal(0.12, 0.1, dadtainment_sdk::mix(b, Color::WHITE, 0.2)),
                    &tf(
                        Vec3::new(s * 0.16, 0.2, 0.0),
                        Quat::from_rotation_z(if s > 0.0 { -0.4 } else { PI + 0.4 }),
                        Vec3::ONE,
                    ),
                );
            }
            (0.43, 0.152, 0.052)
        }
        Pebble => {
            m.extend(
                &ball(0.21, b),
                &tf(
                    Vec3::new(0.0, 0.17, 0.0),
                    Quat::IDENTITY,
                    Vec3::new(1.15, 0.8, 1.0),
                ),
            );
            for x in [-0.05f32, 0.0, 0.05] {
                m.extend(
                    &petal(0.07, 0.05, a),
                    &tf(
                        Vec3::new(x, 0.33, 0.0),
                        Quat::from_rotation_z(PI * 0.5 + x * 6.0),
                        Vec3::ONE,
                    ),
                );
            }
            (0.22, 0.2, 0.08)
        }
        Mushroom => {
            m.extend(
                &ball(0.13, b),
                &tf(
                    Vec3::new(0.0, 0.16, 0.0),
                    Quat::IDENTITY,
                    Vec3::new(1.0, 1.2, 1.0),
                ),
            );
            let mut cap = Mesh3::sphere(1.0, 16, 10).colored(a);
            cap.idx = cap
                .idx
                .chunks_exact(3)
                .filter(|t| t.iter().all(|&i| cap.pos[i as usize][1] >= -0.05))
                .flatten()
                .copied()
                .collect();
            m.extend(
                &cap,
                &tf(
                    Vec3::new(0.0, 0.3, 0.0),
                    Quat::IDENTITY,
                    Vec3::new(0.26, 0.17, 0.26),
                ),
            );
            for (x, z) in [(0.1f32, 0.15f32), (-0.12, 0.1), (0.0, -0.15), (0.16, -0.05)] {
                m.extend(&small_ball(0.03, Color::WHITE), &at(x, 0.42, z));
            }
            (0.22, 0.12, 0.05)
        }
        Moth => {
            m.extend(
                &ball(0.14, b),
                &tf(
                    Vec3::new(0.0, 0.26, 0.0),
                    Quat::IDENTITY,
                    Vec3::new(1.0, 1.3, 0.9),
                ),
            );
            for s in [-1.0f32, 1.0] {
                m.extend(
                    &petal(0.24, 0.22, a),
                    &tf(
                        Vec3::new(s * 0.05, 0.3, -0.06),
                        Quat::from_rotation_z(if s > 0.0 { 0.35 } else { PI - 0.35 }),
                        Vec3::ONE,
                    ),
                );
                m.extend(
                    &cyl(0.006, 0.12, b),
                    &tf(
                        Vec3::new(s * 0.04, 0.42, 0.04),
                        Quat::from_rotation_z(-s * 0.4),
                        Vec3::ONE,
                    ),
                );
                m.extend(&small_ball(0.02, a), &at(s * 0.09, 0.53, 0.04));
            }
            (0.32, 0.12, 0.05)
        }
        Hedgehog => {
            m.extend(
                &ball(0.19, b),
                &tf(
                    Vec3::new(0.0, 0.18, 0.0),
                    Quat::IDENTITY,
                    Vec3::new(1.1, 0.9, 1.0),
                ),
            );
            for i in 0..14 {
                let t = i as f32 / 14.0 * PI;
                m.extend(
                    &cone(0.035, 0.1, 6, dadtainment_sdk::mix(b, Color::BLACK, 0.15)),
                    &tf(
                        Vec3::new(t.cos() * 0.17, 0.2 + t.sin() * 0.14, -0.06),
                        Quat::from_rotation_z(t - PI * 0.5) * Quat::from_rotation_x(-0.4),
                        Vec3::ONE,
                    ),
                );
            }
            // (Its pale tummy low, so the smile above it shows.)
            m.extend(
                &ball(0.09, a),
                &tf(
                    Vec3::new(0.0, 0.09, 0.12),
                    Quat::IDENTITY,
                    Vec3::new(1.2, 0.8, 0.6),
                ),
            );
            (0.23, 0.175, 0.06)
        }
        Gem => {
            m.extend(
                &ball(0.17, b),
                &tf(
                    Vec3::new(0.0, 0.2, 0.0),
                    Quat::IDENTITY,
                    Vec3::new(1.0, 1.05, 0.95),
                ),
            );
            for s in [-1.0f32, 1.0] {
                m.extend(
                    &cone(0.06, 0.16, 5, a),
                    &tf(
                        Vec3::new(s * 0.1, 0.33, 0.0),
                        Quat::from_rotation_z(-s * 0.35),
                        Vec3::ONE,
                    ),
                );
            }
            m.extend(
                &cone(0.05, 0.1, 6, a),
                &tf(
                    Vec3::new(0.0, 0.13, -0.16),
                    Quat::from_rotation_x(-1.2),
                    Vec3::ONE,
                ),
            );
            (0.24, 0.15, 0.065)
        }
        Comet => {
            m.extend(
                &ball(0.17, b),
                &tf(
                    Vec3::new(0.0, 0.2, 0.0),
                    Quat::IDENTITY,
                    Vec3::new(1.05, 1.0, 1.0),
                ),
            );
            for s in [-1.0f32, 1.0] {
                m.extend(
                    &small_ball(0.055, b),
                    &tf(
                        Vec3::new(s * 0.12, 0.34, 0.0),
                        Quat::IDENTITY,
                        Vec3::new(0.7, 1.4, 0.6),
                    ),
                );
            }
            for i in 0..5 {
                let r = 0.05 - i as f32 * 0.007;
                m.extend(
                    &small_ball(r, a),
                    &at(0.0, 0.14 + i as f32 * 0.04, -0.17 - i as f32 * 0.07),
                );
            }
            (0.24, 0.16, 0.065)
        }
        Blossom => {
            m.extend(
                &ball(0.15, b),
                &tf(
                    Vec3::new(0.0, 0.22, 0.0),
                    Quat::IDENTITY,
                    Vec3::new(1.0, 1.1, 0.95),
                ),
            );
            let mut ring = Mesh3::new();
            petals(&mut ring, 9, 0.0, 0.11, 0.08, 0.0, |k| {
                if k % 2 == 0 {
                    b
                } else {
                    dadtainment_sdk::mix(b, Color::WHITE, 0.3)
                }
            });
            m.extend(
                &ring,
                &tf(
                    Vec3::new(0.0, 0.26, -0.04),
                    Quat::from_rotation_x(PI * 0.5),
                    Vec3::ONE,
                ),
            );
            m.extend(&cyl(0.01, 0.16, a), &at(0.0, 0.0, 0.0));
            (0.27, 0.14, 0.055)
        }
    };
    // Little feet and stubby arms (out and a little up: pleased to see
    // you) for the round-bodied ones.
    if matches!(
        look,
        Bean | Pebble | Mushroom | Hedgehog | Gem | Comet | Blossom
    ) {
        let foot = dadtainment_sdk::mix(b, Color::BLACK, 0.12);
        for s in [-1.0f32, 1.0] {
            m.extend(
                &Mesh3::sphere(0.05, 14, 8).colored(foot),
                &tf(
                    Vec3::new(s * 0.08, 0.025, 0.08),
                    Quat::IDENTITY,
                    Vec3::new(1.0, 0.5, 1.35),
                ),
            );
            m.extend(
                &Mesh3::sphere(0.045, 14, 8).colored(b),
                &tf(
                    Vec3::new(s * 0.2, 0.2, 0.03),
                    Quat::from_rotation_z(s * 0.8),
                    Vec3::new(0.6, 1.4, 0.6),
                ),
            );
        }
    }
    // The face: always the friendly one (big eyes, the U smile); the
    // cheeks get rosier as it cheers up.
    crate::props::face(
        &mut m,
        eye_y,
        front + 0.004,
        eye_x * 1.15,
        0.72,
        0.3 + 0.7 * cheer.clamp(0.0, 1.0),
    );
    m
}

/// The pet's move flying to the creature: a soft glowing ball of light.
pub fn spark() -> Mesh3 {
    let mut m = Mesh3::new();
    m.extend(&ball(1.0, Color::WHITE), &Tf3::IDENTITY);
    m
}

/// An accessory for the buddy (same origin and scale as `buddy`).
pub fn accessory(a: crate::learner::Accessory) -> Mesh3 {
    use crate::learner::Accessory::*;
    use crate::props::{lathe, tube};
    let mut m = Mesh3::new();
    match a {
        // A satin bow on one side of its head: two rounded loops, tails, a knot.
        Bow => {
            let pink = c(1.0, 0.42, 0.62);
            let deep = c(0.9, 0.3, 0.5);
            let at_ = Vec3::new(0.12, 0.44, 0.06);
            for s in [-1.0f32, 1.0] {
                m.extend(
                    &Mesh3::sphere(0.05, 16, 10).colored(pink),
                    &tf(
                        at_ + Vec3::new(s * 0.05, 0.01, 0.0),
                        Quat::from_rotation_z(s * 0.35),
                        Vec3::new(1.2, 0.75, 0.45),
                    ),
                );
                let tail = [
                    at_ + Vec3::new(s * 0.01, -0.01, 0.0),
                    at_ + Vec3::new(s * 0.03, -0.06, 0.01),
                    at_ + Vec3::new(s * 0.035, -0.09, 0.0),
                ];
                m.extend(&tube(&tail, 0.01, 5, deep), &Tf3::IDENTITY);
            }
            m.extend(
                &Mesh3::sphere(0.022, 10, 8).colored(deep),
                &tf(at_, Quat::IDENTITY, Vec3::new(1.0, 1.0, 0.8)),
            );
        }
        // A knitted scarf: a soft roll round its neck, a knot, two tails.
        Scarf => {
            let orange = c(0.98, 0.5, 0.18);
            let stripe = c(1.0, 0.85, 0.4);
            let ring: Vec<Vec3> = (0..=24)
                .map(|i| {
                    let a = i as f32 / 24.0 * TAU;
                    Vec3::new(
                        a.cos() * 0.19,
                        0.14 + 0.01 * (a * 3.0).sin(),
                        a.sin() * 0.18,
                    )
                })
                .collect();
            m.extend(&tube(&ring, 0.035, 8, orange), &Tf3::IDENTITY);
            m.extend(
                &Mesh3::sphere(0.04, 12, 8).colored(orange),
                &at(0.06, 0.13, 0.17),
            );
            for (k, dx) in [0.0f32, 0.05].into_iter().enumerate() {
                let tail = [
                    Vec3::new(0.06 + dx * 0.5, 0.12, 0.19),
                    Vec3::new(0.08 + dx, 0.05, 0.2),
                    Vec3::new(0.09 + dx, -0.01, 0.18),
                ];
                m.extend(
                    &tube(&tail, 0.022, 6, if k == 0 { orange } else { stripe }),
                    &Tf3::IDENTITY,
                );
            }
        }
        // Round glasses over its eyes (they fit the big eyes), a bridge, arms.
        Glasses => {
            let frame = c(0.2, 0.16, 0.26);
            for x in [-0.072f32, 0.072] {
                let rim: Vec<Vec3> = (0..=20)
                    .map(|i| {
                        let a = i as f32 / 20.0 * TAU;
                        Vec3::new(x + a.cos() * 0.055, 0.3 + a.sin() * 0.055, 0.215)
                    })
                    .collect();
                m.extend(&tube(&rim, 0.007, 5, frame), &Tf3::IDENTITY);
                let arm = [
                    Vec3::new(x.signum() * 0.127, 0.3, 0.21),
                    Vec3::new(x.signum() * 0.19, 0.31, 0.12),
                    Vec3::new(x.signum() * 0.2, 0.3, 0.02),
                ];
                m.extend(&tube(&arm, 0.006, 4, frame), &Tf3::IDENTITY);
            }
            #[allow(clippy::approx_constant)] // 0.318 is a height, not 1/pi
            let bridge = [
                Vec3::new(-0.018, 0.31, 0.222),
                Vec3::new(0.0, 0.318, 0.226),
                Vec3::new(0.018, 0.31, 0.222),
            ];
            m.extend(&tube(&bridge, 0.006, 4, frame), &Tf3::IDENTITY);
        }
        // A daisy chain: a green vine round its head with little flowers.
        FlowerCrown => {
            let ring: Vec<Vec3> = (0..=28)
                .map(|i| {
                    let a = i as f32 / 28.0 * TAU;
                    Vec3::new(
                        a.cos() * 0.15,
                        0.43 + 0.008 * (a * 5.0).sin(),
                        a.sin() * 0.14,
                    )
                })
                .collect();
            m.extend(&tube(&ring, 0.009, 5, c(0.3, 0.6, 0.25)), &Tf3::IDENTITY);
            for k in 0..7 {
                let a = k as f32 / 7.0 * TAU + 0.2;
                let col = [c(1.0, 0.6, 0.75), c(1.0, 0.96, 0.9), c(0.75, 0.8, 1.0)][k % 3];
                let p = Vec3::new(a.cos() * 0.15, 0.445, a.sin() * 0.14);
                for j in 0..5 {
                    let b = j as f32 / 5.0 * TAU;
                    m.extend(
                        &Mesh3::sphere(0.018, 8, 5).colored(col),
                        &tf(
                            p + Vec3::new(b.cos() * 0.02, 0.0, b.sin() * 0.02),
                            Quat::IDENTITY,
                            Vec3::new(1.0, 0.45, 1.0),
                        ),
                    );
                }
                m.extend(
                    &Mesh3::sphere(0.012, 6, 4).colored(c(1.0, 0.85, 0.3)),
                    &at(p.x, p.y + 0.006, p.z),
                );
            }
        }
        // A little hero's cape: a curved cloth from the shoulders, a gold clasp.
        Cape => {
            let red = c(0.85, 0.25, 0.35);
            let mut cape = Mesh3::new();
            let (nu, nv) = (12u32, 6u32);
            for j in 0..=nv {
                for i in 0..=nu {
                    let u = i as f32 / nu as f32;
                    let v = j as f32 / nv as f32;
                    let a = std::f32::consts::PI * (0.15 + 0.7 * u);
                    let r = 0.2 + 0.07 * v;
                    let p = Vec3::new(-a.cos() * r, 0.36 - v * 0.33, -a.sin() * r - 0.02);
                    let n = Vec3::new(-a.cos(), 0.0, -a.sin());
                    cape.vertex(p, n, Some(dadtainment_sdk::Vec2::new(u, v)), Some(red));
                }
            }
            let w = nu + 1;
            for j in 0..nv {
                for i in 0..nu {
                    let (a0, b0) = (j * w + i, (j + 1) * w + i);
                    cape.idx.extend([a0, a0 + 1, b0, a0 + 1, b0 + 1, b0]);
                }
            }
            crate::props::orient(&mut cape);
            m.extend(&cape, &Tf3::IDENTITY);
            m.extend(
                &Mesh3::sphere(0.025, 10, 8).colored(c(1.0, 0.8, 0.2)),
                &at(0.0, 0.32, 0.2),
            );
        }
        // A little golden crown: a band flaring to five points, with gems.
        Crown => {
            let gold = c(1.0, 0.8, 0.2);
            m.extend(
                &lathe(
                    &[(0.088, 0.5), (0.1, 0.47), (0.095, 0.44), (0.085, 0.43)],
                    20,
                    |_| gold,
                ),
                &Tf3::IDENTITY,
            );
            for k in 0..5 {
                let a = k as f32 / 5.0 * TAU;
                m.extend(
                    &cone(0.026, 0.06, 8, gold),
                    &at(a.cos() * 0.09, 0.495, a.sin() * 0.09),
                );
                m.extend(
                    &Mesh3::sphere(0.012, 8, 6).colored(c(1.0, 0.95, 0.7)),
                    &at(a.cos() * 0.09, 0.56, a.sin() * 0.09),
                );
                m.extend(
                    &Mesh3::sphere(0.014, 8, 6)
                        .colored([c(0.9, 0.2, 0.4), c(0.3, 0.6, 1.0)][k % 2]),
                    &at(a.cos() * 0.1, 0.465, a.sin() * 0.1),
                );
            }
        }
    }
    m
}

/// A celebration petal (a small flat oval).
pub fn burst_petal() -> Mesh3 {
    let mut m = Mesh3::new();
    m.extend(
        &small_ball(1.0, Color::WHITE),
        &tf(Vec3::ZERO, Quat::IDENTITY, Vec3::new(0.05, 0.012, 0.035)),
    );
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::learner::Accessory;

    fn sane(m: &Mesh3) {
        assert!(!m.pos.is_empty());
        assert_eq!(m.nrm.len(), m.pos.len());
        assert_eq!(m.col.len(), m.pos.len(), "colours for every vertex");
        assert_eq!(m.uv.len(), m.pos.len(), "uvs for every vertex");
        assert_eq!(m.idx.len() % 3, 0);
        assert!(m.idx.iter().all(|&i| (i as usize) < m.pos.len()));
    }

    #[test]
    fn every_piece_builds_whole() {
        for s in Strand::ALL {
            let (m, g) = plant(s);
            sane(&m);
            if let Some(g) = g {
                sane(&g);
            }
            // Plants stand on the ground and stay under a metre.
            let top = m.pos.iter().map(|p| p[1]).fold(0.0, f32::max);
            assert!(top < 1.0 && top > 0.2, "{s:?} {top}");
        }
        for a in Accessory::ALL {
            sane(&accessory(a));
        }
        sane(&buddy(Color::WHITE));
        for stage in 0..6 {
            for ears in 0..3 {
                sane(&pet(stage, Color::WHITE, ears));
            }
        }
        for c in &crate::adventure::CREATURES {
            for cheer in [0.0, 0.6, 1.0] {
                let m = creature(c.look, c.body(), c.accent(), cheer);
                sane(&m);
                let top = m.pos.iter().map(|p| p[1]).fold(0.0, f32::max);
                assert!(top < 0.75 && top > 0.25, "{} {top}", c.name);
            }
        }
        sane(&spark());
        sane(&sprout());
        sane(&bed(4.0, 1.5));
        sane(&burst_petal());
        sane(&torus(1.0, 0.1, 8, Color::WHITE));
    }
}
