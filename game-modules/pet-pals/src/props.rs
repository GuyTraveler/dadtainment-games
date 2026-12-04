//! The things the players hold and use, drawn in 2D over the scene (the
//! vet's tools, the grooming tools, treats, toys, a bandana) and a few
//! little effects (hearts, bubbles).
//!
//! A held thing is drawn round where the hand holds it (its origin); its
//! working end (the stethoscope's chest piece, the thermometer's tip, the
//! tweezers' points) is at its `*_TIP`, which is what's held over the
//! animal.

use dadtainment_sdk::{Color, Shape, Vec2, mix, shade};

use crate::fur::{curve, form_light};
use crate::paint::*;

fn heart_points(c: Vec2, r: f32) -> Vec<Vec2> {
    (0..48)
        .map(|i| {
            let t = i as f32 / 48.0 * std::f32::consts::TAU;
            let x = 16.0 * t.sin().powi(3);
            let y =
                13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
            c + Vec2::new(x, y + 2.0) * (r / 32.0)
        })
        .collect()
}

/// A bone shape (the puppy's biscuit).
fn bone(s: &mut Shape, c: Vec2, len: f32, color: Color) {
    let h = len * 0.5;
    s.rounded_rect(
        c,
        Vec2::new(len * 0.8, len * 0.22),
        len * 0.1,
        shade(color, 1.1),
        shade(color, 0.85),
    );
    for x in [-1.0, 1.0] {
        for y in [-1.0, 1.0] {
            let p = c + Vec2::new(x * h * 0.82, y * len * 0.11);
            s.ball(p, len * 0.14, shade(color, 1.15), shade(color, 0.8));
        }
    }
}

/// A glossy heart.
pub fn heart(s: &mut Shape, c: Vec2, r: f32, color: Color) {
    let pts = heart_points(c, r);
    let hi = c + Vec2::new(-0.3 * r, 0.2 * r);
    s.poly_with(&pts, |p| {
        mix(
            shade(color, 1.25),
            shade(color, 0.72),
            (p.distance(hi) / (1.3 * r)).clamp(0.0, 1.0),
        )
    });
    s.ellipse(
        c + Vec2::new(-0.26 * r, 0.22 * r),
        Vec2::new(0.13 * r, 0.08 * r),
        Color::srgba(1.0, 1.0, 1.0, 0.7),
    );
}

fn white() -> Color {
    Color::WHITE
}

/// Silver, lit across.
fn steel(side: f32) -> Color {
    cyl(rgb(206, 210, 216), side, 0.9)
}

// ---- the vet's tools ---------------------------------------------------------------

pub const STETHO_TIP: Vec2 = Vec2::new(0.0, -46.0);
pub const TWEEZERS_TIP: Vec2 = Vec2::new(0.0, -70.0);
pub const DROPS_TIP: Vec2 = Vec2::new(0.0, -64.0);

/// A stethoscope: the chest piece below the hand, soft blue tubing
/// looping up to the ear pieces.
pub fn stethoscope() -> Shape {
    let mut s = Shape::new();
    let tube_col = rgb(110, 170, 220);
    let path = smooth(
        &[
            Vec2::new(0.0, -30.0),
            Vec2::new(0.0, 10.0),
            Vec2::new(-18.0, 60.0),
            Vec2::new(-60.0, 92.0),
            Vec2::new(-92.0, 96.0),
        ],
        6,
    );
    tube(
        &mut s,
        &path,
        4,
        |_| 9.0,
        |_, side| cyl(tube_col, side, 0.5),
    );
    for x in [-1.0, 1.0] {
        let a = Vec2::new(-92.0, 96.0);
        let b = a + Vec2::new(x * 24.0, 34.0);
        tube(
            &mut s,
            &[a, b, b + Vec2::new(x * 4.0, 18.0)],
            3,
            |_| 6.0,
            |_, side| steel(side),
        );
        s.ball(
            b + Vec2::new(x * 4.0, 22.0),
            7.0,
            rgb(80, 80, 90),
            rgb(30, 30, 36),
        );
    }
    let c = STETHO_TIP;
    s.glow(
        c + Vec2::new(4.0, -6.0),
        Vec2::splat(34.0),
        Color::srgba(0.1, 0.1, 0.1, 0.25),
        Color::srgba(0.1, 0.1, 0.1, 0.0),
    );
    disc(&mut s, c, Vec2::splat(26.0), 4, |p, r, _| {
        shade(steel(((p.x - c.x) / 26.0).clamp(-1.0, 1.0)), 1.05 - 0.1 * r)
    });
    disc(&mut s, c, Vec2::splat(19.0), 3, |p, _, _| {
        shade(
            rgb(150, 220, 200),
            0.85 + 0.3 * ((p.y - c.y) / 19.0 * 0.5 + 0.5),
        )
    });
    s.ellipse(
        c + Vec2::new(-7.0, 7.0),
        Vec2::new(6.0, 4.0),
        white().with_alpha(0.6),
    );
    tube(
        &mut s,
        &[c + Vec2::new(0.0, 20.0), Vec2::new(0.0, -30.0)],
        3,
        |_| 10.0,
        |_, side| steel(side),
    );
    s
}

