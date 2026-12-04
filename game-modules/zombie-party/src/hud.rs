//! The 2D overlay drawn at the TV's resolution over the 3D scene: each
//! asking zombie's thought bubble (a cloud with a picture of what it
//! wants, in its player's colour, and a few words under it), the dance
//! meter round a dance-off's bubble, the count chip and the route along
//! the night's stops.
//!
//! The pictures are drawn from shapes in code: open hands (fingers up for
//! a high five, palm up for a low five), a heart for a hug, a music note
//! and the move for a dance-off, a little line of heads and an arrow for
//! a conga, two hands and a star for the band leader.

use dadtainment_sdk::ui::{PLAYER_COLORS, player_light};
use dadtainment_sdk::{Color, Ctx, MeshId, Node, Shape, Tf, Vec2, mix};

use crate::gesture::{Move, Side};
use crate::party::Want;

/// The bubble's pictures, in order (`index_of`).
pub const KINDS: usize = 19;
/// The dance meter's beads round the bubble.
pub const BEADS: usize = 10;

pub fn index_of(w: Want) -> usize {
    match w {
        Want::High(Side::Left) => 0,
        Want::High(Side::Right) => 1,
        Want::Double => 2,
        Want::Low(Side::Left) => 3,
        Want::Low(Side::Right) => 4,
        Want::Hug => 5,
        Want::Dance(Move::Wiggle) => 6,
        Want::Dance(Move::Hips) => 7,
        Want::Dance(Move::Chicken) => 8,
        Want::Conga(Side::Left) => 9,
        Want::Conga(Side::Right) => 10,
        Want::Together => 11,
        Want::Stomp => 12,
        Want::Clap => 13,
        Want::Freeze => 14,
        Want::Twist => 15,
        Want::Pull => 16,
        Want::Wide => 17,
        Want::Catch => 18,
    }
}

fn ink() -> Color {
    Color::srgb(0.16, 0.1, 0.16)
}

/// An open hand: the palm, four fingers and the thumb (on `thumb` side),
/// turned by `angle` (0: fingers up).
pub fn hand(s: &mut Shape, c: Vec2, size: f32, angle: f32, thumb: f32, fill: Color) {
    let rot = Vec2::from_angle(angle);
    let at = |p: Vec2| c + rot.rotate(p * size);
    let outline = ink();
    let mut draw = |grow: f32, col: Color| {
        let palm: Vec<Vec2> =
            dadtainment_sdk::ellipse_points(Vec2::ZERO, Vec2::new(0.42 + grow, 0.4 + grow), 24)
                .iter()
                .map(|&p| at(p + Vec2::new(0.0, -0.1)))
                .collect();
        s.poly(&palm, col);
        for k in 0..4 {
            let x = (k as f32 - 1.5) * 0.21;
            let len = [0.42, 0.52, 0.5, 0.4][k];
            s.capsule(
                at(Vec2::new(x, 0.1)),
                at(Vec2::new(x * 1.12, 0.1 + len)),
                (0.19 + grow * 2.0) * size,
                col,
            );
        }
        s.capsule(
            at(Vec2::new(thumb * 0.3, -0.15)),
            at(Vec2::new(thumb * 0.62, 0.2)),
            (0.2 + grow * 2.0) * size,
            col,
        );
    };
    draw(0.07, outline);
    draw(0.0, fill);
    // A crease on the palm.
    s.capsule(
        at(Vec2::new(-0.18, -0.12)),
        at(Vec2::new(0.16, -0.02)),
        0.035 * size,
        mix(fill, ink(), 0.25),
    );
}

fn heart(s: &mut Shape, c: Vec2, r: f32, fill: Color) {
    for (grow, col) in [(0.12, ink()), (0.0, fill)] {
        let rr = r * (1.0 + grow);
        s.circle(c + Vec2::new(-0.5, 0.25) * r, rr * 0.55, col);
        s.circle(c + Vec2::new(0.5, 0.25) * r, rr * 0.55, col);
        s.poly(
            &[
                c + Vec2::new(-1.02, 0.12) * r * (1.0 + grow * 0.5),
                c + Vec2::new(1.02, 0.12) * r * (1.0 + grow * 0.5),
                c + Vec2::new(0.0, -1.05) * r * (1.0 + grow),
            ],
            col,
        );
    }
    s.circle(
        c + Vec2::new(-0.55, 0.38) * r,
        r * 0.16,
        Color::srgba(1.0, 1.0, 1.0, 0.7),
    );
}

fn note(s: &mut Shape, c: Vec2, r: f32, fill: Color) {
    s.ellipse(
        c + Vec2::new(-0.3, -0.55) * r,
        Vec2::new(0.36, 0.27) * r,
        fill,
    );
    s.ellipse(
        c + Vec2::new(0.55, -0.4) * r,
        Vec2::new(0.36, 0.27) * r,
        fill,
    );
    s.line(
        c + Vec2::new(0.02, -0.5) * r,
        c + Vec2::new(0.02, 0.6) * r,
        0.12 * r,
        fill,
    );
    s.line(
        c + Vec2::new(0.87, -0.35) * r,
        c + Vec2::new(0.87, 0.75) * r,
        0.12 * r,
        fill,
    );
    s.line(
        c + Vec2::new(0.0, 0.6) * r,
        c + Vec2::new(0.89, 0.75) * r,
        0.22 * r,
        fill,
    );
}

