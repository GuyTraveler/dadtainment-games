//! The question board over each player: the pages of the open storybook
//! standing behind them (world.rs draws the book in 3D, lined up with this
//! board), with the big question in ink and its picture (dots, ten-frames, a number line, base-ten
//! blocks, an array, shares, fraction bars, a tenths strip), and the hint
//! that counts along with them. (The answers' numbers, dots or shapes sit
//! over the 3D pads round the player: lib.rs `place_labels`.)
//!
//! The pictures are laid out by [`sketch`] (plain data, tested) as marks
//! from a small kit of meshes uploaded once, so a new question spawns a
//! few dozen nodes and uploads nothing.

use dadtainment_sdk::ui::z;
use dadtainment_sdk::{Color, Ctx, MeshId, Node, Shape, Tf, Vec2, mix};

use crate::skills::{Question, Support};

/// The kit's pieces.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Piece {
    /// A counter in one of three colours.
    Dot(u8),
    /// A counter taken away (pale, dashed).
    Gone,
    /// A ten-frame's empty cell.
    Cell,
    /// Base ten: a hundred flat, a ten rod, a one.
    Flat,
    Rod,
    Unit,
    /// A bar's part, filled (in one of two colours) or empty; scaled to
    /// its size.
    Fill(u8),
    Empty,
    /// A line (scaled): the number line, dividers.
    Line,
    /// A hop over the number line (a dot of the arc).
    Hop,
    /// A share's circle.
    Ring,
}

/// One mark of a picture: a piece, where (panel units), how big.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub piece: Piece,
    pub pos: Vec2,
    pub size: Vec2,
    /// Counted along by the hint in this order (None: not counted).
    pub count: Option<u32>,
}

/// A label on a picture (number line numbers).
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub text: String,
    pub pos: Vec2,
    pub size: f32,
}

/// The storybook's ink: a warm dark brown.
pub fn ink() -> Color {
    Color::srgb(0.33, 0.2, 0.14)
}

fn mark(piece: Piece, pos: Vec2, size: f32) -> Mark {
    Mark {
        piece,
        pos,
        size: Vec2::splat(size),
        count: None,
    }
}

/// Dots in a friendly pattern: dice faces up to 6, then rows of 5.
fn dot_pattern(n: u32, centre: Vec2, step: f32) -> Vec<Vec2> {
    let dice: &[(f32, f32)] = match n {
        1 => &[(0.0, 0.0)],
        2 => &[(-0.5, 0.0), (0.5, 0.0)],
        3 => &[(-1.0, -0.5), (0.0, 0.0), (1.0, 0.5)],
        4 => &[(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)],
        5 => &[
            (-1.0, 0.5),
            (1.0, 0.5),
            (0.0, 0.0),
            (-1.0, -0.5),
            (1.0, -0.5),
        ],
        6 => &[
            (-1.0, 0.5),
            (0.0, 0.5),
            (1.0, 0.5),
            (-1.0, -0.5),
            (0.0, -0.5),
            (1.0, -0.5),
        ],
        _ => &[],
    };
    if !dice.is_empty() {
        return dice
            .iter()
            .map(|&(x, y)| centre + Vec2::new(x, y) * step)
            .collect();
    }
    let rows = n.div_ceil(5);
    (0..n)
        .map(|i| {
            centre
                + Vec2::new(
                    (i % 5) as f32 - 2.0,
                    (rows - 1) as f32 * 0.5 - (i / 5) as f32,
                ) * step
        })
        .collect()
}

