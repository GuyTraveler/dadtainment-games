//! The pieces the family handles, each drawn round its own origin so the
//! game can move, flip and swap them: produce and slices, the knife, pans
//! and pancakes, the mixing bowl and the baking things, patties and corn,
//! plates, and the dinner table for the end.

use dadtainment_sdk::{Color, Shape, Vec2, mix, shade};

use crate::art::{
    self, bowl_back, bowl_front, carrot, carrot_coin, cookie, corn, cucumber, cucumber_slice,
    knife, lettuce_head, lettuce_shred, patty, tomato, tomato_slice,
};
use crate::paint::*;

fn white() -> Color {
    Color::WHITE
}

/// The vegetables chopped on the board.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Veg {
    Lettuce,
    Tomato,
    Cucumber,
    Carrot,
}

impl Veg {
    /// In the order they come to the board (the lettuce first: the
    /// salad's base).
    pub const ALL: [Veg; 4] = [Veg::Lettuce, Veg::Tomato, Veg::Cucumber, Veg::Carrot];

    pub fn whole(self) -> Shape {
        let mut s = Shape::new();
        match self {
            Veg::Lettuce => lettuce_head(&mut s, Vec2::new(0.0, 6.0), 96.0),
            Veg::Tomato => tomato(&mut s, Vec2::ZERO, 84.0),
            Veg::Cucumber => cucumber(&mut s, Vec2::new(-170.0, -6.0), Vec2::new(170.0, 6.0), 68.0),
            Veg::Carrot => carrot(&mut s, Vec2::new(-130.0, 4.0), Vec2::new(190.0, -8.0), 50.0),
        }
        s
    }

    pub fn slice(self, seed: u32) -> Shape {
        let mut s = Shape::new();
        match self {
            Veg::Lettuce => lettuce_shred(&mut s, Vec2::ZERO, Vec2::new(46.0, 22.0), seed),
            Veg::Tomato => tomato_slice(&mut s, Vec2::ZERO, Vec2::new(54.0, 40.0), seed),
            Veg::Cucumber => cucumber_slice(&mut s, Vec2::ZERO, Vec2::new(38.0, 28.0), seed),
            Veg::Carrot => carrot_coin(&mut s, Vec2::ZERO, 26.0),
        }
        s
    }

    /// Slices a whole one makes.
    pub fn slices(self) -> u32 {
        match self {
            Veg::Lettuce => 5,
            Veg::Tomato => 4,
            Veg::Cucumber => 5,
            Veg::Carrot => 5,
        }
    }

    /// The whole one's length across (the slices come off its right end).
    pub fn length(self) -> f32 {
        match self {
            Veg::Lettuce => 200.0,
            Veg::Tomato => 170.0,
            Veg::Cucumber => 340.0,
            Veg::Carrot => 320.0,
        }
    }
}

/// The knife upright, as it chops: edge down, its handle to the right.
/// The origin is the middle of the edge.
pub fn chopping_knife() -> Shape {
    let mut s = Shape::new();
    knife(
        &mut s,
        Vec2::new(-150.0, 62.0),
        Vec2::new(300.0, 62.0),
        false,
    );
    s
}

/// A salad bowl's inside (the heap goes over it, then the front).
pub fn salad_bowl_back() -> Shape {
    let mut s = Shape::new();
    bowl_back(&mut s, Vec2::ZERO, 170.0);
    s
}

pub fn salad_bowl_front() -> Shape {
    let mut s = Shape::new();
    bowl_front(&mut s, Vec2::ZERO, 170.0);
    s
}

/// A heap of chopped salad (scaled up as it grows), its base at the origin:
/// a bed of torn lettuce, with the tomato, cucumber and carrot over it and
/// a few leaves tucked among them.
pub fn salad_heap() -> Shape {
    heap(16, 34)
}

/// A heap of `leaves` torn leaves under `pieces` of the rest.
fn heap(leaves: u32, pieces: u32) -> Shape {
    let mut s = Shape::new();
    for i in 0..leaves {
        let a = rand(i, 196) * std::f32::consts::PI;
        let r = 0.35 + 0.65 * rand(i, 197).sqrt();
        let p = Vec2::new(a.cos() * 150.0 * r, (a.sin() * 64.0 * r) - 16.0);
        lettuce_shred(&mut s, p, Vec2::new(48.0, 24.0), i);
    }
    for i in 0..pieces {
        let a = rand(i, 200) * std::f32::consts::PI;
        let r = rand(i, 201).sqrt();
        let p = Vec2::new(a.cos() * 140.0 * r, (a.sin() * 70.0 * r) - 10.0);
        match i % 4 {
            0 => tomato_slice(&mut s, p, Vec2::new(30.0, 22.0), i),
            1 => cucumber_slice(&mut s, p, Vec2::new(24.0, 18.0), i),
            2 => lettuce_shred(&mut s, p, Vec2::new(32.0, 16.0), i + 40),
            _ => carrot_coin(&mut s, p, 17.0),
        }
    }
    s
}

/// A full salad bowl (a lighter heap): the title's card drew it before
/// the cards showed captured key art; kept for the pieces' tests.
#[cfg_attr(not(test), allow(dead_code))]
pub fn salad_card() -> Shape {
    let mut s = Shape::new();
    bowl_back(&mut s, Vec2::ZERO, 170.0);
    s.extend(heap(12, 12));
    bowl_front(&mut s, Vec2::ZERO, 170.0);
    s
}

// ---- stove ---------------------------------------------------------------

/// How flat a round thing lying on the counter or the griddle looks
/// (height over width): the viewing angle of every plate and pancake here.
pub const TILT: f32 = 0.42;

/// A full pancake's size on the griddle (smaller pours are scaled down).
pub const CAKE_R: Vec2 = Vec2::new(100.0, 100.0 * TILT);

fn cake_edge(a: f32) -> f32 {
    1.0 + 0.025 * (3.0 * a).sin() + 0.015 * (7.0 * a + 1.0).sin()
}

/// Fresh batter in the pan: pale, wet and glossy.
pub fn cake_batter() -> Shape {
    let mut s = Shape::new();
    let r = CAKE_R;
    s.ellipse(
        Vec2::new(0.0, -3.0),
        r * Vec2::new(1.0, 1.02),
        rgb(214, 182, 118),
    );
    blob(&mut s, Vec2::ZERO, r, 5, 44, cake_edge, |p, rr, _| {
        let n = fbm(p * 0.05, 215);
        shade(
            mix(rgb(252, 238, 192), rgb(238, 212, 150), rr.powi(3)),
            0.97 + 0.05 * n,
        )
    });
    sheen(
        &mut s,
        Vec2::new(-28.0, 12.0),
        Vec2::new(44.0, 14.0),
        white(),
        0.4,
    );
    sheen(
        &mut s,
        Vec2::new(-34.0, 15.0),
        Vec2::new(14.0, 5.0),
        white(),
        0.5,
    );
    s
}

/// The batter setting from the edge in: a matte, drier ring.
pub fn cake_set_edge() -> Shape {
    let mut s = Shape::new();
    ring(&mut s, Vec2::ZERO, CAKE_R, 0.72, 1.0, 3, |t, a| {
        let n = noise(Vec2::new(a * 3.0, t * 2.0), 216);
        mix(rgb(236, 206, 146), rgb(226, 188, 124), t)
            .with_alpha((t * 1.4).min(1.0) * (0.75 + 0.2 * n))
    });
    s
}

/// A bubble rising in the batter (unit size, scaled).
pub fn cake_bubble() -> Shape {
    let mut s = Shape::new();
    s.ellipse(
        Vec2::new(0.0, -0.6),
        Vec2::new(6.0, 3.6),
        rgb(222, 194, 132),
    );
    s.ellipse_with(Vec2::ZERO, Vec2::new(5.4, 3.2), |p| {
        mix(
            rgb(255, 248, 222),
            rgb(236, 214, 160),
            (p.y / -3.2 * 0.5 + 0.5).clamp(0.0, 1.0),
        )
    });
    s.ellipse(Vec2::new(-1.6, 1.1), Vec2::new(1.4, 0.8), white());
    s
}

/// Where a bubble popped: a little open crater.
pub fn cake_popped() -> Shape {
    let mut s = Shape::new();
    s.ellipse(Vec2::ZERO, Vec2::new(5.6, 3.3), rgb(232, 204, 146));
    s.ellipse(Vec2::new(0.0, -0.3), Vec2::new(3.6, 2.0), rgb(176, 126, 68));
    s.ellipse(Vec2::new(0.0, -0.6), Vec2::new(2.0, 1.1), rgb(132, 86, 40));
    s
}

/// The cooked side of a pancake: golden brown, mottled where it touched
/// the pan, paler round the edge, with its soft thick side below.
pub fn cake_golden() -> Shape {
    let mut s = Shape::new();
    let r = CAKE_R;
    s.ellipse(
        Vec2::new(0.0, -7.0),
        r * Vec2::new(0.99, 1.0),
        rgb(236, 196, 128),
    );
    rect(
        &mut s,
        Vec2::new(-r.x * 0.99, -7.0),
        Vec2::new(r.x * 0.99, 0.0),
        12,
        1,
        |u, _, _| cyl(rgb(238, 200, 136), 1.0 - 2.0 * u, 0.1),
    );
    blob(&mut s, Vec2::ZERO, r, 6, 44, cake_edge, |p, rr, _| {
        let n = fbm(p * 0.05, 213);
        let lace = fbm(p * 0.16, 217);
        let golden = mix(rgb(226, 156, 64), rgb(184, 104, 38), n * 0.8 + lace * 0.25);
        mix(
            golden,
            rgb(242, 202, 128),
            ((rr - 0.78) * 4.5).clamp(0.0, 1.0),
        )
    });
    sheen(
        &mut s,
        Vec2::new(-30.0, 14.0),
        Vec2::new(46.0, 16.0),
        white(),
        0.18,
    );
    s
}