fn arrow(s: &mut Shape, from: Vec2, to: Vec2, w: f32, col: Color) {
    let d = (to - from).normalize_or_zero();
    let n = d.perp();
    s.line(from, to - d * w * 1.2, w, col);
    s.poly(
        &[
            to,
            to - d * w * 2.4 + n * w * 1.5,
            to - d * w * 2.4 - n * w * 1.5,
        ],
        col,
    );
}

fn head(s: &mut Shape, c: Vec2, r: f32, hat: Color) {
    let skin = Color::srgb(0.55, 0.72, 0.42);
    s.circle(c, r * 1.1, ink());
    s.circle(c, r, skin);
    s.poly(
        &[
            c + Vec2::new(-0.55, 0.75) * r,
            c + Vec2::new(0.55, 0.75) * r,
            c + Vec2::new(0.15, 1.9) * r,
        ],
        hat,
    );
    s.circle(c + Vec2::new(-0.35, 0.05) * r, r * 0.14, ink());
    s.circle(c + Vec2::new(0.35, 0.05) * r, r * 0.14, ink());
    s.ellipse(
        c + Vec2::new(0.0, -0.45) * r,
        Vec2::new(0.35, 0.16) * r,
        ink(),
    );
}

/// The thought bubble: a soft cloud, outlined in the player's colour, two
/// small puffs trailing down to the zombie's head, the picture in it.
pub fn bubble(kind: usize, slot: usize) -> Shape {
    let mut s = Shape::new();
    let rim = PLAYER_COLORS[slot % 4];
    let white = Color::srgb(0.99, 0.98, 0.95);
    let shade = Color::srgb(0.86, 0.86, 0.9);
    let puffs = [
        (0.0, 0.0, 92.0),
        (-78.0, -10.0, 62.0),
        (78.0, -10.0, 62.0),
        (-44.0, 40.0, 60.0),
        (44.0, 42.0, 62.0),
        (-40.0, -42.0, 56.0),
        (40.0, -42.0, 56.0),
    ];
    for (grow, col) in [(9.0, rim), (0.0, white)] {
        for &(x, y, r) in &puffs {
            if grow > 0.0 {
                s.circle(Vec2::new(x, y), r + grow, col);
            } else {
                s.ellipse_with(Vec2::new(x, y), Vec2::splat(r), |p| {
                    mix(white, shade, ((-p.y + 60.0) / 160.0).clamp(0.0, 1.0))
                });
            }
        }
        s.circle(Vec2::new(-30.0, -108.0), 16.0 + grow * 0.7, col);
        s.circle(Vec2::new(-46.0, -138.0), 9.0 + grow * 0.6, col);
    }
    let fill = player_light(slot);
    let c = Vec2::ZERO;
    match kind {
        0 | 1 => {
            // A hand up on that side, with slap lines.
            let side = if kind == 0 { -1.0 } else { 1.0 };
            hand(
                &mut s,
                c + Vec2::new(side * 22.0, -5.0),
                58.0,
                -side * 0.15,
                -side,
                fill,
            );
            for k in 0..3 {
                let a = (k as f32 - 1.0) * 0.45;
                let d = Vec2::new(side * a.cos(), a.sin());
                s.capsule(
                    c + Vec2::new(side * 22.0, 10.0) + d * 62.0,
                    c + Vec2::new(side * 22.0, 10.0) + d * 82.0,
                    7.0,
                    ink(),
                );
            }
        }
        2 => {
            hand(&mut s, c + Vec2::new(-36.0, -4.0), 48.0, 0.12, 1.0, fill);
            hand(&mut s, c + Vec2::new(36.0, -4.0), 48.0, -0.12, -1.0, fill);
        }
        3 | 4 => {
            // A hand palm up, low on that side, an arrow down to it.
            let side = if kind == 3 { -1.0 } else { 1.0 };
            hand(
                &mut s,
                c + Vec2::new(side * 18.0, -32.0),
                50.0,
                -side * 1.45,
                1.0,
                fill,
            );
            arrow(
                &mut s,
                c + Vec2::new(-side * 40.0, 48.0),
                c + Vec2::new(-side * 10.0, 8.0),
                9.0,
                ink(),
            );
        }
        5 => heart(&mut s, c + Vec2::new(0.0, 4.0), 62.0, fill),
        6..=8 => {
            note(&mut s, c + Vec2::new(-40.0, 10.0), 44.0, ink());
            match kind {
                6 => {
                    // Wiggly arms: zig-zags.
                    for k in 0..2 {
                        let y = 20.0 - k as f32 * 44.0;
                        let pts: Vec<Vec2> = (0..6)
                            .map(|i| {
                                c + Vec2::new(
                                    10.0 + i as f32 * 14.0,
                                    y + if i % 2 == 0 { 12.0 } else { -12.0 },
                                )
                            })
                            .collect();
                        for w in pts.windows(2) {
                            s.capsule(w[0], w[1], 9.0, fill);
                        }
                    }
                }
                7 => {
                    // Hips: a swaying arc with arrows each way.
                    arrow(
                        &mut s,
                        c + Vec2::new(40.0, -8.0),
                        c + Vec2::new(4.0, -8.0),
                        9.0,
                        fill,
                    );
                    arrow(
                        &mut s,
                        c + Vec2::new(46.0, 14.0),
                        c + Vec2::new(84.0, 14.0),
                        9.0,
                        fill,
                    );
                    s.ellipse(c + Vec2::new(44.0, -36.0), Vec2::new(30.0, 14.0), fill);
                }
                _ => {
                    // A wing: three feathers.
                    for k in 0..3 {
                        let a = 0.5 - k as f32 * 0.38;
                        let d = Vec2::from_angle(a);
                        s.ellipse_with(
                            c + Vec2::new(18.0, -10.0) + d * 36.0,
                            Vec2::new(30.0, 13.0),
                            |_| fill,
                        );
                    }
                    s.circle(c + Vec2::new(16.0, -10.0), 14.0, mix(fill, ink(), 0.2));
                }
            }
        }
        9 | 10 => {
            // A conga line coming from that side: three heads, an arrow.
            let side = if kind == 9 { -1.0 } else { 1.0 };
            for k in 0..3 {
                head(
                    &mut s,
                    c + Vec2::new(side * (20.0 + k as f32 * 30.0), -18.0 + k as f32 * 6.0),
                    18.0,
                    [
                        Color::srgb(1.0, 0.3, 0.35),
                        Color::srgb(1.0, 0.8, 0.2),
                        Color::srgb(0.3, 0.6, 1.0),
                    ][k],
                );
            }
            arrow(
                &mut s,
                c + Vec2::new(-side * 70.0, 30.0),
                c + Vec2::new(side * 10.0, 30.0),
                10.0,
                fill,
            );
        }
        12 => {
            // A boot coming down, with thump lines and a note.
            note(&mut s, c + Vec2::new(-48.0, 22.0), 40.0, ink());
            s.rounded_rect(
                c + Vec2::new(14.0, 8.0),
                Vec2::new(30.0, 56.0),
                8.0,
                fill,
                fill,
            );
            s.rounded_rect(
                c + Vec2::new(26.0, -26.0),
                Vec2::new(60.0, 22.0),
                10.0,
                fill,
                fill,
            );
            arrow(
                &mut s,
                c + Vec2::new(70.0, 46.0),
                c + Vec2::new(70.0, 4.0),
                8.0,
                ink(),
            );
            for k in 0..3 {
                let x = -4.0 + k as f32 * 30.0;
                s.capsule(
                    c + Vec2::new(x, -48.0),
                    c + Vec2::new(x + (k as f32 - 1.0) * 8.0, -62.0),
                    5.0,
                    ink(),
                );
            }
        }
        13 => {
            // Two hands meeting, a burst between them.
            hand(&mut s, c + Vec2::new(-30.0, -6.0), 46.0, 0.35, 1.0, fill);
            hand(&mut s, c + Vec2::new(30.0, -6.0), 46.0, -0.35, -1.0, fill);
            dadtainment_sdk::star(
                &mut s,
                c + Vec2::new(0.0, 46.0),
                22.0,
                Color::srgb(1.0, 0.82, 0.2),
            );
        }
        14 => {
            // Freeze: a figure standing still, a snowflake by it.
            figure(&mut s, c + Vec2::new(-18.0, -8.0), 1.0, false, fill);
            for k in 0..3 {
                let a = k as f32 * std::f32::consts::PI / 3.0;
                let d = Vec2::from_angle(a) * 22.0;
                s.capsule(
                    c + Vec2::new(48.0, 22.0) - d,
                    c + Vec2::new(48.0, 22.0) + d,
                    4.5,
                    Color::srgb(0.45, 0.75, 1.0),
                );
            }
        }
        15 => {
            // Twist: a figure with curved arrows round it each way.
            figure(&mut s, c, 0.9, false, fill);
            arrow(
                &mut s,
                c + Vec2::new(-58.0, 26.0),
                c + Vec2::new(-30.0, 46.0),
                8.0,
                ink(),
            );
            arrow(
                &mut s,
                c + Vec2::new(58.0, -20.0),
                c + Vec2::new(30.0, -40.0),
                8.0,
                ink(),
            );
        }
        16 => {
            // Pull: two hands holding a strip, pulling it down to you.
            s.rounded_rect(
                c + Vec2::new(0.0, 30.0),
                Vec2::new(26.0, 70.0),
                6.0,
                Color::srgb(0.93, 0.88, 0.74),
                Color::srgb(0.8, 0.74, 0.6),
            );
            hand(&mut s, c + Vec2::new(-24.0, 0.0), 40.0, 0.2, 1.0, fill);
            hand(&mut s, c + Vec2::new(24.0, 0.0), 40.0, -0.2, -1.0, fill);
            arrow(
                &mut s,
                c + Vec2::new(62.0, 30.0),
                c + Vec2::new(62.0, -30.0),
                9.0,
                ink(),
            );
        }
        17 => figure(&mut s, c + Vec2::new(0.0, -6.0), 1.0, true, fill),
        18 if crate::creature::Creature::now() == crate::creature::Creature::Skeletons => {
            // Catch: a bunch of marigolds tumbling into two cupped hands.
            s.poly(
                &[
                    c + Vec2::new(-10.0, 18.0),
                    c + Vec2::new(10.0, 18.0),
                    c + Vec2::new(26.0, 58.0),
                    c + Vec2::new(-26.0, 58.0),
                ],
                Color::srgb(0.85, 0.2, 0.55),
            );
            for (k, (x, y)) in [
                (-22.0f32, 66.0f32),
                (0.0, 74.0),
                (22.0, 66.0),
                (-11.0, 84.0),
                (11.0, 84.0),
            ]
            .into_iter()
            .enumerate()
            {
                s.circle(c + Vec2::new(x, y), 15.0, ink());
                s.circle(
                    c + Vec2::new(x, y),
                    13.0,
                    [Color::srgb(1.0, 0.55, 0.05), Color::srgb(1.0, 0.7, 0.1)][k % 2],
                );
            }
            hand(&mut s, c + Vec2::new(-24.0, -30.0), 42.0, 0.9, 1.0, fill);
            hand(&mut s, c + Vec2::new(24.0, -30.0), 42.0, -0.9, -1.0, fill);
            arrow(
                &mut s,
                c + Vec2::new(60.0, 50.0),
                c + Vec2::new(60.0, 6.0),
                8.0,
                ink(),
            );
        }
        18 => {
            // Catch: a party hat tumbling down into two cupped hands.
            let hat = [
                Vec2::new(-26.0, 22.0),
                Vec2::new(30.0, 30.0),
                Vec2::new(-4.0, 84.0),
            ];
            s.poly(&hat, Color::srgb(0.95, 0.3, 0.35));
            s.capsule(
                c + Vec2::new(-14.0, 40.0),
                c + Vec2::new(16.0, 44.0),
                6.0,
                Color::srgb(1.0, 0.85, 0.2),
            );
            s.circle(c + Vec2::new(-4.0, 88.0), 9.0, Color::srgb(1.0, 0.85, 0.2));
            hand(&mut s, c + Vec2::new(-24.0, -30.0), 42.0, 0.9, 1.0, fill);
            hand(&mut s, c + Vec2::new(24.0, -30.0), 42.0, -0.9, -1.0, fill);
            arrow(
                &mut s,
                c + Vec2::new(60.0, 50.0),
                c + Vec2::new(60.0, 6.0),
                8.0,
                ink(),
            );
        }
        _ => {
            hand(&mut s, c + Vec2::new(-36.0, -14.0), 44.0, 0.12, 1.0, fill);
            hand(&mut s, c + Vec2::new(36.0, -14.0), 44.0, -0.12, -1.0, fill);
            dadtainment_sdk::star(
                &mut s,
                c + Vec2::new(0.0, 52.0),
                26.0,
                Color::srgb(1.0, 0.82, 0.2),
            );
        }
    }
    s
}