/// Lays out a picture inside a box of `area` (centred on the origin).
pub fn sketch(s: &Support, area: Vec2) -> (Vec<Mark>, Vec<Label>) {
    let mut marks = Vec::new();
    let mut labels = Vec::new();
    let half = area * 0.5;
    match *s {
        Support::None => {}
        Support::Dots { n } => {
            // (Few counters are drawn bigger: one or two fill the page.)
            let step = (area.y / 2.3).min(100.0)
                * if n <= 2 {
                    1.45
                } else if n <= 4 {
                    1.15
                } else {
                    1.0
                };
            for (k, p) in dot_pattern(n, Vec2::ZERO, step).into_iter().enumerate() {
                marks.push(Mark {
                    count: Some(k as u32),
                    ..mark(Piece::Dot(0), p, step * 0.8)
                });
            }
        }
        Support::Groups { n } => {
            // Four groups in a row, in the answers' order (alternating
            // colours), each in a quarter of the width.
            let cell = area.x / 4.0;
            let step = (area.y / 2.6).min(cell / 5.4).min(48.0);
            for (g, &k) in n.iter().enumerate() {
                let x = -half.x + cell * (g as f32 + 0.5);
                for (j, p) in dot_pattern(k, Vec2::new(x, 0.0), step)
                    .into_iter()
                    .enumerate()
                {
                    marks.push(Mark {
                        count: Some(g as u32 * 100 + j as u32),
                        ..mark(Piece::Dot((g % 2) as u8), p, step * 0.78)
                    });
                }
            }
        }
        Support::TenFrame { a, b } => {
            // One frame (or two side by side for over 10).
            let frames = if a + b > 10 { 2 } else { 1 };
            let cell = (area.x / (frames as f32 * 5.6)).min(area.y / 2.3).min(76.0);
            let mut k = 0u32;
            for f in 0..frames {
                let x0 = if frames == 1 {
                    0.0
                } else {
                    (f as f32 - 0.5) * cell * 5.6
                };
                for i in 0..10 {
                    let p = Vec2::new(
                        x0 + (i % 5) as f32 * cell - 2.0 * cell,
                        if i < 5 { cell * 0.5 } else { -cell * 0.5 },
                    );
                    marks.push(mark(Piece::Cell, p, cell));
                    let n = f * 10 + i;
                    if n < a + b {
                        let col = if n < a { 0 } else { 1 };
                        marks.push(Mark {
                            count: Some(k),
                            ..mark(Piece::Dot(col), p, cell * 0.72)
                        });
                        k += 1;
                    }
                }
            }
        }
        Support::TakeAway { total, gone } => {
            let step = (area.x / 6.0).min(area.y / 2.4).min(76.0);
            let left = total - gone;
            for (k, p) in dot_pattern(total, Vec2::ZERO, step).into_iter().enumerate() {
                let k = k as u32;
                if k < left {
                    marks.push(Mark {
                        count: Some(k),
                        ..mark(Piece::Dot(0), p, step * 0.78)
                    });
                } else {
                    marks.push(mark(Piece::Gone, p, step * 0.78));
                }
            }
        }
        Support::NumberLine { lo, hi, from, by } => {
            let span = (hi - lo).max(1) as f32;
            let w = area.x * 0.92;
            let x = |v: i64| -w * 0.5 + (v - lo) as f32 / span * w;
            let y = -area.y * 0.2;
            marks.push(Mark {
                piece: Piece::Line,
                pos: Vec2::new(0.0, y),
                size: Vec2::new(w, 6.0),
                count: None,
            });
            let every = if span <= 20.0 {
                1
            } else if span <= 50.0 {
                5
            } else {
                10
            };
            let mut v = lo;
            while v <= hi {
                let big = v % (every * 2).max(2) == 0 || span <= 10.0 || v == lo || v == hi;
                marks.push(Mark {
                    piece: Piece::Line,
                    pos: Vec2::new(x(v), y),
                    size: Vec2::new(4.0, if big { 28.0 } else { 16.0 }),
                    count: None,
                });
                if big || every > 1 {
                    labels.push(Label {
                        text: v.to_string(),
                        pos: Vec2::new(x(v), y - 36.0),
                        size: if span > 20.0 { 26.0 } else { 30.0 },
                    });
                }
                v += every;
            }
            // The hops: one per step (in ones up to 10 steps, else in tens
            // then ones), as arcs of little dots.
            let steps: Vec<i64> = if by.abs() <= 10 {
                vec![by.signum(); by.unsigned_abs() as usize]
            } else {
                let tens = by / 10;
                let ones = by % 10;
                let mut v = vec![10 * by.signum(); tens.unsigned_abs() as usize];
                v.extend(std::iter::repeat_n(
                    by.signum(),
                    ones.unsigned_abs() as usize,
                ));
                v
            };
            let mut at = from;
            for (k, st) in steps.iter().enumerate() {
                let (a, b) = (x(at), x(at + st));
                let h = (b - a).abs().clamp(24.0, 90.0) * 0.6;
                for j in 1..6 {
                    let u = j as f32 / 6.0;
                    let p = Vec2::new(a + (b - a) * u, y + 10.0 + h * 4.0 * u * (1.0 - u));
                    marks.push(Mark {
                        count: (j == 5).then_some(k as u32),
                        ..mark(Piece::Hop, p, 9.0)
                    });
                }
                at += st;
            }
            marks.push(mark(Piece::Dot(2), Vec2::new(x(from), y), 22.0));
        }
        Support::Blocks {
            hundreds,
            tens,
            ones,
        } => {
            let s = (area.y / 6.0).min(28.0);
            let mut x = -half.x + s;
            let mut k = 0;
            for _ in 0..hundreds {
                marks.push(Mark {
                    count: Some(k),
                    ..mark(Piece::Flat, Vec2::new(x + s * 2.5, 0.0), s * 5.0)
                });
                x += s * 5.6;
                k += 1;
            }
            for _ in 0..tens {
                marks.push(Mark {
                    piece: Piece::Rod,
                    pos: Vec2::new(x + s * 0.5, 0.0),
                    size: Vec2::new(s, s * 5.0),
                    count: Some(k),
                });
                x += s * 1.35;
                k += 1;
            }
            x += s * 0.6;
            for i in 0..ones {
                marks.push(Mark {
                    count: Some(k),
                    ..mark(
                        Piece::Unit,
                        Vec2::new(
                            x + (i % 2) as f32 * s * 1.2,
                            s * 2.0 - (i / 2) as f32 * s * 1.2,
                        ),
                        s,
                    )
                });
                k += 1;
            }
            // Centre the whole row.
            let (lo, hi) = marks.iter().fold((f32::MAX, f32::MIN), |(lo, hi), m| {
                (
                    lo.min(m.pos.x - m.size.x * 0.5),
                    hi.max(m.pos.x + m.size.x * 0.5),
                )
            });
            let shift = -(lo + hi) * 0.5;
            let squeeze = if hi - lo > area.x {
                area.x / (hi - lo)
            } else {
                1.0
            };
            for m in &mut marks {
                m.pos.x = (m.pos.x + shift) * squeeze;
                m.size *= squeeze;
            }
        }
        Support::Array { rows, cols } => {
            let step = (area.x / (cols as f32 + 0.5))
                .min(area.y / (rows as f32 + 0.5))
                .min(52.0);
            for r in 0..rows {
                for cc in 0..cols {
                    let p = Vec2::new(
                        (cc as f32 - (cols as f32 - 1.0) * 0.5) * step,
                        ((rows as f32 - 1.0) * 0.5 - r as f32) * step,
                    );
                    marks.push(Mark {
                        count: Some(r * cols + cc),
                        ..mark(Piece::Dot((r % 2) as u8), p, step * 0.74)
                    });
                }
            }
        }
        Support::Share { total, groups } => {
            let each = total / groups.max(1);
            let ring = (area.x / (groups as f32 + 0.3))
                .min(area.y * 0.95)
                .min(170.0);
            let per_row = (each as f32).sqrt().ceil().max(1.0) as u32;
            let step = ring * 0.7 / per_row as f32;
            for g in 0..groups {
                let c = Vec2::new((g as f32 - (groups as f32 - 1.0) * 0.5) * ring * 1.05, 0.0);
                marks.push(mark(Piece::Ring, c, ring * 0.95));
                for i in 0..each {
                    let p = c + Vec2::new(
                        (i % per_row) as f32 - (per_row as f32 - 1.0) * 0.5,
                        ((each - 1) / per_row) as f32 * 0.5 - (i / per_row) as f32,
                    ) * step;
                    // Counted round the groups, one each (sharing out).
                    marks.push(Mark {
                        count: Some(i * groups + g),
                        ..mark(Piece::Dot((g % 3) as u8), p, step * 0.8)
                    });
                }
            }
        }
        Support::Bar { num, den } => bar(
            &mut marks,
            num,
            den,
            Vec2::ZERO,
            Vec2::new(area.x * 0.86, area.y * 0.5),
            0,
        ),
        Support::Bars { a, b } => {
            let size = Vec2::new(area.x * 0.86, area.y * 0.34);
            bar(&mut marks, a.0, a.1, Vec2::new(0.0, area.y * 0.22), size, 0);
            bar(
                &mut marks,
                b.0,
                b.1,
                Vec2::new(0.0, -area.y * 0.22),
                size,
                1,
            );
        }
        Support::FourBars { bars } => {
            // In the answers' order, top to bottom, the same length: the
            // biggest reaches furthest.
            let size = Vec2::new(area.x * 0.86, area.y * 0.19);
            for (k, b) in bars.iter().enumerate() {
                bar(
                    &mut marks,
                    b.0,
                    b.1,
                    Vec2::new(0.0, area.y * (0.36 - 0.24 * k as f32)),
                    size,
                    (k % 2) as u8,
                );
            }
        }
        Support::Tenths { parts, of } => {
            if of <= 10 {
                bar(
                    &mut marks,
                    parts.min(10),
                    10,
                    Vec2::ZERO,
                    Vec2::new(area.x * 0.86, area.y * 0.45),
                    0,
                );
            } else {
                // A hundred grid: whole columns of ten, then single cells.
                let cell = (area.y * 0.9 / 10.0).min(area.x * 0.9 / 10.0);
                let origin = Vec2::new(-cell * 4.5, cell * 4.5);
                for k in 0..100u32 {
                    let p = origin + Vec2::new((k / 10) as f32 * cell, -((k % 10) as f32) * cell);
                    let piece = if k < parts {
                        Piece::Fill(0)
                    } else {
                        Piece::Empty
                    };
                    marks.push(Mark {
                        piece,
                        pos: p,
                        size: Vec2::splat(cell * 0.92),
                        count: None,
                    });
                }
            }
        }
    }
    (marks, labels)
}

