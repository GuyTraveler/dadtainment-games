//! The real equipment of a vet's, a groomer's and a pet owner's, at real
//! sizes (12 world units a centimetre): an otoscope, a pen light, a
//! microchip scanner, nail clippers, a slicker brush and a steel comb, a
//! washcloth, a shampoo bottle, a hand sprayer, a jug, hay, a rope toy;
//! and the furniture: the exam table's scale display, a raised grooming
//! tub, a grooming table, a guinea pig's cage, a shallow splash pool, a
//! cardboard tunnel and a wooden hidey house.
//!
//! A held thing's origin is where the hand holds it; its working end is
//! its `*_TIP`.

use dadtainment_sdk::{Color, Shape, Vec2, mix, shade};

use crate::paint::*;

fn steel(side: f32) -> Color {
    cyl(rgb(206, 210, 216), side, 0.9)
}

fn plastic(c: Color, side: f32) -> Color {
    cyl(c, side, 0.5)
}

// ---- the vet's -------------------------------------------------------------------

pub const OTOSCOPE_TIP: Vec2 = Vec2::new(-74.0, 40.0);
pub const PENLIGHT_TIP: Vec2 = Vec2::new(0.0, -80.0);
pub const SCANNER_TIP: Vec2 = Vec2::new(0.0, -70.0);
pub const CLIPPERS_TIP: Vec2 = Vec2::new(0.0, -62.0);

/// An otoscope: a black handle, the head with its lens, the cone
/// pointing to the left.
pub fn otoscope() -> Shape {
    let mut s = Shape::new();
    tube(
        &mut s,
        &[Vec2::new(0.0, -70.0), Vec2::new(0.0, 20.0)],
        6,
        |_| 30.0,
        |_, side| plastic(rgb(40, 40, 46), side),
    );
    for k in 0..6 {
        s.line(
            Vec2::new(-14.0, -60.0 + k as f32 * 12.0),
            Vec2::new(14.0, -60.0 + k as f32 * 12.0),
            2.0,
            Color::srgba(0.0, 0.0, 0.0, 0.3),
        );
    }
    s.rounded_rect(
        Vec2::new(0.0, 36.0),
        Vec2::new(40.0, 34.0),
        8.0,
        rgb(240, 242, 246),
        rgb(190, 194, 200),
    );
    tube(
        &mut s,
        &[Vec2::new(-16.0, 40.0), OTOSCOPE_TIP],
        5,
        |t| 22.0 - 14.0 * t,
        |_, side| plastic(rgb(230, 232, 236), side),
    );
    s.ellipse(
        Vec2::new(12.0, 40.0),
        Vec2::new(9.0, 11.0),
        rgb(90, 130, 160),
    );
    s.ellipse(
        Vec2::new(10.0, 44.0),
        Vec2::new(3.0, 4.0),
        Color::srgba(1.0, 1.0, 1.0, 0.7),
    );
    s
}

/// A slim pen light, its beam end down.
pub fn pen_light() -> Shape {
    let mut s = Shape::new();
    tube(
        &mut s,
        &[Vec2::new(0.0, 70.0), PENLIGHT_TIP],
        5,
        |_| 14.0,
        |_, side| steel(side),
    );
    tube(
        &mut s,
        &[Vec2::new(7.0, 60.0), Vec2::new(7.0, 20.0)],
        2,
        |_| 3.0,
        |_, side| steel(side * 0.5),
    );
    s.ellipse(PENLIGHT_TIP, Vec2::new(6.0, 3.0), rgb(255, 250, 210));
    s
}

/// A hand-held microchip scanner: a paddle with its little screen.
pub fn scanner() -> Shape {
    let mut s = Shape::new();
    tube(
        &mut s,
        &[Vec2::new(0.0, 60.0), Vec2::new(0.0, -10.0)],
        5,
        |_| 30.0,
        |_, side| plastic(rgb(60, 140, 200), side),
    );
    s.ellipse_with(Vec2::new(0.0, -40.0), Vec2::new(44.0, 34.0), |p| {
        shade(
            rgb(70, 150, 210),
            0.75 + 0.35 * ((p.y + 40.0) / 34.0 * 0.5 + 0.5),
        )
    });
    s.rounded_rect(
        Vec2::new(0.0, 26.0),
        Vec2::new(22.0, 26.0),
        4.0,
        rgb(180, 230, 200),
        rgb(130, 190, 160),
    );
    s
}