/// Tweezers with rounded tips.
pub fn tweezers() -> Shape {
    let mut s = Shape::new();
    for x in [-1.0, 1.0] {
        tube(
            &mut s,
            &[
                Vec2::new(x * 3.0, 40.0),
                Vec2::new(x * 12.0, -10.0),
                Vec2::new(x * 3.0, TWEEZERS_TIP.y),
            ],
            4,
            |t| 9.0 - 3.0 * t,
            |_, side| steel(side),
        );
    }
    s.ball(
        Vec2::new(0.0, 40.0),
        6.0,
        rgb(230, 232, 236),
        rgb(150, 154, 160),
    );
    s
}

/// A soft roll of bandage (pastel blue, with paw prints), its loose end
/// hanging.
pub fn bandage_roll() -> Shape {
    let mut s = Shape::new();
    let c = Vec2::ZERO;
    rect(
        &mut s,
        Vec2::new(-26.0, -22.0),
        Vec2::new(26.0, 22.0),
        6,
        3,
        |u, _, _| cyl(rgb(190, 222, 246), 1.0 - 2.0 * u, 0.2),
    );
    s.ellipse_with(c + Vec2::new(26.0, 0.0), Vec2::new(10.0, 22.0), |p| {
        shade(rgb(214, 236, 252), 0.9 + 0.1 * (p.y / 22.0))
    });
    s.ellipse(
        c + Vec2::new(26.0, 0.0),
        Vec2::new(4.0, 8.0),
        rgb(170, 200, 230),
    );
    tube(
        &mut s,
        &[
            Vec2::new(-10.0, -22.0),
            Vec2::new(-14.0, -44.0),
            Vec2::new(-6.0, -60.0),
        ],
        3,
        |_| 22.0,
        |_, side| shade(rgb(196, 226, 248), 0.9 + 0.1 * side),
    );
    for k in 0..3 {
        s.circle(
            Vec2::new(-16.0 + k as f32 * 14.0, 6.0 - k as f32 * 8.0),
            3.0,
            rgb(240, 150, 170),
        );
    }
    s
}

/// A dropper bottle of soothing ear drops.
pub fn ear_drops() -> Shape {
    let mut s = Shape::new();
    rect(
        &mut s,
        Vec2::new(-20.0, -30.0),
        Vec2::new(20.0, 30.0),
        6,
        2,
        |u, _, _| cyl(rgb(200, 160, 230), 1.0 - 2.0 * u, 0.6).with_alpha(0.9),
    );
    s.rounded_rect(
        Vec2::new(0.0, 0.0),
        Vec2::new(30.0, 22.0),
        4.0,
        rgb(255, 255, 255),
        rgb(230, 230, 236),
    );
    heart(&mut s, Vec2::new(0.0, 0.0), 7.0, rgb(200, 120, 220));
    tube(
        &mut s,
        &[Vec2::new(0.0, -30.0), Vec2::new(0.0, DROPS_TIP.y)],
        3,
        |t| 12.0 - 8.0 * t,
        |_, side| cyl(rgb(240, 240, 244), side, 0.6).with_alpha(0.9),
    );
    s.rounded_rect(
        Vec2::new(0.0, 40.0),
        Vec2::new(28.0, 22.0),
        10.0,
        rgb(250, 250, 250),
        rgb(210, 210, 216),
    );
    s
}

/// A little bone-shaped biscuit (the puppy's treat).
pub fn treat_bone() -> Shape {
    let mut s = Shape::new();
    bone(&mut s, Vec2::ZERO, 70.0, rgb(214, 160, 100));
    s
}