/// A bar of `den` parts, `num` filled.
fn bar(marks: &mut Vec<Mark>, num: u32, den: u32, centre: Vec2, size: Vec2, colour: u8) {
    let den = den.max(1);
    let w = size.x / den as f32;
    for k in 0..den {
        let p = centre + Vec2::new(-size.x * 0.5 + (k as f32 + 0.5) * w, 0.0);
        let piece = if k < num {
            Piece::Fill(colour)
        } else {
            Piece::Empty
        };
        marks.push(Mark {
            piece,
            pos: p,
            size: Vec2::new(w - 4.0, size.y),
            count: (k < num).then_some(k),
        });
    }
}

// ---- the kit and the board's nodes ----------------------------------------

/// The pieces' meshes, uploaded once.
pub struct Kit {
    meshes: Vec<(Piece, MeshId)>,
    pub panel: MeshId,
    pub seed: MeshId,
    /// A child's sprout growing through a round (two players' corners, no
    /// numbers): seed, sprout, bud, flower.
    pub growth: [MeshId; 4],
    /// The shapes to choose (skills::SHAPES), unit size.
    pub shapes: Vec<MeshId>,
}

/// The corner sprout at a stage (0 seed .. 3 flower), in a unit box.
pub fn growth_shape(stage: usize) -> Shape {
    let mut s = Shape::new();
    let brown = Color::srgb(0.75, 0.5, 0.25);
    let green = Color::srgb(0.4, 0.78, 0.3);
    let dark = Color::srgb(0.25, 0.6, 0.22);
    if stage == 0 {
        s.ellipse(Vec2::ZERO, Vec2::new(0.32, 0.46), brown);
        s.ellipse(
            Vec2::new(-0.08, 0.12),
            Vec2::new(0.1, 0.16),
            Color::srgba(1.0, 0.9, 0.7, 0.6),
        );
        s.ellipse(Vec2::new(0.0, 0.5), Vec2::new(0.2, 0.08), green);
        return s;
    }
    // A mound of earth, a stem and two leaves.
    s.ellipse(Vec2::new(0.0, -0.42), Vec2::new(0.42, 0.14), brown);
    let top = if stage == 1 { 0.05 } else { 0.32 };
    s.quad(
        [
            Vec2::new(-0.035, -0.4),
            Vec2::new(0.035, -0.4),
            Vec2::new(0.035, top),
            Vec2::new(-0.035, top),
        ],
        [dark; 4],
    );
    s.ellipse(Vec2::new(-0.17, -0.12), Vec2::new(0.16, 0.07), green);
    s.ellipse(Vec2::new(0.17, -0.02), Vec2::new(0.16, 0.07), green);
    match stage {
        1 => {}
        2 => s.ellipse(
            Vec2::new(0.0, 0.4),
            Vec2::new(0.1, 0.15),
            Color::srgb(1.0, 0.55, 0.72),
        ),
        _ => {
            for k in 0..5 {
                let a = k as f32 / 5.0 * std::f32::consts::TAU + 0.3;
                s.circle(
                    Vec2::new(a.cos(), a.sin()) * 0.15 + Vec2::new(0.0, 0.38),
                    0.12,
                    Color::srgb(1.0, 0.6, 0.76),
                );
            }
            s.circle(Vec2::new(0.0, 0.38), 0.08, Color::srgb(1.0, 0.85, 0.3));
        }
    }
    s
}