/// A little figure: a head, a body, legs, and its arms down, or out wide
/// (a pose).
fn figure(s: &mut Shape, c: Vec2, k: f32, wide: bool, col: Color) {
    s.circle(c + Vec2::new(0.0, 46.0) * k, 15.0 * k, col);
    s.capsule(
        c + Vec2::new(0.0, 26.0) * k,
        c + Vec2::new(0.0, -14.0) * k,
        11.0 * k,
        col,
    );
    for sd in [-1.0f32, 1.0] {
        s.capsule(
            c + Vec2::new(0.0, -14.0) * k,
            c + Vec2::new(sd * 14.0, -50.0) * k,
            8.0 * k,
            col,
        );
        let hand = if wide {
            Vec2::new(sd * 50.0, 22.0)
        } else {
            Vec2::new(sd * 20.0, -12.0)
        };
        s.capsule(
            c + Vec2::new(sd * 6.0, 20.0) * k,
            c + hand * k,
            7.0 * k,
            col,
        );
    }
}

/// A dozing sleeper's chip (wake.rs): what it brings (a music note: it
/// plays in the band; a light bulb: the lights; a candle: the ofrenda)
/// and the move that wakes it (a hand, a boot, a flower to catch, a
/// heart), so turning the lantern to it is a real choice.
pub const CHIP_ROLES: usize = 4;
/// The round's surprise (wake.rs `Surprise`): a gold star.
pub const CHIP_STAR: usize = 3;
pub const CHIP_MOVES: usize = 8;