/// A wisp of steam (rises and swells as it's moved).
pub fn steam_wisp() -> Shape {
    let mut s = Shape::new();
    for i in 0..4 {
        let t = i as f32 / 3.0;
        let p = Vec2::new(10.0 * (t * 4.0).sin(), t * 70.0);
        sheen(
            &mut s,
            p,
            Vec2::new(22.0 + 12.0 * t, 26.0 + 14.0 * t),
            white(),
            0.16 * (1.0 - 0.5 * t),
        );
    }
    s
}

/// The batter jug, facing right: held by its handle (the origin, where the
/// hand is), a clear glass jug half full of batter, its spout at the top
/// right ([`JUG_SPOUT`]).
pub fn jug(facing_left: bool) -> Shape {
    let mut s = Shape::new();
    let (l, r, bottom, top) = (36.0, 156.0, -100.0, 50.0);
    let level = 6.0;
    let side = |y: f32| (y - bottom) / (top - bottom) * 6.0;
    // The batter inside (seen through the glass), lit like a cylinder,
    // and its surface.
    patch(
        &mut s,
        [
            Vec2::new(l + 6.0, bottom + 6.0),
            Vec2::new(r - 6.0, bottom + 6.0),
            Vec2::new(r - 5.0, level),
            Vec2::new(l + 5.0, level),
        ],
        12,
        6,
        |u, _, p| {
            cyl(
                shade(rgb(246, 220, 150), 0.96 + 0.06 * noise(p * 0.05, 218)),
                1.0 - 2.0 * u,
                0.15,
            )
        },
    );
    s.ellipse_with(
        Vec2::new((l + r) * 0.5, level),
        Vec2::new((r - l) * 0.5 - 5.0, 9.0),
        |p| {
            mix(
                rgb(252, 236, 186),
                rgb(232, 204, 140),
                ((p.x - l) / (r - l)).clamp(0.0, 1.0),
            )
        },
    );
    // The glass: a faint body, brighter edges, a streak of window light,
    // a thick base.
    let body = [
        Vec2::new(l, bottom),
        Vec2::new(r, bottom),
        Vec2::new(r + side(top), top),
        Vec2::new(l - side(top), top),
    ];
    patch(&mut s, body, 12, 2, |u, _, _| {
        let edge = ((u - 0.5).abs() * 2.0).powi(5);
        Color::srgba(0.86, 0.92, 0.96, 0.12 + 0.5 * edge)
    });
    s.ellipse(
        Vec2::new((l + r) * 0.5, bottom + 4.0),
        Vec2::new((r - l) * 0.5, 8.0),
        Color::srgba(0.8, 0.88, 0.92, 0.45),
    );
    soft_line(
        &mut s,
        &[
            Vec2::new(l + 22.0, bottom + 18.0),
            Vec2::new(l + 18.0, top - 12.0),
        ],
        5.0,
        3.0,
        Color::srgba(1.0, 1.0, 1.0, 0.55),
    );
    // Measuring marks.
    for k in 0..3 {
        let y = bottom + 34.0 + k as f32 * 30.0;
        s.line(
            Vec2::new(r - 30.0, y),
            Vec2::new(r - 10.0, y),
            2.5,
            Color::srgba(0.25, 0.35, 0.6, 0.5),
        );
    }
    // The rim and spout.
    let c = Vec2::new((l + r) * 0.5 + 3.0, top);
    ring(
        &mut s,
        c,
        Vec2::new((r - l) * 0.5 + 6.0, 12.0),
        0.86,
        1.0,
        1,
        |_, a| Color::srgba(0.9, 0.95, 1.0, 0.5 + 0.35 * a.sin().max(0.0)),
    );
    s.poly(
        &[
            Vec2::new(r + 2.0, top - 8.0),
            JUG_SPOUT + Vec2::new(4.0, 2.0),
            Vec2::new(r + 2.0, top + 10.0),
        ],
        Color::srgba(0.88, 0.94, 0.98, 0.6),
    );
    // The handle: a thick glass loop the hand holds.
    let loop_path = smooth(
        &[
            Vec2::new(l, top - 14.0),
            Vec2::new(-4.0, top - 22.0),
            Vec2::new(-14.0, 0.0),
            Vec2::new(-4.0, -50.0),
            Vec2::new(l, bottom + 30.0),
        ],
        6,
    );
    tube(
        &mut s,
        &loop_path,
        6,
        |_| 18.0,
        |_, side| {
            let edge = side.abs().powi(3);
            Color::srgba(0.86, 0.92, 0.96, 0.3 + 0.5 * edge)
        },
    );
    if facing_left {
        s.transform(Vec2::ZERO, 0.0, Vec2::new(-1.0, 1.0));
    }
    s
}

/// The jug's spout (facing right; mirrored when it faces left).
pub const JUG_SPOUT: Vec2 = Vec2::new(178.0, 58.0);

/// The jug's own shadow on the counter where it stands.
pub fn jug_shadow() -> Shape {
    let mut s = Shape::new();
    shadow(
        &mut s,
        Vec2::new(-92.0, -104.0),
        Vec2::new(78.0, 16.0),
        0.45,
    );
    s
}

/// A stream of batter, from the spout (origin) straight down one unit
/// (scaled to the fall).
pub fn batter_stream() -> Shape {
    stream(rgb(244, 216, 146), 17.0)
}

/// A falling stream (batter, milk, flour, sugar) of colour `c`, `width`
/// wide, one unit long downwards from the origin.
pub fn stream(c: Color, width: f32) -> Shape {
    let mut s = Shape::new();
    tube(
        &mut s,
        &[Vec2::ZERO, Vec2::new(0.0, -1.0)],
        4,
        |_| width,
        |_, side| cyl(c, side, 0.35).with_alpha(c.alpha()),
    );
    s
}

/// A slotted spatula held in the right hand: the grip at the origin, the
/// handle down and to the left to the flat blade ([`SPATULA_BLADE`]),
/// lying level so it can slide under a pancake. Mirrored for the left
/// hand.
pub fn spatula(left_hand: bool) -> Shape {
    let mut s = Shape::new();
    let b = SPATULA_BLADE;
    // Blade: a steel trapezoid lying flat (nearer edge lower, wider).
    let blade = [
        b + Vec2::new(-66.0, -20.0),
        b + Vec2::new(62.0, -20.0),
        b + Vec2::new(52.0, 18.0),
        b + Vec2::new(-54.0, 18.0),
    ];
    patch(&mut s, blade, 10, 4, |u, v, p| {
        let reflect = (-((u * 1.3 - v * 0.5 - 0.4).powi(2)) / 0.03).exp();
        mix(
            brushed(rgb(178, 182, 190), p, 220),
            rgb(236, 240, 244),
            reflect * 0.6,
        )
    });
    rect(
        &mut s,
        blade[0] + Vec2::new(0.0, -5.0),
        blade[1],
        8,
        1,
        |_, v, _| shade(rgb(150, 154, 160), 0.7 + 0.3 * v),
    );
    for k in 0..4 {
        let x = -36.0 + k as f32 * 24.0;
        s.quad(
            [
                b + Vec2::new(x - 4.0, -10.0),
                b + Vec2::new(x + 4.0, -10.0),
                b + Vec2::new(x + 3.5, 10.0),
                b + Vec2::new(x - 3.5, 10.0),
            ],
            [rgb(40, 40, 44); 4],
        );
    }
    // Neck and handle up to the hand.
    let neck_top = Vec2::new(-30.0, -104.0);
    tube(
        &mut s,
        &[b + Vec2::new(8.0, 16.0), neck_top],
        4,
        |_| 10.0,
        |_, side| cyl(rgb(186, 190, 196), side, 0.7),
    );
    tube(
        &mut s,
        &smooth(
            &[neck_top, Vec2::new(-12.0, -40.0), Vec2::new(4.0, 14.0)],
            6,
        ),
        6,
        |t| 20.0 + 4.0 * t,
        |_, side| cyl(rgb(36, 32, 30), side, 0.3),
    );
    s.ellipse(
        Vec2::new(-24.0, -84.0),
        Vec2::new(4.0, 4.0),
        rgb(200, 200, 204),
    );
    if left_hand {
        s.transform(Vec2::ZERO, 0.0, Vec2::new(-1.0, 1.0));
    }
    s
}

/// The spatula blade's middle from the hand (right hand; x mirrored for
/// the left).
pub const SPATULA_BLADE: Vec2 = Vec2::new(-46.0, -164.0);

/// A glazed utensil crock: its open top and shadow (the spatula stands in
/// it, between this and [`crock_front`]).
pub fn crock_back() -> Shape {
    let mut s = Shape::new();
    shadow(&mut s, Vec2::new(14.0, -6.0), Vec2::new(62.0, 16.0), 0.45);
    s.ellipse(
        Vec2::new(0.0, 120.0),
        Vec2::new(46.0, 13.0),
        rgb(60, 52, 46),
    );
    // A wooden spoon standing in it too.
    tube(
        &mut s,
        &[Vec2::new(14.0, 110.0), Vec2::new(40.0, 236.0)],
        4,
        |_| 12.0,
        |_, side| cyl(rgb(196, 150, 96), side, 0.2),
    );
    s.ellipse_with(Vec2::new(44.0, 252.0), Vec2::new(17.0, 24.0), |p| {
        mix(
            rgb(214, 170, 110),
            rgb(160, 116, 70),
            ((p.x - 30.0) / 30.0).clamp(0.0, 1.0),
        )
    });
    s
}