/// A shape's outline (skills::SHAPES order), within a unit box.
pub fn shape_points(kind: usize) -> Vec<Vec2> {
    let ring = |n: usize, r: Vec2, turn: f32| -> Vec<Vec2> {
        (0..n)
            .map(|k| {
                let a = turn + k as f32 / n as f32 * std::f32::consts::TAU;
                Vec2::new(a.cos() * r.x, a.sin() * r.y)
            })
            .collect()
    };
    match kind {
        0 => ring(40, Vec2::splat(0.5), 0.0),
        1 => vec![
            Vec2::new(-0.42, -0.42),
            Vec2::new(0.42, -0.42),
            Vec2::new(0.42, 0.42),
            Vec2::new(-0.42, 0.42),
        ],
        2 => ring(3, Vec2::splat(0.52), std::f32::consts::FRAC_PI_2)
            .into_iter()
            .map(|p| p - Vec2::new(0.0, 0.1))
            .collect(),
        3 => (0..10)
            .map(|k| {
                let a = std::f32::consts::FRAC_PI_2 + k as f32 / 10.0 * std::f32::consts::TAU;
                let r = if k % 2 == 0 { 0.52 } else { 0.22 };
                Vec2::new(a.cos() * r, a.sin() * r)
            })
            .collect(),
        4 => vec![
            Vec2::new(-0.5, -0.27),
            Vec2::new(0.5, -0.27),
            Vec2::new(0.5, 0.27),
            Vec2::new(-0.5, 0.27),
        ],
        5 => ring(40, Vec2::new(0.5, 0.32), 0.0),
        6 => ring(4, Vec2::new(0.4, 0.52), 0.0),
        _ => ring(6, Vec2::splat(0.5), 0.0),
    }
}

pub const DOT_COLOURS: [(f32, f32, f32); 3] =
    [(1.0, 0.72, 0.18), (0.35, 0.68, 1.0), (1.0, 0.45, 0.6)];

fn dot_shape(col: Color) -> Shape {
    let mut s = Shape::new();
    s.glow(
        Vec2::new(0.0, -0.08),
        Vec2::splat(0.62),
        Color::srgba(0.0, 0.0, 0.0, 0.25),
        Color::srgba(0.0, 0.0, 0.0, 0.0),
    );
    s.circle(Vec2::ZERO, 0.5, mix(col, Color::BLACK, 0.35));
    s.ellipse_with(Vec2::ZERO, Vec2::splat(0.44), |q| {
        mix(
            mix(col, Color::WHITE, 0.35),
            col,
            ((q - Vec2::new(-0.15, 0.15)).length() / 0.5).min(1.0),
        )
    });
    s.ellipse(
        Vec2::new(-0.14, 0.16),
        Vec2::new(0.13, 0.09),
        Color::srgba(1.0, 1.0, 1.0, 0.6),
    );
    s
}

fn rect(s: &mut Shape, size: Vec2, top: Color, bottom: Color) {
    s.rounded_rect(Vec2::ZERO, size, size.x.min(size.y) * 0.18, top, bottom);
}