pub fn chip_index(role: usize, mv: usize) -> usize {
    role * CHIP_MOVES + mv
}

pub fn chip_role(r: crate::wake::Role) -> Option<usize> {
    match r {
        crate::wake::Role::Music(_) => Some(0),
        crate::wake::Role::Lights => Some(1),
        crate::wake::Role::Candles => Some(2),
        _ => None,
    }
}

pub fn chip_move(w: Want) -> Option<usize> {
    match w {
        Want::High(_) => Some(0),
        Want::Stomp => Some(1),
        Want::Catch => Some(2),
        Want::Hug => Some(3),
        Want::Freeze => Some(4),
        Want::Wide => Some(5),
        Want::Conga(_) => Some(6),
        Want::Dance(_) => Some(7),
        _ => None,
    }
}

pub fn chip(role: usize, mv: usize) -> Shape {
    let mut s = Shape::new();
    let (w, h) = (128.0, 64.0);
    s.rounded_rect(
        Vec2::ZERO,
        Vec2::new(w + 6.0, h + 6.0),
        34.0,
        Color::srgba(1.0, 0.85, 0.5, 0.85),
        Color::srgba(0.85, 0.55, 0.25, 0.85),
    );
    s.rounded_rect(
        Vec2::ZERO,
        Vec2::new(w, h),
        31.0,
        Color::srgba(0.12, 0.07, 0.14, 0.92),
        Color::srgba(0.06, 0.03, 0.08, 0.92),
    );
    let l = Vec2::new(-30.0, 0.0);
    let gold = Color::srgb(1.0, 0.82, 0.25);
    match role {
        0 => note(&mut s, l + Vec2::new(-6.0, 0.0), 24.0, gold),
        1 => {
            // A light bulb, glowing.
            s.circle(
                l + Vec2::new(0.0, 6.0),
                21.0,
                Color::srgba(1.0, 0.85, 0.4, 0.35),
            );
            s.circle(l + Vec2::new(0.0, 6.0), 14.0, Color::srgb(1.0, 0.92, 0.55));
            s.rounded_rect(
                l + Vec2::new(0.0, -13.0),
                Vec2::new(12.0, 9.0),
                2.0,
                Color::srgb(0.7, 0.7, 0.75),
                Color::srgb(0.5, 0.5, 0.55),
            );
        }
        3 => {
            // The round's surprise: a gold star, glowing.
            s.circle(l, 22.0, Color::srgba(1.0, 0.85, 0.3, 0.3));
            dadtainment_sdk::star(&mut s, l, 20.0, gold);
        }
        _ => {
            // A candle with its flame.
            s.rounded_rect(
                l + Vec2::new(0.0, -8.0),
                Vec2::new(14.0, 26.0),
                3.0,
                Color::srgb(0.97, 0.93, 0.82),
                Color::srgb(0.85, 0.8, 0.68),
            );
            s.poly(
                &[
                    l + Vec2::new(-6.0, 10.0),
                    l + Vec2::new(6.0, 10.0),
                    l + Vec2::new(0.0, 26.0),
                ],
                Color::srgb(1.0, 0.6, 0.12),
            );
            s.circle(l + Vec2::new(0.0, 12.0), 4.0, Color::srgb(1.0, 0.9, 0.4));
        }
    }
    let r = Vec2::new(30.0, 0.0);
    let fill = Color::srgb(0.98, 0.9, 0.82);
    match mv {
        0 => hand(&mut s, r + Vec2::new(0.0, -4.0), 26.0, 0.0, 1.0, fill),
        1 => {
            // A boot stamping down.
            s.rounded_rect(
                r + Vec2::new(-4.0, 4.0),
                Vec2::new(14.0, 26.0),
                4.0,
                fill,
                fill,
            );
            s.rounded_rect(
                r + Vec2::new(3.0, -12.0),
                Vec2::new(28.0, 11.0),
                5.0,
                fill,
                fill,
            );
            for k in 0..3 {
                let x = -10.0 + k as f32 * 10.0;
                s.capsule(
                    r + Vec2::new(x, -21.0),
                    r + Vec2::new(x + (k as f32 - 1.0) * 4.0, -27.0),
                    2.5,
                    gold,
                );
            }
        }
        2 if crate::creature::Creature::now() == crate::creature::Creature::Mummies => {
            // A golden scarab, its turquoise wings open.
            s.circle(
                r + Vec2::new(-12.0, 2.0),
                10.0,
                Color::srgb(0.15, 0.65, 0.68),
            );
            s.circle(
                r + Vec2::new(12.0, 2.0),
                10.0,
                Color::srgb(0.15, 0.65, 0.68),
            );
            s.circle(r, 11.0, Color::srgb(0.98, 0.75, 0.25));
            s.circle(r + Vec2::new(0.0, 13.0), 6.0, Color::srgb(0.98, 0.75, 0.25));
        }
        2 if crate::creature::Creature::now() == crate::creature::Creature::Monsters => {
            // A red rose on its stem.
            s.capsule(
                r + Vec2::new(0.0, -24.0),
                r + Vec2::new(0.0, 2.0),
                2.5,
                Color::srgb(0.3, 0.7, 0.25),
            );
            s.circle(r + Vec2::new(0.0, 8.0), 13.0, Color::srgb(0.85, 0.08, 0.18));
            s.circle(r + Vec2::new(-3.0, 10.0), 7.0, Color::srgb(1.0, 0.3, 0.38));
        }
        7 => {
            // The groove: two music notes over a little dancing figure.
            s.circle(r, 22.0, Color::srgb(1.0, 0.6, 0.85));
            note(
                &mut s,
                r + Vec2::new(-6.0, 4.0),
                16.0,
                Color::srgb(0.25, 0.08, 0.3),
            );
            note(
                &mut s,
                r + Vec2::new(9.0, -2.0),
                13.0,
                Color::srgb(0.25, 0.08, 0.3),
            );
        }
        6 => {
            // Hide and seek: a curved arrow round, a peeking eye.
            s.circle(r, 22.0, Color::srgb(0.75, 0.85, 1.0));
            s.circle(r, 9.0, Color::srgb(1.0, 1.0, 1.0));
            s.circle(r + Vec2::new(2.0, 0.0), 5.0, Color::srgb(0.1, 0.12, 0.25));
            arrow(
                &mut s,
                r + Vec2::new(-16.0, -14.0),
                r + Vec2::new(16.0, -14.0),
                6.0,
                Color::srgb(0.1, 0.12, 0.25),
            );
        }
        5 => {
            // The pose: a little figure, arms out wide, in a gold frame.
            s.circle(r, 22.0, Color::srgb(0.95, 0.78, 0.35));
            s.circle(r + Vec2::new(0.0, 11.0), 5.0, Color::srgb(0.15, 0.1, 0.05));
            s.capsule(
                r + Vec2::new(0.0, 5.0),
                r + Vec2::new(0.0, -8.0),
                3.5,
                Color::srgb(0.15, 0.1, 0.05),
            );
            s.capsule(
                r + Vec2::new(-15.0, 3.0),
                r + Vec2::new(15.0, 3.0),
                2.5,
                Color::srgb(0.15, 0.1, 0.05),
            );
            s.capsule(
                r + Vec2::new(0.0, -8.0),
                r + Vec2::new(-6.0, -17.0),
                2.5,
                Color::srgb(0.15, 0.1, 0.05),
            );
            s.capsule(
                r + Vec2::new(0.0, -8.0),
                r + Vec2::new(6.0, -17.0),
                2.5,
                Color::srgb(0.15, 0.1, 0.05),
            );
        }
        4 => {
            // The music stopped: a pause sign in a round frost-blue badge.
            s.circle(r, 22.0, Color::srgb(0.6, 0.85, 1.0));
            s.rounded_rect(
                r + Vec2::new(-6.5, 0.0),
                Vec2::new(8.0, 24.0),
                2.0,
                Color::srgb(0.1, 0.15, 0.3),
                Color::srgb(0.1, 0.15, 0.3),
            );
            s.rounded_rect(
                r + Vec2::new(6.5, 0.0),
                Vec2::new(8.0, 24.0),
                2.0,
                Color::srgb(0.1, 0.15, 0.3),
                Color::srgb(0.1, 0.15, 0.3),
            );
        }
        2 => {
            // A marigold.
            for p in 0..8 {
                let a = p as f32 / 8.0 * std::f32::consts::TAU;
                s.circle(
                    r + Vec2::new(a.cos(), a.sin()) * 10.0,
                    8.0,
                    Color::srgb(1.0, 0.55, 0.05),
                );
            }
            s.circle(r, 8.0, Color::srgb(1.0, 0.75, 0.15));
        }
        _ => heart(
            &mut s,
            r + Vec2::new(0.0, 2.0),
            18.0,
            Color::srgb(1.0, 0.45, 0.6),
        ),
    }
    s
}