/// A fish-shaped cracker (the kitten's).
pub fn treat_fish() -> Shape {
    let mut s = Shape::new();
    let body: Vec<Vec2> = (0..30)
        .map(|i| {
            let a = i as f32 / 30.0 * std::f32::consts::TAU;
            Vec2::new(a.cos() * 28.0, a.sin() * 15.0 * (1.0 - 0.3 * a.cos()))
        })
        .collect();
    let col = rgb(240, 170, 90);
    s.poly_with(&body, |p| shade(col, 0.85 + 0.3 * (p.y / 15.0 * 0.5 + 0.5)));
    s.poly(
        &[
            Vec2::new(22.0, 0.0),
            Vec2::new(44.0, 16.0),
            Vec2::new(44.0, -16.0),
        ],
        shade(col, 0.9),
    );
    s.circle(Vec2::new(-16.0, 4.0), 3.0, rgb(90, 50, 30));
    s
}

/// A carrot, its leafy top up (to the bunny and the guinea pig).
pub fn carrot() -> Shape {
    let mut s = Shape::new();
    let top = Vec2::new(0.0, 36.0);
    let tip = Vec2::new(4.0, -46.0);
    for (k, a) in [-0.4f32, 0.0, 0.4].into_iter().enumerate() {
        let d = Vec2::from_angle(std::f32::consts::FRAC_PI_2 + a);
        tube(
            &mut s,
            &[
                top,
                top + d * 22.0,
                top + d * 40.0 + Vec2::new(a * 10.0, 0.0),
            ],
            2,
            |t| 8.0 - 5.0 * t,
            |_, side| shade(rgb(90, 160, 60), 0.8 + 0.2 * side + 0.05 * k as f32),
        );
    }
    tube(
        &mut s,
        &smooth(&[top, (top + tip) * 0.5 + Vec2::new(2.0, 0.0), tip], 5),
        6,
        |t| 26.0 * (1.0 - t).powf(0.7) + 2.0,
        |t, side| {
            let ridge = ((t * 30.0).sin() * 0.5 + 0.5) * 0.08;
            cyl(rgb(244, 130, 40), side, 0.3 - ridge)
        },
    );
    s
}

/// A leaf of fresh greens (romaine).
pub fn greens() -> Shape {
    let mut s = Shape::new();
    let base = Vec2::new(0.0, -40.0);
    let tip = Vec2::new(0.0, 46.0);
    mapped(
        &mut s,
        8,
        12,
        |u, v| {
            let p = base.lerp(tip, v);
            let w = 30.0
                * (v * std::f32::consts::PI).sin().powf(0.6)
                * (1.0 + 0.12 * (v * 30.0 + u * 3.0).sin());
            p + Vec2::new((u - 0.5) * 2.0 * w, 0.0)
        },
        |u, v, _| {
            let rib = (-((u - 0.5) / 0.06).powi(2)).exp();
            mix(
                shade(rgb(90, 170, 70), 0.85 + 0.3 * v),
                rgb(220, 240, 180),
                rib * 0.7,
            )
        },
    );
    s
}

// ---- the salon's tools -------------------------------------------------------------

/// A fluffy towel, held bunched up.
pub fn towel() -> Shape {
    let mut s = Shape::new();
    let col = rgb(250, 196, 210);
    for (k, (c, r)) in [
        (Vec2::new(-14.0, 6.0), Vec2::new(40.0, 32.0)),
        (Vec2::new(20.0, -4.0), Vec2::new(38.0, 30.0)),
        (Vec2::new(0.0, -24.0), Vec2::new(42.0, 24.0)),
    ]
    .into_iter()
    .enumerate()
    {
        disc(&mut s, c, r, 4, |p, rr, _| {
            let l = form_light(p, c, r);
            let terry = noise(p * 0.4, 3 + k as u32);
            shade(
                col,
                (0.65 + 0.45 * l) * (0.94 + 0.1 * terry) * (1.0 - 0.08 * rr),
            )
        });
    }
    for k in 0..6 {
        let y = -30.0 + k as f32 * 6.0;
        s.line(
            Vec2::new(-30.0, y),
            Vec2::new(30.0, y - 2.0),
            1.0,
            Color::srgba(1.0, 1.0, 1.0, 0.2),
        );
    }
    s
}

// ---- dress-up ------------------------------------------------------------------------