impl Kit {
    pub fn new(ctx: &mut Ctx) -> Kit {
        let mut meshes = Vec::new();
        for (i, &(r, g, b)) in DOT_COLOURS.iter().enumerate() {
            let m = ctx.mesh(&dot_shape(Color::srgb(r, g, b)), false);
            meshes.push((Piece::Dot(i as u8), m));
        }
        let mut gone = Shape::new();
        for k in 0..12 {
            let a0 = k as f32 / 12.0 * std::f32::consts::TAU;
            let a1 = a0 + std::f32::consts::TAU / 24.0;
            let (p, q) = (Vec2::from_angle(a0), Vec2::from_angle(a1));
            gone.quad(
                [p * 0.36, p * 0.46, q * 0.46, q * 0.36],
                [Color::srgba(0.33, 0.2, 0.14, 0.45); 4],
            );
        }
        meshes.push((Piece::Gone, ctx.mesh(&gone, false)));
        let mut cell = Shape::new();
        cell.rounded_rect(
            Vec2::ZERO,
            Vec2::splat(1.0),
            0.12,
            Color::srgba(0.45, 0.3, 0.2, 0.9),
            Color::srgba(0.4, 0.26, 0.18, 0.9),
        );
        cell.rounded_rect(
            Vec2::ZERO,
            Vec2::splat(0.88),
            0.1,
            Color::srgba(1.0, 0.96, 0.86, 1.0),
            Color::srgba(0.97, 0.92, 0.8, 1.0),
        );
        meshes.push((Piece::Cell, ctx.mesh(&cell, false)));
        let green = (Color::srgb(0.55, 0.9, 0.45), Color::srgb(0.3, 0.7, 0.3));
        let mut flat = Shape::new();
        rect(&mut flat, Vec2::splat(1.0), green.0, green.1);
        for k in 1..10 {
            let v = -0.5 + k as f32 * 0.1;
            flat.quad(
                [
                    Vec2::new(v - 0.006, -0.5),
                    Vec2::new(v + 0.006, -0.5),
                    Vec2::new(v + 0.006, 0.5),
                    Vec2::new(v - 0.006, 0.5),
                ],
                [Color::srgba(0.1, 0.35, 0.1, 0.6); 4],
            );
            flat.quad(
                [
                    Vec2::new(-0.5, v - 0.006),
                    Vec2::new(0.5, v - 0.006),
                    Vec2::new(0.5, v + 0.006),
                    Vec2::new(-0.5, v + 0.006),
                ],
                [Color::srgba(0.1, 0.35, 0.1, 0.6); 4],
            );
        }
        meshes.push((Piece::Flat, ctx.mesh(&flat, false)));
        let mut rod = Shape::new();
        rect(
            &mut rod,
            Vec2::new(1.0, 1.0),
            Color::srgb(0.45, 0.75, 1.0),
            Color::srgb(0.25, 0.5, 0.9),
        );
        for k in 1..10 {
            let v = -0.5 + k as f32 * 0.1;
            rod.quad(
                [
                    Vec2::new(-0.5, v - 0.008),
                    Vec2::new(0.5, v - 0.008),
                    Vec2::new(0.5, v + 0.008),
                    Vec2::new(-0.5, v + 0.008),
                ],
                [Color::srgba(0.05, 0.2, 0.45, 0.6); 4],
            );
        }
        meshes.push((Piece::Rod, ctx.mesh(&rod, false)));
        let mut unit = Shape::new();
        rect(
            &mut unit,
            Vec2::splat(1.0),
            Color::srgb(1.0, 0.8, 0.35),
            Color::srgb(0.95, 0.6, 0.15),
        );
        meshes.push((Piece::Unit, ctx.mesh(&unit, false)));
        for (i, (top, bottom)) in [
            (Color::srgb(1.0, 0.72, 0.3), Color::srgb(1.0, 0.55, 0.15)),
            (Color::srgb(0.55, 0.78, 1.0), Color::srgb(0.32, 0.55, 0.95)),
        ]
        .into_iter()
        .enumerate()
        {
            let mut f = Shape::new();
            rect(&mut f, Vec2::splat(1.0), top, bottom);
            meshes.push((Piece::Fill(i as u8), ctx.mesh(&f, false)));
        }
        let mut empty = Shape::new();
        rect(
            &mut empty,
            Vec2::splat(1.0),
            Color::srgba(0.45, 0.3, 0.2, 0.9),
            Color::srgba(0.4, 0.26, 0.18, 0.9),
        );
        rect(
            &mut empty,
            Vec2::splat(0.9),
            Color::srgba(1.0, 0.96, 0.86, 1.0),
            Color::srgba(0.97, 0.92, 0.8, 1.0),
        );
        meshes.push((Piece::Empty, ctx.mesh(&empty, false)));
        let mut line = Shape::new();
        line.quad(
            [
                Vec2::new(-0.5, -0.5),
                Vec2::new(0.5, -0.5),
                Vec2::new(0.5, 0.5),
                Vec2::new(-0.5, 0.5),
            ],
            [ink(); 4],
        );
        meshes.push((Piece::Line, ctx.mesh(&line, false)));
        let mut hop = Shape::new();
        hop.circle(Vec2::ZERO, 0.5, Color::srgb(1.0, 0.85, 0.35));
        meshes.push((Piece::Hop, ctx.mesh(&hop, false)));
        let mut ring = Shape::new();
        for k in 0..40 {
            let a0 = k as f32 / 40.0 * std::f32::consts::TAU;
            let a1 = (k + 1) as f32 / 40.0 * std::f32::consts::TAU;
            let (p, q) = (Vec2::from_angle(a0), Vec2::from_angle(a1));
            ring.quad(
                [p * 0.47, p * 0.5, q * 0.5, q * 0.47],
                [Color::srgba(0.33, 0.2, 0.14, 0.8); 4],
            );
        }
        ring.circle(Vec2::ZERO, 0.47, Color::srgba(0.33, 0.2, 0.14, 0.06));
        meshes.push((Piece::Ring, ctx.mesh(&ring, false)));
        // The board's panel: the storybook's pages are in 3D now (world.rs),
        // so only a whisper of paper shade where the picture sits.
        let mut panel = Shape::new();
        panel.rounded_rect(
            Vec2::ZERO,
            Vec2::new(1.0, 1.0),
            0.08,
            Color::srgba(1.0, 0.97, 0.9, 0.0),
            Color::srgba(1.0, 0.97, 0.9, 0.0),
        );
        let panel = ctx.mesh(&panel, false);
        let mut seed = Shape::new();
        seed.ellipse(
            Vec2::ZERO,
            Vec2::new(0.32, 0.46),
            Color::srgb(0.75, 0.5, 0.25),
        );
        seed.ellipse(
            Vec2::new(-0.08, 0.12),
            Vec2::new(0.1, 0.16),
            Color::srgba(1.0, 0.9, 0.7, 0.6),
        );
        seed.ellipse(
            Vec2::new(0.0, 0.5),
            Vec2::new(0.2, 0.08),
            Color::srgb(0.4, 0.75, 0.3),
        );
        let seed = ctx.mesh(&seed, false);
        // The shapes: bright, with a soft dark rim so they read on any bubble.
        let colours = [
            (1.0, 0.45, 0.45),
            (0.35, 0.65, 1.0),
            (1.0, 0.8, 0.2),
            (1.0, 0.9, 0.3),
            (0.5, 0.85, 0.4),
            (0.85, 0.5, 1.0),
            (0.3, 0.85, 0.8),
            (1.0, 0.6, 0.3),
        ];
        let shapes = (0..crate::skills::SHAPES.len())
            .map(|k| {
                let (r, g, b) = colours[k];
                let col = Color::srgb(r, g, b);
                let pts = shape_points(k);
                let mut s = Shape::new();
                s.poly(
                    &pts.iter().map(|p| *p * 1.12).collect::<Vec<_>>(),
                    mix(col, Color::BLACK, 0.5),
                );
                s.poly_vgrad(&pts, mix(col, Color::WHITE, 0.3), col);
                ctx.mesh(&s, false)
            })
            .collect();
        let growth = std::array::from_fn(|stage| ctx.mesh(&growth_shape(stage), false));
        Kit {
            meshes,
            panel,
            seed,
            shapes,
            growth,
        }
    }