/// Small pet nail clippers (scissor type), the blades down.
pub fn clippers() -> Shape {
    let mut s = Shape::new();
    for x in [-1.0, 1.0] {
        let ring: Vec<Vec2> = (0..20)
            .map(|i| {
                Vec2::new(x * 16.0, 34.0)
                    + Vec2::from_angle(i as f32 / 20.0 * std::f32::consts::TAU) * 13.0
            })
            .collect();
        crate::paint::soft_line(&mut s, &ring, 6.0, 1.0, rgb(230, 90, 100));
        tube(
            &mut s,
            &[
                Vec2::new(x * 10.0, 22.0),
                Vec2::new(x * 3.0, -20.0),
                Vec2::new(-x * 2.0, CLIPPERS_TIP.y),
            ],
            3,
            |t| 7.0 - 3.0 * t,
            |_, side| steel(side),
        );
    }
    s.circle(Vec2::new(0.0, -20.0), 4.0, rgb(150, 154, 160));
    s
}

/// A soft damp washcloth, folded in the hand.
pub fn cloth() -> Shape {
    let mut s = Shape::new();
    let col = rgb(170, 214, 236);
    s.rounded_rect(
        Vec2::ZERO,
        Vec2::new(74.0, 52.0),
        14.0,
        shade(col, 1.08),
        shade(col, 0.82),
    );
    for k in 0..8 {
        let y = -20.0 + k as f32 * 6.0;
        s.line(
            Vec2::new(-30.0, y),
            Vec2::new(30.0, y - 1.0),
            1.0,
            Color::srgba(1.0, 1.0, 1.0, 0.2),
        );
    }
    s.ellipse(
        Vec2::new(-10.0, 12.0),
        Vec2::new(20.0, 6.0),
        Color::srgba(1.0, 1.0, 1.0, 0.25),
    );
    s
}

/// A steel grooming comb (wide and fine teeth).
pub fn comb() -> Shape {
    let mut s = Shape::new();
    tube(
        &mut s,
        &[Vec2::new(-90.0, 0.0), Vec2::new(90.0, 0.0)],
        3,
        |_| 16.0,
        |_, side| steel(side),
    );
    for i in 0..30 {
        let x = -84.0 + i as f32 * 5.8;
        s.line(Vec2::new(x, -6.0), Vec2::new(x, -34.0), 2.0, steel(0.2));
    }
    s
}

/// A slicker brush: a paddle of fine bent pins on a plastic handle.
pub fn slicker() -> Shape {
    let mut s = Shape::new();
    tube(
        &mut s,
        &[Vec2::new(0.0, 90.0), Vec2::new(0.0, 10.0)],
        5,
        |t| 22.0 + 6.0 * t,
        |_, side| plastic(rgb(220, 90, 120), side),
    );
    s.rounded_rect(
        Vec2::new(0.0, -12.0),
        Vec2::new(100.0, 40.0),
        10.0,
        rgb(230, 100, 130),
        rgb(180, 70, 100),
    );
    for i in 0..60u32 {
        let p = Vec2::new(-44.0 + 88.0 * rand(i, 8), -22.0 + 22.0 * rand(i, 9));
        s.line(p, p + Vec2::new(1.5, -8.0), 1.2, rgb(210, 214, 220));
    }
    s
}

pub const SHAMPOO_TIP: Vec2 = Vec2::new(-30.0, -70.0);
pub const SPRAYER_TIP: Vec2 = Vec2::new(-24.0, -60.0);
pub const JUG_TIP: Vec2 = Vec2::new(-60.0, -40.0);
pub const HAY_TIP: Vec2 = Vec2::new(0.0, -40.0);
pub const PEAS_TIP: Vec2 = Vec2::new(-30.0, -20.0);

/// A pet shampoo bottle with a flip cap, tipped to squeeze.
pub fn shampoo() -> Shape {
    let mut s = Shape::new();
    let mut b = Shape::new();
    rect(
        &mut b,
        Vec2::new(-24.0, -50.0),
        Vec2::new(24.0, 50.0),
        8,
        2,
        |u, _, _| plastic(rgb(120, 200, 190), 1.0 - 2.0 * u),
    );
    rect(
        &mut b,
        Vec2::new(-18.0, -20.0),
        Vec2::new(18.0, 20.0),
        4,
        1,
        |_, _, _| rgb(250, 248, 240),
    );
    crate::props::heart(&mut b, Vec2::ZERO, 12.0, rgb(90, 170, 160));
    b.rounded_rect(
        Vec2::new(0.0, -60.0),
        Vec2::new(26.0, 20.0),
        5.0,
        rgb(250, 250, 250),
        rgb(210, 210, 214),
    );
    b.transform(Vec2::ZERO, 0.45, Vec2::ONE);
    s.extend(b);
    s
}