pub fn crock_front() -> Shape {
    let mut s = Shape::new();
    let body = [
        Vec2::new(-40.0, 0.0),
        Vec2::new(40.0, 0.0),
        Vec2::new(47.0, 118.0),
        Vec2::new(-47.0, 118.0),
    ];
    patch(&mut s, body, 12, 6, |u, v, p| {
        cyl(
            shade(
                rgb(214, 226, 222),
                0.94 + 0.05 * noise(p * 0.05, 221) + 0.05 * v,
            ),
            1.0 - 2.0 * u,
            0.5,
        )
    });
    s.ellipse_with(Vec2::new(0.0, 0.0), Vec2::new(40.0, 10.0), |p| {
        cyl(
            rgb(200, 212, 208),
            (p.x / 40.0).clamp(-1.0, 1.0) * -1.0,
            0.2,
        )
    });
    ring(
        &mut s,
        Vec2::new(0.0, 120.0),
        Vec2::new(46.0, 13.0),
        0.86,
        1.0,
        1,
        |_, a| shade(rgb(230, 240, 236), 0.85 + 0.25 * a.sin().max(0.0)),
    );
    s.line(
        Vec2::new(-44.0, 92.0),
        Vec2::new(44.0, 92.0),
        5.0,
        rgb(90, 130, 160),
    );
    s
}

/// A plate (for the pancake stack, the grill), at the origin.
pub fn plate(rx: f32) -> Shape {
    let mut s = Shape::new();
    let r = Vec2::new(rx, rx * 0.4);
    shadow(&mut s, Vec2::new(10.0, -12.0), r * 1.05, 0.4);
    disc(&mut s, Vec2::ZERO, r, 4, |_, rr, _| {
        mix(
            rgb(252, 252, 252),
            rgb(212, 216, 222),
            (rr - 0.62).max(0.0) * 2.6,
        )
    });
    ring(&mut s, Vec2::ZERO, r, 0.62, 0.66, 1, |_, _| {
        rgb(206, 210, 216)
    });
    s
}

/// One pancake on a stack (its edge seen from the side).
pub fn stacked_pancake() -> Shape {
    let mut s = Shape::new();
    let r = Vec2::new(95.0, 36.0);
    s.ellipse(Vec2::new(0.0, -8.0), r, rgb(176, 104, 44));
    rect(
        &mut s,
        Vec2::new(-r.x, -8.0),
        Vec2::new(r.x, 0.0),
        12,
        1,
        |u, _, _| cyl(rgb(236, 190, 120), 1.0 - 2.0 * u, 0.1),
    );
    s.ellipse_with(Vec2::ZERO, r, |p| {
        mix(rgb(226, 156, 66), rgb(196, 120, 46), fbm(p * 0.06, 214))
    });
    s
}

/// A pat of butter melting on top of the stack.
pub fn butter_pat() -> Shape {
    let mut s = Shape::new();
    s.ellipse(
        Vec2::new(0.0, -3.0),
        Vec2::new(40.0, 16.0),
        rgba(255, 220, 110, 0.6),
    );
    s.rounded_rect(
        Vec2::new(0.0, 6.0),
        Vec2::new(44.0, 22.0),
        5.0,
        rgb(255, 240, 170),
        rgb(240, 210, 120),
    );
    s
}

// ---- baking --------------------------------------------------------------

pub const MIX_BOWL_RX: f32 = 300.0;

pub fn mixing_bowl_back() -> Shape {
    let mut s = Shape::new();
    bowl_back(&mut s, Vec2::ZERO, MIX_BOWL_RX);
    s
}

pub fn mixing_bowl_front() -> Shape {
    let mut s = Shape::new();
    bowl_front(&mut s, Vec2::ZERO, MIX_BOWL_RX);
    s
}

/// The ingredients for a batch of cookies.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ingredient {
    Flour,
    Sugar,
    Butter,
    Eggs,
    Milk,
    Chips,
}

impl Ingredient {
    pub const ALL: [Ingredient; 6] = [
        Ingredient::Flour,
        Ingredient::Sugar,
        Ingredient::Butter,
        Ingredient::Eggs,
        Ingredient::Milk,
        Ingredient::Chips,
    ];

    /// The ingredient as it's held out (about 150 across).
    pub fn art(self) -> Shape {
        let mut s = Shape::new();
        match self {
            Ingredient::Flour => {
                // A paper sack, folded over at the top.
                let sack = [
                    Vec2::new(-58.0, -80.0),
                    Vec2::new(58.0, -80.0),
                    Vec2::new(54.0, 60.0),
                    Vec2::new(-54.0, 60.0),
                ];
                patch(&mut s, sack, 10, 8, |u, _, p| {
                    let crease = noise(Vec2::new(p.x * 0.05, p.y * 0.02), 220);
                    cyl(
                        shade(rgb(236, 226, 206), 0.92 + 0.12 * crease),
                        1.0 - 2.0 * u,
                        0.0,
                    )
                });
                s.quad(
                    [
                        Vec2::new(-54.0, 60.0),
                        Vec2::new(54.0, 60.0),
                        Vec2::new(44.0, 82.0),
                        Vec2::new(-44.0, 82.0),
                    ],
                    [rgb(214, 202, 180); 4],
                );
                s.rounded_rect(
                    Vec2::new(0.0, -6.0),
                    Vec2::new(86.0, 44.0),
                    8.0,
                    rgb(70, 110, 190),
                    rgb(50, 84, 160),
                );
                for i in 0..3 {
                    let x = -18.0 + i as f32 * 18.0;
                    s.ellipse(Vec2::new(x, -6.0), Vec2::new(5.0, 12.0), rgb(250, 230, 150));
                }
                sheen(
                    &mut s,
                    Vec2::new(0.0, 96.0),
                    Vec2::new(60.0, 22.0),
                    Color::WHITE,
                    0.6,
                );
            }
            Ingredient::Sugar => {
                // A glass jar of sugar.
                art::sugar_jar(&mut s);
            }
            Ingredient::Butter => {
                shadow(&mut s, Vec2::new(6.0, -34.0), Vec2::new(80.0, 14.0), 0.4);
                let top = [
                    Vec2::new(-80.0, 0.0),
                    Vec2::new(60.0, 0.0),
                    Vec2::new(80.0, 30.0),
                    Vec2::new(-60.0, 30.0),
                ];
                let front = [
                    Vec2::new(-80.0, -34.0),
                    Vec2::new(60.0, -34.0),
                    Vec2::new(60.0, 0.0),
                    Vec2::new(-80.0, 0.0),
                ];
                let side = [
                    Vec2::new(60.0, -34.0),
                    Vec2::new(80.0, -4.0),
                    Vec2::new(80.0, 30.0),
                    Vec2::new(60.0, 0.0),
                ];
                patch(&mut s, front, 2, 2, |_, v, _| {
                    mix(rgb(240, 214, 120), rgb(252, 234, 160), v)
                });
                patch(&mut s, side, 2, 2, |_, _, _| rgb(226, 196, 104));
                patch(&mut s, top, 2, 2, |_, v, _| {
                    mix(rgb(255, 242, 180), rgb(255, 248, 206), v)
                });
                // Its paper, peeled back.
                s.quad(
                    [
                        Vec2::new(10.0, -34.0),
                        Vec2::new(60.0, -34.0),
                        Vec2::new(60.0, 0.0),
                        Vec2::new(10.0, 0.0),
                    ],
                    [rgb(250, 250, 246); 4],
                );
                s.line(
                    Vec2::new(20.0, -18.0),
                    Vec2::new(50.0, -18.0),
                    4.0,
                    rgb(200, 50, 50),
                );
            }
            Ingredient::Eggs => {
                for (c, r) in [
                    (Vec2::new(-34.0, -6.0), 1.0),
                    (Vec2::new(34.0, -2.0), 0.95),
                    (Vec2::new(0.0, 22.0), 0.9),
                ] {
                    shadow(
                        &mut s,
                        c + Vec2::new(6.0, -40.0 * r),
                        Vec2::new(36.0, 10.0) * r,
                        0.35,
                    );
                    blob(
                        &mut s,
                        c,
                        Vec2::new(34.0, 44.0) * r,
                        5,
                        32,
                        |a| 1.0 + 0.1 * a.sin(),
                        |p, rr, _| {
                            let k = ((p - c).dot(Vec2::new(-0.5, 0.85)) / (40.0 * r) * 0.5 + 0.5)
                                .clamp(0.0, 1.0);
                            mix(
                                mix(rgb(196, 150, 110), rgb(246, 222, 192), k),
                                rgb(180, 136, 96),
                                rr.powi(5) * 0.4,
                            )
                        },
                    );
                    sheen(
                        &mut s,
                        c + Vec2::new(-10.0, 16.0) * r,
                        Vec2::new(8.0, 12.0) * r,
                        Color::WHITE,
                        0.6,
                    );
                }
            }
            Ingredient::Milk => {
                // A glass bottle of milk with a blue cap.
                let body: Vec<Vec2> = [
                    (-40.0, -80.0),
                    (40.0, -80.0),
                    (42.0, 20.0),
                    (22.0, 50.0),
                    (18.0, 74.0),
                    (-18.0, 74.0),
                    (-22.0, 50.0),
                    (-42.0, 20.0),
                ]
                .iter()
                .map(|&(x, y)| Vec2::new(x, y))
                .collect();
                shadow(&mut s, Vec2::new(8.0, -82.0), Vec2::new(50.0, 12.0), 0.4);
                s.poly_with(&body, |p| {
                    cyl(
                        rgb(250, 250, 248),
                        (p.x / 42.0).clamp(-1.0, 1.0) * -1.0,
                        0.5,
                    )
                });
                s.rounded_rect(
                    Vec2::new(0.0, 80.0),
                    Vec2::new(42.0, 18.0),
                    5.0,
                    rgb(70, 130, 220),
                    rgb(40, 90, 180),
                );
                s.rounded_rect(
                    Vec2::new(0.0, -20.0),
                    Vec2::new(70.0, 40.0),
                    8.0,
                    rgb(90, 160, 230),
                    rgb(60, 120, 200),
                );
            }
            Ingredient::Chips => {
                let c = Vec2::ZERO;
                bowl_back(&mut s, c, 72.0);
                for i in 0..26u32 {
                    let a = rand(i, 230) * std::f32::consts::PI;
                    let r = rand(i, 231).sqrt();
                    let p = c + Vec2::new(a.cos() * 60.0 * r, a.sin() * 18.0 * r + 4.0);
                    s.poly(
                        &[
                            p + Vec2::new(-7.0, -4.0),
                            p + Vec2::new(7.0, -4.0),
                            p + Vec2::new(0.0, 8.0),
                        ],
                        rgb(70, 38, 22),
                    );
                    sheen(
                        &mut s,
                        p + Vec2::new(-2.0, 2.0),
                        Vec2::splat(2.5),
                        Color::WHITE,
                        0.5,
                    );
                }
                bowl_front(&mut s, c, 72.0);
            }
        }
        s
    }
}