/// A little zombie head with a party hat (the count chip's icon).
pub fn zombie_icon(s: &mut Shape, c: Vec2, r: f32) {
    head(s, c, r, Color::srgb(1.0, 0.35, 0.5));
}

/// A rounded glassy panel with a rim (the HUD's chips, the end card).
pub fn panel(size: Vec2, rim: Color) -> Shape {
    let mut s = Shape::new();
    let r = (size.y * 0.5).min(40.0);
    s.rounded_rect(
        Vec2::ZERO,
        size + Vec2::splat(6.0),
        r + 3.0,
        rim.with_alpha(0.9),
        mix(rim, Color::BLACK, 0.4).with_alpha(0.9),
    );
    s.rounded_rect(
        Vec2::ZERO,
        size,
        r,
        Color::srgba(0.1, 0.07, 0.14, 0.84),
        Color::srgba(0.05, 0.03, 0.08, 0.88),
    );
    s
}

/// One lane's bubble on screen: its picture meshes (one per kind, made
/// once), its label and its dance meter's beads.
pub struct Bubble {
    pub node: Node,
    pub label: Node,
    pub beads: Vec<Node>,
    meshes: Vec<MeshId>,
    pub shown: Option<usize>,
    #[allow(dead_code)]
    pub label_text: String,
    pub lit_beads: usize,
}