    pub fn mesh(&self, p: Piece) -> MeshId {
        self.meshes
            .iter()
            .find(|m| m.0 == p)
            .map_or(self.meshes[0].1, |m| m.1)
    }
}

/// The count-along's beat for `n` things: quicker when there are many.
fn count_step(n: usize) -> f32 {
    if n > 20 {
        0.12
    } else if n > 10 {
        0.22
    } else {
        0.42
    }
}

/// The board's height with only the question on it.
const COMPACT: f32 = 160.0;

/// A question on the board: its nodes and the hint's count-along.
pub struct Board {
    pub root: Node,
    /// Where it sits (play-field units): its storybook follows.
    pub centre: Vec2,
    panel: Node,
    /// The panel at its full height (a picture shows).
    tall: bool,
    prompt: Node,
    hint: Node,
    picture: Option<Node>,
    marks: Vec<(Node, Mark)>,
    pub size: Vec2,
    counting: Option<(f32, Vec<usize>)>,
    count_text: Node,
}

impl Board {
    pub fn spawn(ctx: &mut Ctx, kit: &Kit, centre: Vec2, size: Vec2) -> Board {
        let root = ctx.spawn_empty(None, Tf::at_v(centre, z::HUD - 2.0));
        let panel = ctx.spawn_mesh(kit.panel, Some(root), Tf::at(0.0, 0.0, 0.0).scaled_xy(size));
        let prompt = ctx.spawn_text(
            "",
            92.0,
            ink(),
            0.0,
            Some(root),
            Tf::at(0.0, size.y * 0.5 - 70.0, 0.5),
        );
        let hint = ctx.spawn_text(
            "",
            40.0,
            Color::srgb(1.0, 0.9, 0.55),
            5.0,
            Some(root),
            Tf::at(0.0, -size.y * 0.5 - 40.0, 0.5),
        );
        let count_text = ctx.spawn_text(
            "",
            64.0,
            Color::srgb(1.0, 0.85, 0.35),
            6.0,
            Some(root),
            Tf::at(size.x * 0.5 - 70.0, -size.y * 0.5 + 60.0, 0.6),
        );
        Board {
            root,
            centre,
            panel,
            prompt,
            hint,
            picture: None,
            marks: Vec::new(),
            size,
            counting: None,
            count_text,
            tall: true,
        }
    }