/// What's in the mixing bowl as it's stirred: 0 the ingredients sitting
/// in it, 1 lumpy, 2 nearly smooth, 3 cookie dough.
pub fn batter(stage: u32) -> Shape {
    let mut s = Shape::new();
    let r = Vec2::new(MIX_BOWL_RX * 0.86, MIX_BOWL_RX * 0.26);
    let dough = rgb(232, 196, 140);
    match stage {
        0 => {
            disc(&mut s, Vec2::ZERO, r, 4, |p, _, _| {
                mix(rgb(244, 240, 232), rgb(226, 218, 204), fbm(p * 0.02, 240))
            });
            s.ball(
                Vec2::new(-90.0, 10.0),
                26.0,
                rgb(255, 200, 70),
                rgb(220, 130, 10),
            );
            s.ball(
                Vec2::new(-30.0, -14.0),
                24.0,
                rgb(255, 200, 70),
                rgb(220, 130, 10),
            );
            s.rounded_rect(
                Vec2::new(90.0, 4.0),
                Vec2::new(90.0, 40.0),
                6.0,
                rgb(255, 244, 180),
                rgb(236, 210, 120),
            );
            s.ellipse(
                Vec2::new(10.0, 30.0),
                Vec2::new(70.0, 16.0),
                rgb(250, 250, 248),
            );
        }
        1 | 2 => {
            let lumps = if stage == 1 { 0.5 } else { 0.2 };
            disc(&mut s, Vec2::ZERO, r, 5, |p, _, _| {
                let n = fbm(p * 0.03, 241 + stage);
                mix(
                    dough,
                    rgb(250, 244, 230),
                    (n - 0.5).max(0.0) * 2.0 * lumps * 2.0,
                )
            });
        }
        _ => {
            disc(&mut s, Vec2::ZERO, r, 5, |p, _, _| {
                shade(dough, 0.95 + 0.1 * fbm(p * 0.05, 244))
            });
            for i in 0..30u32 {
                let a = rand(i, 245) * std::f32::consts::TAU;
                let rr = 0.85 * rand(i, 246).sqrt();
                let p = Vec2::new(a.cos() * r.x, a.sin() * r.y) * rr;
                s.ellipse(p, Vec2::new(8.0, 5.0), rgb(74, 40, 22));
            }
        }
    }
    s
}

/// A wooden spoon, its bowl at the origin, the handle up and right.
pub fn spoon() -> Shape {
    let mut s = Shape::new();
    tube(
        &mut s,
        &[Vec2::new(10.0, 20.0), Vec2::new(150.0, 300.0)],
        6,
        |_| 18.0,
        |_, side| cyl(rgb(196, 150, 96), side, 0.2),
    );
    s.ellipse_with(Vec2::ZERO, Vec2::new(34.0, 22.0), |p| {
        mix(
            rgb(214, 170, 110),
            rgb(160, 116, 70),
            ((p.y + 22.0) / 44.0).clamp(0.0, 1.0),
        )
    });
    s
}

/// What an ingredient looks like once it's in the bowl (drawn at the
/// mixing bowl's own size, like [`batter`]; each shows as it goes in).
pub fn in_bowl(what: Ingredient) -> Shape {
    let mut s = Shape::new();
    match what {
        Ingredient::Flour => {
            blob(
                &mut s,
                Vec2::new(-60.0, 4.0),
                Vec2::new(130.0, 44.0),
                5,
                40,
                |a| 1.0 + 0.06 * (4.0 * a).sin(),
                |p, rr, _| {
                    let k = (1.0 - rr).powf(0.6);
                    shade(
                        mix(rgb(222, 218, 210), rgb(252, 250, 246), k),
                        0.97 + 0.05 * fbm(p * 0.04, 251),
                    )
                },
            );
        }
        Ingredient::Sugar => {
            blob(
                &mut s,
                Vec2::new(100.0, 16.0),
                Vec2::new(82.0, 28.0),
                4,
                32,
                |_| 1.0,
                |_, rr, _| mix(rgb(250, 250, 252), rgb(214, 214, 222), rr.powi(2)),
            );
            for i in 0..14u32 {
                let p = Vec2::new(100.0, 16.0)
                    + Vec2::new(rand(i, 252) - 0.5, rand(i, 253) - 0.5) * Vec2::new(120.0, 34.0);
                s.ellipse(p, Vec2::splat(1.6), Color::WHITE);
            }
        }
        Ingredient::Butter => {
            let c = Vec2::new(40.0, -18.0);
            let top = [
                c + Vec2::new(-40.0, 0.0),
                c + Vec2::new(30.0, 0.0),
                c + Vec2::new(40.0, 14.0),
                c + Vec2::new(-30.0, 14.0),
            ];
            let front = [
                c + Vec2::new(-40.0, -18.0),
                c + Vec2::new(30.0, -18.0),
                c + Vec2::new(30.0, 0.0),
                c + Vec2::new(-40.0, 0.0),
            ];
            patch(&mut s, front, 2, 2, |_, v, _| {
                mix(rgb(240, 214, 120), rgb(252, 234, 160), v)
            });
            patch(&mut s, top, 2, 2, |_, v, _| {
                mix(rgb(255, 242, 180), rgb(255, 248, 206), v)
            });
        }
        Ingredient::Eggs => {
            for (c, k) in [
                (Vec2::new(-40.0, -30.0), 1.0),
                (Vec2::new(36.0, -38.0), 0.9),
            ] {
                blob(
                    &mut s,
                    c,
                    Vec2::new(46.0, 16.0) * k,
                    3,
                    28,
                    |a| 1.0 + 0.12 * (3.0 * a + c.x).sin(),
                    |_, rr, _| Color::srgba(0.97, 0.96, 0.92, 0.85 - 0.3 * rr),
                );
                s.ball(
                    c + Vec2::new(2.0, 3.0),
                    14.0 * k,
                    rgb(255, 196, 60),
                    rgb(226, 128, 10),
                );
                sheen(
                    &mut s,
                    c + Vec2::new(-3.0, 8.0),
                    Vec2::splat(4.0),
                    Color::WHITE,
                    0.8,
                );
            }
        }
        Ingredient::Milk => {
            s.ellipse_with(Vec2::new(0.0, -10.0), Vec2::new(236.0, 66.0), |p| {
                Color::srgba(0.98, 0.98, 0.96, 0.55 + 0.2 * (p.y / -66.0).clamp(0.0, 1.0))
            });
        }
        Ingredient::Chips => {
            for i in 0..24u32 {
                let a = rand(i, 254) * std::f32::consts::TAU;
                let rr = 0.85 * rand(i, 255).sqrt();
                let p = Vec2::new(a.cos() * 230.0, a.sin() * 64.0) * rr;
                chip(&mut s, p, 1.0);
            }
        }
    }
    s
}

/// A chocolate chip (a little drop, lit).
fn chip(s: &mut Shape, p: Vec2, k: f32) {
    s.poly_with(
        &[
            p + Vec2::new(-8.0, -5.0) * k,
            p + Vec2::new(8.0, -5.0) * k,
            p + Vec2::new(1.5, 8.0) * k,
            p + Vec2::new(-1.5, 8.0) * k,
        ],
        |q| {
            mix(
                rgb(96, 56, 32),
                rgb(52, 26, 14),
                ((q.x - p.x) / (8.0 * k) * 0.5 + 0.5).clamp(0.0, 1.0),
            )
        },
    );
    sheen(
        s,
        p + Vec2::new(-2.0, 1.0) * k,
        Vec2::splat(2.5 * k),
        Color::WHITE,
        0.5,
    );
}