impl Bubble {
    pub fn new(ctx: &mut Ctx, slot: usize, z: f32) -> Bubble {
        let meshes: Vec<MeshId> = (0..KINDS)
            .map(|k| ctx.mesh(&bubble(k, slot), false))
            .collect();
        let node = ctx.spawn_mesh(meshes[0], None, Tf::at(0.0, 3000.0, z));
        let label = ctx.spawn_text(
            "",
            36.0,
            player_light(slot),
            5.0,
            None,
            Tf::at(0.0, 3000.0, z + 0.2),
        );
        let mut bead = Shape::new();
        bead.circle(Vec2::ZERO, 13.0, ink());
        bead.circle(Vec2::ZERO, 10.0, Color::srgb(1.0, 0.82, 0.25));
        let bm = ctx.mesh(&bead, false);
        let beads = (0..BEADS)
            .map(|k| {
                let a =
                    std::f32::consts::FRAC_PI_2 - k as f32 / BEADS as f32 * std::f32::consts::TAU;
                let n = ctx.spawn_mesh(
                    bm,
                    Some(node),
                    Tf::at(a.cos() * 132.0, a.sin() * 112.0, 0.3),
                );
                ctx.set_visible(n, false);
                n
            })
            .collect();
        Bubble {
            node,
            label,
            beads,
            meshes,
            shown: None,
            label_text: String::new(),
            lit_beads: 0,
        }
    }