    /// The panel's height: all of it with a picture, just the question's
    /// line without (older children, before a hint).
    fn fit(&mut self, ctx: &mut Ctx, tall: bool) {
        if self.tall == tall {
            return;
        }
        self.tall = tall;
        let h = if tall { self.size.y } else { COMPACT };
        let y = self.size.y * 0.5 - h * 0.5;
        ctx.set_transform(
            self.panel,
            Tf::at(0.0, y, 0.0).scaled_xy(Vec2::new(self.size.x, h)),
        );
        ctx.set_transform(self.hint, Tf::at(0.0, y - h * 0.5 - 40.0, 0.5));
    }

    pub fn despawn(self, ctx: &mut Ctx) {
        ctx.despawn(self.root);
    }

    pub fn set_visible(&self, ctx: &mut Ctx, on: bool) {
        ctx.set_visible(self.root, on);
    }

    /// The area the picture gets.
    fn picture_area(&self) -> (Vec2, Vec2) {
        // (Most of the page: the counters big enough to count from the sofa.)
        (
            Vec2::new(0.0, -42.0),
            Vec2::new(self.size.x - 70.0, self.size.y - 135.0),
        )
    }

    /// Shows a new question (the picture now for the youngest, else later).
    pub fn ask(&mut self, ctx: &mut Ctx, kit: &Kit, q: &Question) {
        // A fresh text node with its words (a text set in the frame its
        // node is spawned doesn't take, and a new board asks at once).
        ctx.despawn(self.prompt);
        // The display face's spaces are narrow: a sum breathes with two.
        let words = if q.prompt.chars().any(|c| c.is_ascii_digit()) {
            q.prompt.replace(' ', "  ")
        } else {
            q.prompt.clone()
        };
        let len = words.chars().count() as f32;
        let size = (self.size.x - 60.0) / (0.52 * len.max(1.0));
        let tf = Tf::at(0.0, self.size.y * 0.5 - 70.0, 0.5).scaled((size / 92.0).min(1.15));
        self.prompt = ctx.spawn_text(&words, 92.0, ink(), 0.0, Some(self.root), tf);
        ctx.set_text(self.hint, "");
        ctx.set_text(self.count_text, "");
        self.counting = None;
        self.clear_picture(ctx);
        if q.support_first {
            self.show_picture(ctx, kit, &q.support);
        } else {
            self.fit(ctx, false);
        }
    }

    fn clear_picture(&mut self, ctx: &mut Ctx) {
        if let Some(p) = self.picture.take() {
            ctx.despawn(p);
        }
        self.marks.clear();
    }

    pub fn show_picture(&mut self, ctx: &mut Ctx, kit: &Kit, s: &Support) {
        self.clear_picture(ctx);
        self.fit(ctx, *s != Support::None);
        let (at, area) = self.picture_area();
        let pic = ctx.spawn_empty(Some(self.root), Tf::at_v(at, 0.3));
        let (marks, labels) = sketch(s, area);
        for m in marks {
            let n = ctx.spawn_mesh(
                kit.mesh(m.piece),
                Some(pic),
                Tf::at_v(m.pos, 0.1).scaled_xy(m.size),
            );
            self.marks.push((n, m));
        }
        for l in labels {
            ctx.spawn_text(&l.text, l.size, ink(), 0.0, Some(pic), Tf::at_v(l.pos, 0.2));
        }
        self.picture = Some(pic);
    }

    /// The gentle hint: its words, the picture, and the count-along (each
    /// counted mark in turn, from `t`).
    pub fn hint(&mut self, ctx: &mut Ctx, kit: &Kit, q: &Question, t: f32) {
        ctx.set_text(self.hint, &q.hint);
        if self.picture.is_none() || !q.support_first {
            self.show_picture(ctx, kit, &q.support);
        }
        let mut order: Vec<usize> = (0..self.marks.len())
            .filter(|&i| self.marks[i].1.count.is_some())
            .collect();
        order.sort_by_key(|&i| self.marks[i].1.count);
        self.counting = (!order.is_empty()).then_some((t, order));
    }

    /// The words under the board (a cheer, a nudge).
    /// The round is over for this child (the other is still finishing): a
    /// kind line on the page, nothing to answer.
    pub fn rest(&mut self, ctx: &mut Ctx, text: &str) {
        ctx.despawn(self.prompt);
        let len = text.chars().count() as f32;
        let size = (self.size.x - 60.0) / (0.52 * len.max(1.0));
        let tf = Tf::at(0.0, 20.0, 0.5).scaled((size / 92.0).min(0.8));
        self.prompt = ctx.spawn_text(text, 92.0, ink(), 0.0, Some(self.root), tf);
        self.clear_picture(ctx);
        self.counting = None;
        ctx.set_text(self.hint, "");
        ctx.set_text(self.count_text, "");
    }

    pub fn say(&self, ctx: &mut Ctx, text: &str) {
        ctx.set_text(self.hint, text);
    }