/// One chocolate chip, falling into the bowl.
pub fn falling_chip() -> Shape {
    let mut s = Shape::new();
    chip(&mut s, Vec2::ZERO, 1.2);
    s
}

/// A soft puff of flour in the air (scaled as it billows).
pub fn flour_puff() -> Shape {
    let mut s = Shape::new();
    for (c, r) in [
        (Vec2::ZERO, 1.0),
        (Vec2::new(-34.0, 14.0), 0.7),
        (Vec2::new(30.0, 20.0), 0.75),
    ] {
        sheen(
            &mut s,
            c,
            Vec2::new(70.0, 50.0) * r,
            rgb(252, 250, 246),
            0.55,
        );
    }
    s
}

/// An egg cracked in two: its halves (`right`: the right one), and the
/// yolk dropping out.
pub fn egg_half(right: bool) -> Shape {
    let mut s = Shape::new();
    let sign = if right { 1.0 } else { -1.0 };
    let pts: Vec<Vec2> = (0..=16)
        .map(|i| {
            let a = std::f32::consts::FRAC_PI_2 + sign * std::f32::consts::PI * i as f32 / 16.0;
            Vec2::new(a.cos() * 30.0, a.sin() * 40.0)
        })
        .chain([
            Vec2::new(sign * 8.0, -14.0),
            Vec2::new(-sign * 4.0, 0.0),
            Vec2::new(sign * 6.0, 14.0),
        ])
        .collect();
    s.poly_with(&pts, |p| {
        mix(
            rgb(246, 224, 196),
            rgb(200, 156, 116),
            ((p.x * sign) / 30.0).clamp(0.0, 1.0),
        )
    });
    s
}

pub fn yolk() -> Shape {
    let mut s = Shape::new();
    s.ellipse(
        Vec2::new(0.0, -2.0),
        Vec2::new(26.0, 12.0),
        Color::srgba(0.98, 0.96, 0.9, 0.7),
    );
    s.ball(Vec2::ZERO, 14.0, rgb(255, 200, 60), rgb(226, 128, 10));
    s
}

/// A cookie scoop held in the right hand: the grip at the origin, its
/// steel cup below ([`SCOOP_CUP`]). Mirrored for the left hand.
pub fn scoop(left_hand: bool) -> Shape {
    let mut s = Shape::new();
    let cup = SCOOP_CUP;
    tube(
        &mut s,
        &smooth(
            &[
                Vec2::new(4.0, 16.0),
                Vec2::new(-8.0, -40.0),
                cup + Vec2::new(10.0, 30.0),
            ],
            6,
        ),
        6,
        |t| 22.0 - 8.0 * t,
        |_, side| cyl(rgb(40, 40, 46), side, 0.35),
    );
    tube(
        &mut s,
        &[cup + Vec2::new(10.0, 32.0), cup + Vec2::new(4.0, 12.0)],
        4,
        |_| 10.0,
        |_, side| cyl(rgb(190, 194, 200), side, 0.7),
    );
    // The cup: a steel hemisphere, open at the top.
    let bowl: Vec<Vec2> = (0..=20)
        .map(|i| {
            let a = std::f32::consts::PI + std::f32::consts::PI * i as f32 / 20.0;
            cup + Vec2::new(a.cos() * 32.0, a.sin() * 30.0)
        })
        .collect();
    s.poly_with(&bowl, |p| {
        cyl(
            rgb(196, 200, 206),
            ((p.x - cup.x) / 32.0).clamp(-1.0, 1.0) * -1.0,
            0.8,
        )
    });
    s.ellipse_with(cup, Vec2::new(32.0, 10.0), |p| {
        mix(
            rgb(120, 124, 132),
            rgb(210, 214, 220),
            ((p.y - cup.y) / 10.0 * 0.5 + 0.5).clamp(0.0, 1.0),
        )
    });
    ring(&mut s, cup, Vec2::new(32.0, 10.0), 0.88, 1.0, 1, |_, a| {
        shade(rgb(220, 224, 230), 0.8 + 0.3 * a.sin().max(0.0))
    });
    if left_hand {
        s.transform(Vec2::ZERO, 0.0, Vec2::new(-1.0, 1.0));
    }
    s
}

/// The scoop's cup from the hand (right hand; x mirrored for the left).
pub const SCOOP_CUP: Vec2 = Vec2::new(-34.0, -112.0);

/// A cook's baking sheet: three by two spots, drawn round its middle.
pub const SHEET: [Vec2; 4] = [
    Vec2::new(-200.0, -82.0),
    Vec2::new(200.0, -82.0),
    Vec2::new(172.0, 82.0),
    Vec2::new(-172.0, 82.0),
];
pub const SHEET_SPOTS: usize = 6;

pub fn sheet() -> Shape {
    let mut s = Shape::new();
    let sh = SHEET.map(|p| p + Vec2::new(14.0, -16.0));
    s.poly(&sh, rgba(30, 20, 10, 0.28));
    let rim = dadtainment_sdk::grow(&SHEET, 12.0);
    s.poly_with(&rim, |p| {
        shade(rgb(200, 202, 206), 0.8 + 0.3 * ((p.y + 82.0) / 164.0))
    });
    patch(&mut s, SHEET, 14, 8, |u, v, p| {
        let k = (-((p.x + 100.0) / 200.0).powi(2)).exp();
        shade(
            mix(rgb(176, 180, 186), rgb(214, 218, 224), v * 0.6 + k * 0.4),
            0.95 + 0.05 * (u * 30.0).sin(),
        )
    });
    let paper = [
        at(&SHEET, 0.03, 0.05),
        at(&SHEET, 0.97, 0.05),
        at(&SHEET, 0.97, 0.95),
        at(&SHEET, 0.03, 0.95),
    ];
    patch(&mut s, paper, 8, 6, |_, v, p| {
        shade(
            rgb(246, 238, 220),
            0.94 + 0.06 * v + 0.03 * noise(p * 0.03, 250),
        )
    });
    // Faint circles where the dough goes.
    for i in 0..SHEET_SPOTS {
        let (c, k) = sheet_spot(i);
        ring(
            &mut s,
            c,
            Vec2::new(40.0, 40.0 * TILT) * k,
            0.9,
            1.0,
            1,
            |_, _| rgba(200, 180, 150, 0.45),
        );
    }
    s
}

/// The centre of a dough spot on the sheet, and its scale (the back row
/// a little smaller).
pub fn sheet_spot(i: usize) -> (Vec2, f32) {
    let (col, row) = (i % 3, i / 3);
    let u = 0.18 + 0.32 * col as f32;
    let v = if row == 0 { 0.28 } else { 0.74 };
    (at(&SHEET, u, v), 1.0 - 0.12 * v)
}

/// The recipe card along the top of a cook's station: the six things to
/// put in, in a row on a paper strip ([`recipe_at`]).
pub fn recipe_strip() -> Shape {
    let mut s = Shape::new();
    shadow(&mut s, Vec2::new(8.0, -10.0), Vec2::new(330.0, 70.0), 0.3);
    s.rounded_rect(
        Vec2::ZERO,
        Vec2::new(620.0, 104.0),
        12.0,
        rgb(255, 252, 240),
        rgb(240, 232, 214),
    );
    s.line(
        Vec2::new(-296.0, 38.0),
        Vec2::new(296.0, 38.0),
        1.5,
        Color::srgba(0.85, 0.3, 0.3, 0.4),
    );
    for (k, ing) in Ingredient::ALL.iter().enumerate() {
        let mut icon = ing.art();
        icon.transform(recipe_at(k), 0.0, Vec2::splat(0.42));
        s.extend(icon);
    }
    s
}

/// Where ingredient `k`'s picture is on the recipe strip.
pub fn recipe_at(k: usize) -> Vec2 {
    Vec2::new(-250.0 + 100.0 * k as f32, -4.0)
}

/// A green tick over a recipe picture: that one's in.
pub fn tick() -> Shape {
    let mut s = Shape::new();
    s.circle(Vec2::ZERO, 25.0, rgba(255, 255, 255, 0.9));
    s.circle(Vec2::ZERO, 21.0, rgb(60, 170, 80));
    s.capsule(
        Vec2::new(-10.0, 0.0),
        Vec2::new(-3.0, -8.0),
        6.0,
        Color::WHITE,
    );
    s.capsule(
        Vec2::new(-3.0, -8.0),
        Vec2::new(11.0, 9.0),
        6.0,
        Color::WHITE,
    );
    s
}

/// A ball of cookie dough (about 90 across).
pub fn dough_ball() -> Shape {
    let mut s = Shape::new();
    shadow(&mut s, Vec2::new(6.0, -26.0), Vec2::new(48.0, 14.0), 0.45);
    blob(
        &mut s,
        Vec2::ZERO,
        Vec2::new(46.0, 34.0),
        5,
        32,
        |a| 1.0 + 0.06 * (5.0 * a).sin(),
        |p, rr, _| {
            let k = ((p).dot(Vec2::new(-0.5, 0.85)) / 46.0 * 0.5 + 0.5).clamp(0.0, 1.0);
            mix(
                mix(rgb(200, 160, 100), rgb(246, 218, 168), k),
                rgb(190, 150, 96),
                rr.powi(4) * 0.5,
            )
        },
    );
    for i in 0..6u32 {
        let a = rand(i, 260) * std::f32::consts::TAU;
        let rr = 0.7 * rand(i, 261).sqrt();
        s.ellipse(
            Vec2::new(a.cos() * 46.0, a.sin() * 34.0) * rr,
            Vec2::new(6.0, 4.5),
            rgb(74, 40, 22),
        );
    }
    s
}