    /// Shows the bubble for `want` at `at` (screen units), its meter at
    /// `meter` (dance-offs), or hides it (None).
    pub fn show(&mut self, ctx: &mut Ctx, what: Option<(Want, Vec2, f32, f32)>, z: f32, time: f32) {
        let Some((want, at, meter, urge)) = what else {
            if self.shown.is_some() {
                self.shown = None;
                ctx.set_transform(self.node, Tf::at(0.0, 3000.0, z));
                ctx.set_transform(self.label, Tf::at(0.0, 3000.0, z));
            }
            return;
        };
        let k = index_of(want);
        if self.shown != Some(k) {
            self.shown = Some(k);
            ctx.set_mesh(self.node, self.meshes[k]);
        }
        // A gentle bob; a little bigger when the guide leads more.
        let s = 0.82 + 0.06 * urge + 0.025 * (time * 2.2).sin();
        ctx.set_transform(
            self.node,
            Tf::at(at.x, at.y + 4.0 * (time * 1.7).sin(), z).scaled(s),
        );
        // (Only the picture: the move is named once, by the top line:
        // copy.rs.)
        let lit = if want.fills() {
            (meter * BEADS as f32).round() as usize
        } else {
            0
        };
        let lit = lit.min(BEADS);
        if lit != self.lit_beads {
            for (i, &b) in self.beads.iter().enumerate() {
                ctx.set_visible(b, i < lit);
            }
            self.lit_beads = lit;
        }
    }

    pub fn despawn(self, ctx: &mut Ctx) {
        ctx.despawn(self.node);
        ctx.despawn(self.label);
    }
}

/// A little face for each creature's card (drawn, no words).
/// The creature's little face for the HUD (the zombies' own icon).
pub fn creature_icon(s: &mut Shape, c: crate::creature::Creature, at: Vec2, r: f32) {
    if c == crate::creature::Creature::Zombies {
        zombie_icon(s, at, r);
    } else {
        emblem(s, c, at, r);
    }
}