/// A hand sprayer on its hose.
pub fn sprayer() -> Shape {
    let mut s = Shape::new();
    tube(
        &mut s,
        &smooth(
            &[
                Vec2::new(0.0, 40.0),
                Vec2::new(20.0, 100.0),
                Vec2::new(80.0, 130.0),
                Vec2::new(150.0, 120.0),
            ],
            6,
        ),
        4,
        |_| 12.0,
        |_, side| cyl(rgb(170, 176, 184), side, 0.6),
    );
    tube(
        &mut s,
        &[Vec2::new(0.0, 40.0), Vec2::new(-10.0, -30.0)],
        4,
        |_| 22.0,
        |_, side| steel(side),
    );
    s.ellipse_with(Vec2::new(-16.0, -46.0), Vec2::new(26.0, 18.0), |p| {
        steel(((p.x + 16.0) / 26.0).clamp(-1.0, 1.0))
    });
    s.ellipse(
        Vec2::new(-18.0, -54.0),
        Vec2::new(20.0, 7.0),
        rgb(150, 156, 164),
    );
    s
}

/// A plastic jug of warm water, tipped to pour.
pub fn jug() -> Shape {
    let mut s = Shape::new();
    let mut b = Shape::new();
    rect(
        &mut b,
        Vec2::new(-30.0, -40.0),
        Vec2::new(30.0, 40.0),
        8,
        2,
        |u, _, _| Color::srgba(0.75, 0.88, 0.95, 0.75).with_alpha(0.5 + 0.3 * (u - 0.5).abs()),
    );
    rect(
        &mut b,
        Vec2::new(-28.0, -38.0),
        Vec2::new(28.0, 16.0),
        6,
        2,
        |_, v, _| mix(rgb(120, 180, 230), rgb(170, 210, 240), v).with_alpha(0.8),
    );
    b.poly(
        &[
            Vec2::new(-30.0, 40.0),
            Vec2::new(-48.0, 48.0),
            Vec2::new(-30.0, 30.0),
        ],
        Color::srgba(0.75, 0.88, 0.95, 0.8),
    );
    tube(
        &mut b,
        &smooth(
            &[
                Vec2::new(30.0, 30.0),
                Vec2::new(50.0, 20.0),
                Vec2::new(50.0, -20.0),
                Vec2::new(30.0, -30.0),
            ],
            5,
        ),
        3,
        |_| 8.0,
        |_, side| plastic(rgb(200, 220, 235), side),
    );
    b.transform(Vec2::ZERO, 0.6, Vec2::ONE);
    s.extend(b);
    s
}

/// A handful of fresh hay.
pub fn hay() -> Shape {
    let mut s = Shape::new();
    for i in 0..70u32 {
        let a = -0.6 + 1.2 * rand(i, 3);
        let c = Vec2::new(-20.0 + 40.0 * rand(i, 4), -30.0 + 50.0 * rand(i, 5));
        let d = Vec2::from_angle(std::f32::consts::FRAC_PI_2 + a) * (20.0 + 22.0 * rand(i, 6));
        let col = mix(rgb(214, 196, 120), rgb(170, 170, 90), rand(i, 7));
        s.line(c - d * 0.5, c + d * 0.5, 2.0, col);
    }
    s
}

/// A little dish of peas (thawed, the duckling's favourite).
pub fn pea_dish() -> Shape {
    let mut s = Shape::new();
    s.ellipse_with(Vec2::new(0.0, -4.0), Vec2::new(40.0, 16.0), |p| {
        shade(
            rgb(240, 240, 244),
            0.8 + 0.2 * ((p.y + 4.0) / 16.0 * 0.5 + 0.5),
        )
    });
    for i in 0..12u32 {
        let p = Vec2::new(-28.0 + 56.0 * rand(i, 12), -2.0 + 10.0 * rand(i, 13));
        s.ball(p, 5.0, rgb(160, 220, 100), rgb(80, 150, 50));
    }
    s
}

/// A strip of red bell pepper (a guinea pig's vitamin C).
pub fn pepper() -> Shape {
    let mut s = Shape::new();
    tube(
        &mut s,
        &smooth(
            &[
                Vec2::new(0.0, 40.0),
                Vec2::new(4.0, 0.0),
                Vec2::new(0.0, -40.0),
            ],
            5,
        ),
        4,
        |t| 16.0 - 4.0 * (t - 0.5).abs(),
        |_, side| cyl(rgb(220, 40, 40), side, 0.9),
    );
    s
}