/// Dough and baked cookies for the oven window (`radii` from the spot).
pub fn oven_cookie(radii: Vec2, seed: u32, baked: bool) -> Shape {
    let mut s = Shape::new();
    cookie(
        &mut s,
        Vec2::ZERO,
        radii,
        seed,
        if baked { 0.55 } else { 0.0 },
    );
    s
}

// ---- grill ---------------------------------------------------------------

pub const PATTY_RADII: Vec2 = Vec2::new(100.0, 54.0);

pub fn patty_raw() -> Shape {
    let mut s = Shape::new();
    shadow(
        &mut s,
        Vec2::new(6.0, -PATTY_RADII.y * 0.5),
        PATTY_RADII * 1.05,
        0.5,
    );
    s.ellipse(
        Vec2::new(0.0, -PATTY_RADII.y * 0.25),
        PATTY_RADII,
        rgb(150, 60, 60),
    );
    blob(
        &mut s,
        Vec2::ZERO,
        PATTY_RADII,
        5,
        40,
        |a| 1.0 + 0.05 * (noise(Vec2::new(a * 2.0, 0.0), 270) - 0.5) * 2.0,
        |p, r, _| {
            let n = fbm(p * 0.1, 271);
            mix(
                shade(rgb(214, 110, 110), 0.85 + 0.3 * n),
                rgb(170, 70, 70),
                r.powi(3),
            )
        },
    );
    s
}

pub fn patty_cooked() -> Shape {
    let mut s = Shape::new();
    patty(&mut s, Vec2::ZERO, PATTY_RADII, 272, Vec2::new(1.0, 0.45));
    s
}

pub const CORN_LEN: f32 = 260.0;

/// A corn cob, `grilled` with char spots or fresh.
pub fn corn_cob(grilled: bool) -> Shape {
    let mut s = Shape::new();
    if grilled {
        corn(
            &mut s,
            Vec2::new(-CORN_LEN * 0.5, 0.0),
            Vec2::new(CORN_LEN * 0.5, 6.0),
            62.0,
            280,
        );
    } else {
        art::corn_fresh(
            &mut s,
            Vec2::new(-CORN_LEN * 0.5, 0.0),
            Vec2::new(CORN_LEN * 0.5, 6.0),
            62.0,
        );
    }
    s
}

/// A burger in a bun (what a cooked patty becomes on the plate).
pub fn burger() -> Shape {
    let mut s = Shape::new();
    shadow(&mut s, Vec2::new(6.0, -30.0), Vec2::new(70.0, 18.0), 0.4);
    s.ellipse(
        Vec2::new(0.0, -14.0),
        Vec2::new(60.0, 22.0),
        rgb(206, 140, 70),
    );
    s.ellipse(
        Vec2::new(0.0, -2.0),
        Vec2::new(64.0, 16.0),
        rgb(100, 56, 30),
    );
    s.ellipse(
        Vec2::new(-6.0, 6.0),
        Vec2::new(66.0, 12.0),
        rgb(90, 170, 60),
    );
    s.ellipse(Vec2::new(4.0, 10.0), Vec2::new(54.0, 9.0), rgb(220, 50, 40));
    disc(
        &mut s,
        Vec2::new(0.0, 22.0),
        Vec2::new(60.0, 30.0),
        4,
        |p, rr, _| {
            let k = ((p - Vec2::new(0.0, 22.0)).dot(Vec2::new(-0.5, 0.85)) / 60.0 * 0.5 + 0.5)
                .clamp(0.0, 1.0);
            mix(
                mix(rgb(176, 104, 40), rgb(238, 170, 90), k),
                rgb(150, 84, 30),
                rr.powi(4) * 0.5,
            )
        },
    );
    for i in 0..9u32 {
        let a = rand(i, 290) * std::f32::consts::PI;
        let rr = 0.7 * rand(i, 291).sqrt();
        s.ellipse(
            Vec2::new(0.0, 26.0) + Vec2::new(a.cos() * 60.0, a.sin() * 22.0) * rr,
            Vec2::new(3.5, 2.2),
            rgb(250, 240, 210),
        );
    }
    s
}

/// The browned edge showing round a patty as its underside sears (it
/// shows as the patty cooks: the cue that it's nearly ready to flip).
pub fn patty_sear() -> Shape {
    let mut s = Shape::new();
    ring(
        &mut s,
        Vec2::new(0.0, -2.0),
        PATTY_RADII,
        0.8,
        1.03,
        3,
        |t, a| {
            let n = noise(Vec2::new(a * 3.0, t), 273);
            mix(rgb(150, 80, 50), rgb(96, 52, 30), t).with_alpha((0.2 + 0.8 * t) * (0.8 + 0.2 * n))
        },
    );
    s
}

/// A corn cob on the grill: `level` 0 fresh, 1 and 2 part grilled, 3
/// golden with charred spots.
pub fn corn_level(level: u32) -> Shape {
    let mut s = Shape::new();
    if level == 0 {
        art::corn_fresh(
            &mut s,
            Vec2::new(-CORN_LEN * 0.5, 0.0),
            Vec2::new(CORN_LEN * 0.5, 6.0),
            62.0,
        );
    } else {
        art::corn_charred(
            &mut s,
            Vec2::new(-CORN_LEN * 0.5, 0.0),
            Vec2::new(CORN_LEN * 0.5, 6.0),
            62.0,
            280 + level,
            level as f32 / 3.0,
        );
    }
    s
}

/// A flare-up: flames leaping up round something just flipped (scaled up
/// and down as it flares).
pub fn flare() -> Shape {
    let mut s = Shape::new();
    sheen(
        &mut s,
        Vec2::new(0.0, 20.0),
        Vec2::new(150.0, 90.0),
        rgb(255, 150, 50),
        0.35,
    );
    for i in 0..9u32 {
        let x = -100.0 + 200.0 * (i as f32 + 0.5) / 9.0 + 14.0 * (rand(i, 300) - 0.5);
        let h = 70.0 + 70.0 * rand(i, 301) * (1.0 - (x / 120.0).powi(2));
        let base = Vec2::new(x, -10.0 + 10.0 * rand(i, 302));
        let tip = base + Vec2::new(10.0 * (rand(i, 303) - 0.5), h);
        let w = 16.0 + 8.0 * rand(i, 304);
        s.quad(
            [
                base - Vec2::new(w, 0.0),
                base + Vec2::new(w, 0.0),
                tip + Vec2::new(2.0, 0.0),
                tip - Vec2::new(2.0, 0.0),
            ],
            [
                rgba(255, 120, 20, 0.85),
                rgba(255, 120, 20, 0.85),
                rgba(255, 230, 120, 0.0),
                rgba(255, 230, 120, 0.0),
            ],
        );
        s.quad(
            [
                base - Vec2::new(w * 0.45, 0.0),
                base + Vec2::new(w * 0.45, 0.0),
                (base + tip) * 0.5,
                (base + tip) * 0.5,
            ],
            [
                rgba(255, 240, 170, 0.9),
                rgba(255, 240, 170, 0.9),
                rgba(255, 200, 80, 0.0),
                rgba(255, 200, 80, 0.0),
            ],
        );
    }
    s
}

/// A puff of grill smoke (rises and swells as it's moved).
pub fn smoke_puff() -> Shape {
    let mut s = Shape::new();
    for i in 0..4 {
        let t = i as f32 / 3.0;
        let p = Vec2::new(14.0 * (t * 4.0).sin(), t * 80.0);
        sheen(
            &mut s,
            p,
            Vec2::new(30.0 + 16.0 * t, 32.0 + 16.0 * t),
            rgb(226, 226, 230),
            0.18 * (1.0 - 0.5 * t),
        );
    }
    s
}

/// Kitchen tongs, held at the origin, their jaws below ([`TONGS_TIP`]).
pub fn tongs() -> Shape {
    let mut s = Shape::new();
    let tip = TONGS_TIP;
    for side in [-1.0, 1.0] {
        let arm = smooth(
            &[
                Vec2::new(side * 6.0, 26.0),
                Vec2::new(side * 14.0, -40.0),
                tip + Vec2::new(side * 12.0, 4.0),
            ],
            6,
        );
        tube(
            &mut s,
            &arm,
            4,
            |_| 11.0,
            |_, sd| cyl(rgb(196, 200, 206), sd * side, 0.85),
        );
        // Scalloped jaws.
        for k in 0..3 {
            s.ellipse(
                tip + Vec2::new(side * 12.0, -2.0 - k as f32 * 7.0),
                Vec2::new(7.0, 3.5),
                rgb(170, 174, 180),
            );
        }
    }
    s.ellipse(Vec2::new(0.0, 26.0), Vec2::new(12.0, 7.0), rgb(40, 40, 44));
    tube(
        &mut s,
        &[Vec2::new(-6.0, 18.0), Vec2::new(-14.0, -40.0)],
        4,
        |_| 15.0,
        |_, sd| cyl(rgb(40, 40, 44), sd, 0.3),
    );
    tube(
        &mut s,
        &[Vec2::new(6.0, 18.0), Vec2::new(14.0, -40.0)],
        4,
        |_| 15.0,
        |_, sd| cyl(rgb(40, 40, 44), sd, 0.3),
    );
    s
}