fn emblem(s: &mut Shape, c: crate::creature::Creature, at: Vec2, r: f32) {
    use crate::creature::Creature;
    let dark = Color::srgb(0.05, 0.03, 0.06);
    match c {
        Creature::Zombies => {
            s.circle(at, r, Color::srgb(0.5, 0.7, 0.42));
            for x in [-0.38f32, 0.38] {
                s.circle(at + Vec2::new(x * r, 0.12 * r), 0.24 * r, dark);
                s.circle(
                    at + Vec2::new(x * r, 0.1 * r),
                    0.11 * r,
                    Color::srgb(0.8, 0.85, 0.82),
                );
            }
            s.rounded_rect(
                at + Vec2::new(0.0, -0.45 * r),
                Vec2::new(0.6 * r, 0.22 * r),
                4.0,
                dark,
                dark,
            );
            for k in 0..4 {
                s.rounded_rect(
                    at + Vec2::new((k as f32 - 1.5) * 0.14 * r, -0.4 * r),
                    Vec2::new(0.08 * r, 0.1 * r),
                    1.0,
                    Color::srgb(0.85, 0.8, 0.6),
                    Color::srgb(0.85, 0.8, 0.6),
                );
            }
            s.rounded_rect(
                at + Vec2::new(-0.2 * r, 0.62 * r),
                Vec2::new(0.7 * r, 0.05 * r),
                1.0,
                dark,
                dark,
            );
        }
        Creature::Skeletons => {
            s.circle(at, r, Color::srgb(0.96, 0.93, 0.86));
            let petals = [Color::srgb(1.0, 0.45, 0.1), Color::srgb(0.9, 0.15, 0.55)];
            for (k, x) in [-0.38f32, 0.38].into_iter().enumerate() {
                let e = at + Vec2::new(x * r, 0.1 * r);
                for p in 0..8 {
                    let a = p as f32 / 8.0 * std::f32::consts::TAU;
                    s.circle(
                        e + Vec2::new(a.cos(), a.sin()) * 0.3 * r,
                        0.1 * r,
                        petals[k],
                    );
                }
                s.circle(e, 0.22 * r, dark);
            }
            s.poly(
                &[
                    at + Vec2::new(-0.09 * r, -0.12 * r),
                    at + Vec2::new(0.09 * r, -0.12 * r),
                    at + Vec2::new(0.0, -0.28 * r),
                ],
                dark,
            );
            s.circle(
                at + Vec2::new(0.0, 0.62 * r),
                0.13 * r,
                Color::srgb(0.2, 0.7, 0.75),
            );
            s.rounded_rect(
                at + Vec2::new(0.0, -0.5 * r),
                Vec2::new(0.62 * r, 0.04 * r),
                1.0,
                dark,
                dark,
            );
            for k in 0..5 {
                s.rounded_rect(
                    at + Vec2::new((k as f32 - 2.0) * 0.13 * r, -0.5 * r),
                    Vec2::new(0.025 * r, 0.16 * r),
                    1.0,
                    dark,
                    dark,
                );
            }
        }
        Creature::Ghosts => {
            let pale = Color::srgb(0.85, 0.94, 1.0);
            s.circle(at + Vec2::new(0.0, 0.15 * r), 0.8 * r, pale);
            s.rounded_rect(
                at + Vec2::new(0.0, -0.35 * r),
                Vec2::new(1.6 * r, 0.9 * r),
                6.0,
                pale,
                pale,
            );
            for k in 0..4 {
                s.circle(
                    at + Vec2::new((k as f32 - 1.5) * 0.42 * r, -0.8 * r),
                    0.22 * r,
                    pale,
                );
            }
            for x in [-0.3f32, 0.3] {
                s.circle(
                    at + Vec2::new(x * r, 0.2 * r),
                    0.13 * r,
                    Color::srgb(0.2, 0.25, 0.4),
                );
            }
            s.circle(
                at + Vec2::new(0.0, -0.15 * r),
                0.1 * r,
                Color::srgb(0.2, 0.25, 0.4),
            );
        }
        Creature::Mummies => {
            s.circle(at, r, Color::srgb(0.82, 0.74, 0.58));
            for k in 0..5 {
                let y = (k as f32 - 2.0) * 0.36 * r;
                s.rounded_rect(
                    at + Vec2::new(0.05 * r * (k % 2) as f32, y),
                    Vec2::new(1.7 * r * (1.0 - (y / r).powi(2) * 0.5), 0.08 * r),
                    2.0,
                    Color::srgb(0.62, 0.54, 0.4),
                    Color::srgb(0.62, 0.54, 0.4),
                );
            }
            s.rounded_rect(
                at + Vec2::new(0.0, 0.12 * r),
                Vec2::new(1.3 * r, 0.3 * r),
                4.0,
                dark,
                dark,
            );
            for x in [-0.32f32, 0.32] {
                s.circle(
                    at + Vec2::new(x * r, 0.12 * r),
                    0.08 * r,
                    Color::srgb(1.0, 0.8, 0.35),
                );
            }
        }
        Creature::Monsters => {
            // A bat over a full moon.
            s.circle(at, r, Color::srgb(0.95, 0.9, 0.7));
            let bat = Color::srgb(0.12, 0.06, 0.16);
            s.circle(at, 0.18 * r, bat);
            for sd in [-1.0f32, 1.0] {
                s.poly(
                    &[
                        at + Vec2::new(0.1 * sd * r, 0.1 * r),
                        at + Vec2::new(0.95 * sd * r, 0.35 * r),
                        at + Vec2::new(0.75 * sd * r, -0.05 * r),
                        at + Vec2::new(0.55 * sd * r, 0.05 * r),
                        at + Vec2::new(0.4 * sd * r, -0.15 * r),
                        at + Vec2::new(0.1 * sd * r, -0.05 * r),
                    ],
                    bat,
                );
                s.poly(
                    &[
                        at + Vec2::new(0.06 * sd * r, 0.12 * r),
                        at + Vec2::new(0.14 * sd * r, 0.3 * r),
                        at + Vec2::new(0.16 * sd * r, 0.1 * r),
                    ],
                    bat,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each dozing sleeper's chip says what it brings and what wakes
    /// it, each pair its own picture.
    #[test]
    fn every_sleeper_chip_has_its_own_picture() {
        let mut seen = Vec::new();
        for role in 0..CHIP_ROLES {
            for mv in 0..CHIP_MOVES {
                let s = chip(role, mv);
                assert!(!s.is_empty());
                seen.push(chip_index(role, mv));
            }
        }
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), CHIP_ROLES * CHIP_MOVES);
        use crate::wake::{Role, Stem};
        assert_eq!(chip_role(Role::Music(Stem::Drum)), Some(0));
        assert_eq!(chip_role(Role::Lights), Some(1));
        assert_eq!(chip_role(Role::Candles), Some(2));
        assert_eq!(chip_move(Want::High(Side::Left)), Some(0));
        assert_eq!(chip_move(Want::Hug), Some(3));
    }

    #[test]
    fn every_want_has_its_own_picture() {
        let wants = [
            Want::High(Side::Left),
            Want::High(Side::Right),
            Want::Double,
            Want::Low(Side::Left),
            Want::Low(Side::Right),
            Want::Hug,
            Want::Dance(Move::Wiggle),
            Want::Dance(Move::Hips),
            Want::Dance(Move::Chicken),
            Want::Conga(Side::Left),
            Want::Conga(Side::Right),
            Want::Together,
            Want::Stomp,
            Want::Clap,
            Want::Freeze,
            Want::Twist,
            Want::Pull,
            Want::Wide,
            Want::Catch,
        ];
        let mut seen: Vec<usize> = wants.iter().map(|&w| index_of(w)).collect();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), KINDS);
        for k in 0..KINDS {
            assert!(!bubble(k, 0).is_empty());
        }
    }
}