    /// How long the count-along takes (0: nothing to count).
    pub fn count_secs(&self) -> f32 {
        self.counting.as_ref().map_or(0.0, |(_, order)| {
            order.len() as f32 * count_step(order.len())
        })
    }

    /// Each frame: the count-along's pulse. Returns true on each new count
    /// (a soft tick).
    pub fn update(&mut self, ctx: &mut Ctx, t: f32) -> bool {
        let Some((t0, order)) = &self.counting else {
            return false;
        };
        let step = count_step(order.len());
        let k = ((t - t0) / step).floor() as i64;
        let prev = ((t - ctx.dt() - t0) / step).floor() as i64;
        if k < 0 {
            return false;
        }
        let k = k as usize;
        let mut ticked = false;
        if k != prev.max(-1) as usize || prev < 0 {
            ticked = k < order.len();
            for (j, &i) in order.iter().enumerate() {
                let (node, m) = &self.marks[i];
                let lit = j == k;
                ctx.set_transform(
                    *node,
                    Tf::at_v(m.pos, if lit { 0.15 } else { 0.1 })
                        .scaled_xy(m.size * if lit { 1.3 } else { 1.0 }),
                );
            }
            if k < order.len() {
                // (The count beside the counter being counted.)
                let (_, m) = &self.marks[order[k]];
                let (at, _) = self.picture_area();
                // (Just under the counter being counted: never in the
                // question's line, never on the next counter.)
                let mut by = at + m.pos + Vec2::new(0.0, -m.size.y * 0.5 - 30.0);
                // (Near the page's foot: beside it instead, clear of the hint
                // under the book.)
                if by.y < -self.size.y * 0.5 + 34.0 {
                    by = at + m.pos + Vec2::new(m.size.x * 0.5 + 30.0, 0.0);
                }
                ctx.set_transform(self.count_text, Tf::at_v(by, 0.6));
                ctx.set_text(self.count_text, &(k + 1).to_string());
            }
        }
        if k > order.len() + 3 {
            self.counting = None;
        }
        ticked
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skills::{LADDER, Rand, generate};

    #[test]
    fn every_picture_fits_its_box_and_counts_right() {
        let area = Vec2::new(760.0, 150.0);
        let mut rng = Rand::new(21);
        for i in 0..LADDER.len() {
            for _ in 0..60 {
                let q = generate(i, rng.unit(), &mut rng);
                let (marks, labels) = sketch(&q.support, area);
                for m in &marks {
                    assert!(
                        m.pos.x.abs() - m.size.x * 0.5 <= area.x * 0.5 + 2.0,
                        "{}: {:?} {:?}",
                        LADDER[i].key,
                        q.support,
                        m
                    );
                    assert!(
                        m.pos.y.abs() <= area.y * 0.5 + 60.0,
                        "{}: {:?} {:?}",
                        LADDER[i].key,
                        q.support,
                        m
                    );
                    assert!(m.size.x > 0.0 && m.size.y > 0.0);
                }
                for l in &labels {
                    assert!(l.pos.x.abs() <= area.x * 0.5 + 20.0);
                }
                let counted = marks.iter().filter(|m| m.count.is_some()).count() as u32;
                match q.support {
                    Support::Dots { n } => assert_eq!(counted, n),
                    Support::TenFrame { a, b } => assert_eq!(counted, a + b),
                    Support::TakeAway { total, gone } => assert_eq!(counted, total - gone),
                    Support::Array { rows, cols } => assert_eq!(counted, rows * cols),
                    Support::Share { total, groups } => {
                        assert_eq!(counted, total / groups * groups)
                    }
                    Support::Groups { n } => assert_eq!(counted, n.iter().sum::<u32>()),
                    Support::Blocks {
                        hundreds,
                        tens,
                        ones,
                    } => assert_eq!(counted, hundreds + tens + ones),
                    _ => {}
                }
                // No two counted marks share a place.
                let mut seen: Vec<(i32, i32)> = marks
                    .iter()
                    .filter(|m| m.count.is_some())
                    .map(|m| ((m.pos.x * 10.0) as i32, (m.pos.y * 10.0) as i32))
                    .collect();
                let n = seen.len();
                seen.sort_unstable();
                seen.dedup();
                assert_eq!(seen.len(), n, "{}: {:?}", LADDER[i].key, q.support);
            }
        }
    }

    #[test]
    fn every_shape_fits_its_box_and_has_its_corners() {
        let corners = [
            None,
            Some(4),
            Some(3),
            Some(10),
            Some(4),
            None,
            Some(4),
            Some(6),
        ];
        for (k, want) in corners.iter().enumerate() {
            let pts = shape_points(k);
            assert!(
                pts.iter().all(|p| p.x.abs() <= 0.55 && p.y.abs() <= 0.65),
                "{}",
                crate::skills::SHAPES[k]
            );
            if let Some(n) = want {
                assert_eq!(pts.len(), *n, "{}", crate::skills::SHAPES[k]);
            }
        }
        assert_eq!(corners.len(), crate::skills::SHAPES.len());
    }

    #[test]
    fn dice_patterns_up_to_six_then_rows() {
        assert_eq!(dot_pattern(5, Vec2::ZERO, 10.0).len(), 5);
        assert_eq!(dot_pattern(9, Vec2::ZERO, 10.0).len(), 9);
    }
}