/// The tongs' jaws from the hand.
pub const TONGS_TIP: Vec2 = Vec2::new(0.0, -120.0);

/// A bun's bottom half, cut side up.
pub fn bun_bottom() -> Shape {
    let mut s = Shape::new();
    shadow(&mut s, Vec2::new(6.0, -16.0), Vec2::new(68.0, 20.0), 0.45);
    s.ellipse(
        Vec2::new(0.0, -10.0),
        Vec2::new(62.0, 24.0),
        rgb(186, 112, 46),
    );
    rect(
        &mut s,
        Vec2::new(-62.0, -10.0),
        Vec2::new(62.0, 0.0),
        10,
        1,
        |u, _, _| cyl(rgb(206, 132, 60), 1.0 - 2.0 * u, 0.1),
    );
    disc(&mut s, Vec2::ZERO, Vec2::new(62.0, 24.0), 4, |p, rr, _| {
        shade(
            mix(rgb(250, 232, 196), rgb(222, 180, 120), rr.powi(3)),
            0.95 + 0.08 * fbm(p * 0.1, 310),
        )
    });
    s
}

/// A bun's top: a golden dome with sesame seeds.
pub fn bun_top() -> Shape {
    let mut s = Shape::new();
    let c = Vec2::new(0.0, 8.0);
    let dome: Vec<Vec2> = (0..=24)
        .map(|i| {
            let a = std::f32::consts::PI * i as f32 / 24.0;
            c + Vec2::new(a.cos() * 64.0, a.sin() * 44.0)
        })
        .chain(
            [c + Vec2::new(-64.0, -10.0), c + Vec2::new(64.0, -10.0)]
                .into_iter()
                .rev(),
        )
        .collect();
    s.poly_with(&dome, |p| {
        let k = ((p - c).dot(Vec2::new(-0.5, 0.85)) / 60.0 * 0.5 + 0.5).clamp(0.0, 1.0);
        mix(rgb(170, 96, 36), rgb(240, 172, 92), k)
    });
    for i in 0..14u32 {
        let a = 0.2 + 2.7 * rand(i, 311);
        let rr = 0.25 + 0.6 * rand(i, 312);
        s.ellipse(
            c + Vec2::new(a.cos() * 60.0, a.sin() * 40.0) * rr,
            Vec2::new(3.6, 2.2),
            rgb(250, 240, 210),
        );
    }
    sheen(
        &mut s,
        c + Vec2::new(-18.0, 26.0),
        Vec2::new(26.0, 12.0),
        Color::WHITE,
        0.25,
    );
    s
}

/// A slice of cheese: flat and square (`melted`: draped over the patty,
/// its corners drooping).
pub fn cheese(melted: bool) -> Shape {
    let mut s = Shape::new();
    if melted {
        let pts: Vec<Vec2> = (0..32)
            .map(|i| {
                let a = i as f32 / 32.0 * std::f32::consts::TAU;
                let corner = (2.0 * a + 0.4).cos().abs().powi(4);
                Vec2::new(
                    a.cos() * 74.0,
                    a.sin() * 30.0 - corner * 18.0 * (1.0 - a.sin().max(0.0)),
                )
            })
            .collect();
        s.poly_with(&pts, |p| {
            mix(
                rgb(255, 206, 70),
                rgb(240, 160, 30),
                (-p.y / 40.0).clamp(0.0, 1.0),
            )
        });
        sheen(
            &mut s,
            Vec2::new(-20.0, 8.0),
            Vec2::new(30.0, 8.0),
            Color::WHITE,
            0.4,
        );
    } else {
        let sq = [
            Vec2::new(-56.0, -24.0),
            Vec2::new(56.0, -24.0),
            Vec2::new(46.0, 22.0),
            Vec2::new(-46.0, 22.0),
        ];
        s.quad(
            [
                sq[0] + Vec2::new(0.0, -5.0),
                sq[1] + Vec2::new(0.0, -5.0),
                sq[1],
                sq[0],
            ],
            [rgb(232, 164, 40); 4],
        );
        patch(&mut s, sq, 4, 2, |_, v, _| {
            mix(rgb(255, 196, 60), rgb(255, 214, 96), v)
        });
    }
    s
}

/// A crisp lettuce leaf, frilly at the edge.
pub fn lettuce() -> Shape {
    let mut s = Shape::new();
    blob(
        &mut s,
        Vec2::ZERO,
        Vec2::new(74.0, 26.0),
        4,
        48,
        |a| 1.0 + 0.1 * (11.0 * a).sin(),
        |p, rr, _| {
            let vein = (1.0 - (p.x / 6.0).abs()).max(0.0);
            mix(
                mix(rgb(170, 220, 100), rgb(80, 160, 50), rr.powf(0.7)),
                rgb(220, 240, 180),
                vein * 0.5,
            )
        },
    );
    s
}

/// A tomato slice for a burger.
pub fn burger_tomato() -> Shape {
    let mut s = Shape::new();
    tomato_slice(&mut s, Vec2::ZERO, Vec2::new(54.0, 22.0), 7);
    s
}

/// The bun's little board at the dressing table.
pub const BUN_BOARD: Vec2 = Vec2::new(180.0, 72.0);

/// A wooden board (the buns', the toppings').
pub fn board_small(size: Vec2) -> Shape {
    let mut s = Shape::new();
    let h = size * 0.5;
    let top = [
        Vec2::new(-h.x, -h.y),
        Vec2::new(h.x, -h.y),
        Vec2::new(h.x * 0.9, h.y),
        Vec2::new(-h.x * 0.9, h.y),
    ];
    shadow(
        &mut s,
        Vec2::new(10.0, -h.y - 8.0),
        Vec2::new(h.x * 1.05, 18.0),
        0.4,
    );
    s.quad(
        [
            top[0] + Vec2::new(0.0, -12.0),
            top[1] + Vec2::new(0.0, -12.0),
            top[1],
            top[0],
        ],
        [rgb(150, 100, 60); 4],
    );
    patch(&mut s, top, 14, 6, |u, v, p| {
        let grain = 0.5
            + 0.5
                * ((v * 30.0 + fbm(Vec2::new(u * 3.0, v * 6.0), 320) * 5.0)
                    * std::f32::consts::TAU)
                    .sin();
        lit(
            shade(rgb(214, 170, 116), 0.9 + 0.1 * grain),
            0.85 + 0.15 * v + 0.05 * noise(p * 0.01, 321),
        )
    });
    s
}

/// An oval platter (the raw patties and corn wait on it).
pub fn platter(rx: f32) -> Shape {
    let mut s = Shape::new();
    let r = Vec2::new(rx, rx * TILT);
    shadow(&mut s, Vec2::new(10.0, -12.0), r * 1.05, 0.4);
    disc(&mut s, Vec2::ZERO, r, 4, |_, rr, _| {
        mix(
            rgb(244, 246, 248),
            rgb(196, 204, 214),
            (rr - 0.7).max(0.0) * 3.0,
        )
    });
    ring(&mut s, Vec2::ZERO, r, 0.7, 0.74, 1, |_, _| {
        rgb(120, 150, 190)
    });
    s
}

/// A grilled cob, dressed: glistening with melted butter (pats melting
/// along it), and with `salt` a sprinkle of salt over it.
pub fn corn_dressed(salt: bool) -> Shape {
    let mut s = corn_level(3);
    let (a, b) = (
        Vec2::new(-CORN_LEN * 0.5, 0.0),
        Vec2::new(CORN_LEN * 0.5, 6.0),
    );
    // A golden butter gloss along its top, and soft pats melting.
    for k in 0..6 {
        let t = (k as f32 + 0.5) / 6.0;
        let p = a.lerp(b, t) + Vec2::new(0.0, 14.0);
        sheen(&mut s, p, Vec2::new(26.0, 10.0), rgb(255, 236, 140), 0.55);
    }
    for (t, w) in [(0.3, 1.0), (0.62, 0.85)] {
        let p = a.lerp(b, t) + Vec2::new(0.0, 22.0);
        s.ellipse(
            p + Vec2::new(0.0, -4.0),
            Vec2::new(26.0, 9.0) * w,
            rgba(255, 220, 110, 0.6),
        );
        s.rounded_rect(
            p,
            Vec2::new(30.0, 12.0) * w,
            3.0,
            rgb(255, 242, 176),
            rgb(244, 216, 120),
        );
    }
    sheen(
        &mut s,
        a.lerp(b, 0.45) + Vec2::new(0.0, 18.0),
        Vec2::new(90.0, 8.0),
        white(),
        0.5,
    );
    if salt {
        for i in 0..40u32 {
            let t = 0.06 + 0.88 * rand(i, 330);
            let p = a.lerp(b, t) + Vec2::new(0.0, -14.0 + 44.0 * rand(i, 331));
            s.ellipse(
                p,
                Vec2::splat(1.8 + 1.2 * rand(i, 332)),
                rgba(255, 255, 255, 0.95),
            );
        }
    }
    s
}