/// A red bandana with white polka dots, tied round the neck.
pub fn bandana() -> Shape {
    let mut s = Shape::new();
    let col = rgb(220, 60, 70);
    let pts = [
        Vec2::new(-74.0, 10.0),
        Vec2::new(74.0, 10.0),
        Vec2::new(0.0, -70.0),
    ];
    s.poly_with(&pts, |p| shade(col, 0.8 + 0.3 * ((p.y + 70.0) / 80.0)));
    tube(
        &mut s,
        &[
            Vec2::new(-78.0, 12.0),
            Vec2::new(0.0, 0.0),
            Vec2::new(78.0, 12.0),
        ],
        3,
        |_| 16.0,
        |_, side| shade(col, 0.9 + 0.15 * side),
    );
    for (x, y) in [
        (-40.0, -4.0),
        (0.0, -14.0),
        (40.0, -4.0),
        (-18.0, -36.0),
        (18.0, -36.0),
        (0.0, -56.0),
    ] {
        s.circle(Vec2::new(x, y), 5.0, Color::srgba(1.0, 1.0, 1.0, 0.9));
    }
    s
}

// ---- toys ----------------------------------------------------------------------------

/// A fuzzy tennis ball.
pub fn ball() -> Shape {
    let mut s = Shape::new();
    let c = Vec2::ZERO;
    let r = 26.0;
    disc(&mut s, c, Vec2::splat(r), 6, |p, rr, _| {
        let l = form_light(p, c, Vec2::splat(r));
        let fuzz = noise(p * 0.6, 3);
        shade(
            rgb(214, 236, 70),
            (0.6 + 0.5 * l) * (0.95 + 0.08 * fuzz) * (1.0 - 0.1 * rr),
        )
    });
    for side in [-1.0, 1.0] {
        let pts: Vec<Vec2> = (0..=12)
            .map(|i| {
                let t = -1.0 + 2.0 * i as f32 / 12.0;
                Vec2::new(side * (r * 0.62 - 8.0 * (1.0 - t * t)), t * r * 0.8)
            })
            .collect();
        curve(&mut s, &pts, 3.0, Color::srgba(1.0, 1.0, 0.95, 0.9));
    }
    s
}

pub const WAND_TIP: Vec2 = Vec2::new(0.0, 150.0);

/// A feather wand: a stick with a bunch of bright feathers at its tip.
pub fn feather_wand() -> Shape {
    let mut s = Shape::new();
    tube(
        &mut s,
        &[Vec2::new(0.0, -20.0), WAND_TIP - Vec2::new(0.0, 10.0)],
        4,
        |_| 8.0,
        |_, side| cyl(rgb(200, 160, 110), side, 0.3),
    );
    tube(
        &mut s,
        &[Vec2::new(0.0, -26.0), Vec2::new(0.0, 20.0)],
        4,
        |_| 14.0,
        |_, side| cyl(rgb(240, 120, 150), side, 0.3),
    );
    feathers(&mut s, WAND_TIP);
    s
}

/// The feathers alone (they flutter on their own node).
pub fn feathers(s: &mut Shape, at: Vec2) {
    for (k, (a, col)) in [
        (-0.5, rgb(250, 120, 160)),
        (0.0, rgb(120, 200, 240)),
        (0.5, rgb(250, 210, 90)),
        (-0.25, rgb(170, 130, 240)),
        (0.25, rgb(130, 220, 150)),
    ]
    .into_iter()
    .enumerate()
    {
        let d = Vec2::from_angle(std::f32::consts::FRAC_PI_2 + a);
        let tip = at + d * (56.0 + 6.0 * k as f32);
        mapped(
            s,
            4,
            8,
            |u, v| {
                let p = at.lerp(tip, v);
                let w = 11.0 * (v * std::f32::consts::PI).sin().powf(0.5);
                p + d.perp() * (u - 0.5) * 2.0 * w
            },
            |u, v, _| {
                let rib = (-((u - 0.5) / 0.08).powi(2)).exp();
                mix(shade(col, 0.8 + 0.3 * v), Color::WHITE, rib * 0.5).with_alpha(0.95 - 0.3 * v)
            },
        );
    }
}

// ---- effects -------------------------------------------------------------------------

/// A soap bubble with a rainbow sheen.
pub fn bubble() -> Shape {
    let mut s = Shape::new();
    ring(
        &mut s,
        Vec2::ZERO,
        Vec2::splat(20.0),
        0.75,
        1.0,
        2,
        |t, a| {
            mix(rgb(180, 220, 255), rgb(255, 190, 230), a.sin() * 0.5 + 0.5)
                .with_alpha(0.25 + 0.4 * t)
        },
    );
    s.ellipse(
        Vec2::ZERO,
        Vec2::splat(16.0),
        Color::srgba(1.0, 1.0, 1.0, 0.12),
    );
    s.ellipse(
        Vec2::new(-7.0, 7.0),
        Vec2::new(5.0, 3.5),
        Color::srgba(1.0, 1.0, 1.0, 0.85),
    );
    s
}