/// A butter dish with a block of butter on it.
pub fn butter_dish() -> Shape {
    let mut s = Shape::new();
    shadow(&mut s, Vec2::new(8.0, -16.0), Vec2::new(78.0, 20.0), 0.4);
    disc(&mut s, Vec2::ZERO, Vec2::new(74.0, 28.0), 3, |_, rr, _| {
        mix(
            rgb(250, 250, 252),
            rgb(206, 212, 222),
            (rr - 0.6).max(0.0) * 2.5,
        )
    });
    let c = Vec2::new(0.0, 8.0);
    let top = [
        c + Vec2::new(-40.0, 0.0),
        c + Vec2::new(32.0, 0.0),
        c + Vec2::new(42.0, 14.0),
        c + Vec2::new(-30.0, 14.0),
    ];
    let front = [
        c + Vec2::new(-40.0, -20.0),
        c + Vec2::new(32.0, -20.0),
        c + Vec2::new(32.0, 0.0),
        c + Vec2::new(-40.0, 0.0),
    ];
    patch(&mut s, front, 2, 2, |_, v, _| {
        mix(rgb(240, 214, 120), rgb(252, 234, 160), v)
    });
    patch(&mut s, top, 2, 2, |_, v, _| {
        mix(rgb(255, 242, 180), rgb(255, 248, 206), v)
    });
    s
}

/// A butter knife with a pat of butter on its blade: held at the handle
/// (the origin), the blade down and to the left ([`BUTTER_TIP`]).
pub fn butter_knife() -> Shape {
    let mut s = Shape::new();
    let tip = BUTTER_TIP;
    tube(
        &mut s,
        &[Vec2::new(6.0, 20.0), Vec2::new(-8.0, -36.0)],
        4,
        |_| 16.0,
        |_, side| cyl(rgb(60, 50, 44), side, 0.3),
    );
    tube(
        &mut s,
        &[Vec2::new(-8.0, -36.0), tip],
        4,
        |t| 12.0 + 4.0 * (1.0 - (2.0 * t - 1.0).abs()),
        |_, side| cyl(rgb(200, 204, 210), side, 0.8),
    );
    s.rounded_rect(
        tip + Vec2::new(4.0, 8.0),
        Vec2::new(30.0, 14.0),
        3.0,
        rgb(255, 242, 176),
        rgb(244, 216, 120),
    );
    s
}

/// The butter knife's blade from the hand.
pub const BUTTER_TIP: Vec2 = Vec2::new(-30.0, -100.0);

/// A salt shaker: frosted glass full of salt, a steel cap with holes (held
/// at its middle, the origin; the holes at [`SALT_HOLES`]).
pub fn salt_shaker() -> Shape {
    let mut s = Shape::new();
    shadow(&mut s, Vec2::new(6.0, -52.0), Vec2::new(30.0, 8.0), 0.35);
    let body = [
        Vec2::new(-24.0, -50.0),
        Vec2::new(24.0, -50.0),
        Vec2::new(28.0, 30.0),
        Vec2::new(-28.0, 30.0),
    ];
    patch(&mut s, body, 8, 4, |u, v, _| {
        let base = if v < 0.65 {
            rgb(246, 246, 248)
        } else {
            rgba(220, 230, 236, 0.5)
        };
        cyl(base, 1.0 - 2.0 * u, 0.6)
    });
    s.rounded_rect(
        Vec2::new(0.0, 40.0),
        Vec2::new(60.0, 22.0),
        8.0,
        rgb(214, 218, 224),
        rgb(150, 156, 164),
    );
    for k in 0..3 {
        s.ellipse(
            Vec2::new(-12.0 + 12.0 * k as f32, 46.0),
            Vec2::splat(2.6),
            rgb(60, 60, 64),
        );
    }
    s
}

/// Where the salt comes out (the shaker held upside down: turned half
/// round, these are below the hand).
pub const SALT_HOLES: Vec2 = Vec2::new(0.0, 50.0);

/// A few grains of salt falling.
pub fn salt_fall() -> Shape {
    let mut s = Shape::new();
    for i in 0..12u32 {
        let p = Vec2::new((rand(i, 333) - 0.5) * 30.0, -rand(i, 334) * 60.0);
        s.ellipse(p, Vec2::splat(2.2), rgba(255, 255, 255, 0.95));
    }
    s
}

/// A pale stamp of `s` (its solid parts, flat, for a dish still to make:
/// it fills in with the real one).
pub fn ghost(mut s: Shape) -> Shape {
    let c = rgb(214, 204, 186).to_linear_array();
    for col in &mut s.col {
        *col = if col[3] > 0.6 {
            [c[0], c[1], c[2], 0.85]
        } else {
            [0.0; 4]
        };
    }
    s
}

/// The paper strip over a cook's grill for their three burgers and three
/// corn (a line between the two).
pub fn progress_strip() -> Shape {
    let mut s = Shape::new();
    shadow(&mut s, Vec2::new(8.0, -10.0), Vec2::new(330.0, 66.0), 0.3);
    s.rounded_rect(
        Vec2::ZERO,
        Vec2::new(640.0, 110.0),
        14.0,
        rgb(255, 252, 240),
        rgb(240, 232, 214),
    );
    s.line(
        Vec2::new(0.0, -36.0),
        Vec2::new(0.0, 36.0),
        2.0,
        Color::srgba(0.6, 0.45, 0.3, 0.4),
    );
    s
}

// ---- the end -------------------------------------------------------------

/// The family table, laid: a wooden top in perspective under a warm lamp.
pub fn table() -> Shape {
    let mut s = Shape::new();
    rect(
        &mut s,
        Vec2::new(-1300.0, -560.0),
        Vec2::new(1300.0, 560.0),
        8,
        10,
        |_, v, p| {
            let lamp = (-(p - Vec2::new(0.0, 300.0)).length_squared() / (900.0 * 900.0)).exp();
            mix(rgb(60, 40, 34), rgb(240, 200, 150), 0.25 + 0.5 * lamp * v)
        },
    );
    let top = [
        Vec2::new(-1300.0, -560.0),
        Vec2::new(1300.0, -560.0),
        Vec2::new(900.0, 40.0),
        Vec2::new(-900.0, 40.0),
    ];
    patch(&mut s, top, 40, 60, |u, v, p| {
        let plank = (u * 9.0) as u32;
        let grain = fbm(Vec2::new(u * 9.0 * 3.0, v * 30.0), 300 + plank);
        let tone = mix(rgb(170, 112, 70), rgb(140, 86, 52), rand(plank, 301));
        let lamp = (-(p - Vec2::new(0.0, -200.0)).length_squared() / (900.0 * 900.0)).exp();
        lit(shade(tone, 0.85 + 0.2 * grain), 0.7 + 0.45 * lamp)
    });
    // A gingham runner down the middle: each check its own flat square.
    let (cols, rows) = (6, 12);
    for j in 0..rows {
        for i in 0..cols {
            let (u0, u1) = (
                0.38 + 0.24 * i as f32 / cols as f32,
                0.38 + 0.24 * (i + 1) as f32 / cols as f32,
            );
            let (v0, v1) = (j as f32 / rows as f32, (j + 1) as f32 / rows as f32);
            let c = match (i % 2, j % 2) {
                (0, 0) => rgb(206, 52, 52),
                (1, 1) => rgb(250, 246, 240),
                _ => rgb(232, 150, 146),
            };
            s.quad(
                [
                    at(&top, u0, v0),
                    at(&top, u1, v0),
                    at(&top, u1, v1),
                    at(&top, u0, v1),
                ],
                [c; 4],
            );
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finite(s: &Shape) -> bool {
        s.pos.iter().all(|p| p[0].is_finite() && p[1].is_finite())
            && s.col.iter().all(|c| c.iter().all(|x| x.is_finite()))
    }

    #[test]
    fn pieces_are_finite() {
        let mut all = vec![
            chopping_knife(),
            salad_bowl_back(),
            salad_bowl_front(),
            salad_heap(),
            salad_card(),
            plate(160.0),
            stacked_pancake(),
            butter_pat(),
        ];
        all.extend([progress_strip(), ghost(burger()), ghost(corn_level(3))]);
        all.extend([
            corn_dressed(false),
            corn_dressed(true),
            butter_dish(),
            butter_knife(),
            salt_shaker(),
            salt_fall(),
        ]);
        all.extend([
            cake_batter(),
            cake_set_edge(),
            cake_bubble(),
            cake_popped(),
            cake_golden(),
            steam_wisp(),
        ]);
        all.extend([
            jug(false),
            jug(true),
            jug_shadow(),
            batter_stream(),
            spatula(false),
            spatula(true),
            crock_back(),
            crock_front(),
        ]);
        all.extend([
            mixing_bowl_back(),
            mixing_bowl_front(),
            spoon(),
            sheet(),
            dough_ball(),
            oven_cookie(Vec2::new(40.0, 16.0), 1, true),
        ]);
        all.extend([
            falling_chip(),
            flour_puff(),
            egg_half(false),
            egg_half(true),
            yolk(),
            scoop(false),
            scoop(true),
            recipe_strip(),
            tick(),
        ]);
        all.extend([
            patty_raw(),
            patty_cooked(),
            patty_sear(),
            corn_cob(true),
            corn_cob(false),
            burger(),
            table(),
            flare(),
            smoke_puff(),
            tongs(),
        ]);
        all.extend([
            bun_bottom(),
            bun_top(),
            cheese(false),
            cheese(true),
            lettuce(),
            burger_tomato(),
            board_small(Vec2::new(200.0, 80.0)),
            platter(120.0),
        ]);
        for level in 0..4 {
            all.push(corn_level(level));
        }
        for v in Veg::ALL {
            all.push(v.whole());
            all.push(v.slice(1));
        }
        for i in Ingredient::ALL {
            all.push(i.art());
            all.push(in_bowl(i));
        }
        for k in 0..4 {
            all.push(batter(k));
        }
        for s in &all {
            assert!(finite(s));
        }
    }
}
