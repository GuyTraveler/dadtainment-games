//! The kitchen's art: a sunny home kitchen (subway tile, marble counter,
//! sage cabinets) and four stations drawn close up: the cutting board with
//! fresh produce, the oven, the stovetop and a backyard grill.
//!
//! The look is realistic rather than cartoon: no ink outlines, light from
//! the window at the upper left, soft contact shadows, specular highlights
//! and surface texture (grain, veins, brushing, char) baked per vertex.

use dadtainment_sdk::{Color, Shape, Vec2, mix, shade};

use crate::paint::*;

/// Wide enough for ultra-wide windows; the camera shows 1080 high.
pub const HALF_W: f32 = 1300.0;
const TOP: f32 = 560.0;
const BOTTOM: f32 = -560.0;

fn white() -> Color {
    Color::WHITE
}

// ---- the kitchen set -------------------------------------------------------

/// Light falling on the back wall: the window's spill to the upper left,
/// dimmer towards the corners.
fn wall_light(p: Vec2) -> f32 {
    let window = Vec2::new(-760.0, 330.0);
    let spill = (-(p - window).length_squared() / (900.0 * 900.0)).exp();
    let vignette = 1.0 - 0.18 * ((p.x / HALF_W).powi(2) + ((p.y - 200.0) / 500.0).powi(2)).min(1.0);
    (0.86 + 0.22 * spill) * vignette
}

/// The back wall: glazed white subway tile on grey grout, a window on the
/// left and a floating shelf on the right, from `floor` (the counter's back
/// edge) up.
fn wall(s: &mut Shape, floor: f32) {
    let grout = rgb(188, 182, 172);
    rect(
        s,
        Vec2::new(-HALF_W, floor),
        Vec2::new(HALF_W, TOP),
        26,
        10,
        |_, _, p| lit(grout, wall_light(p)),
    );
    let (tw, th, gap) = (132.0, 66.0, 5.0);
    let mut row = 0;
    let mut y = floor;
    while y < TOP {
        let offset = if row % 2 == 0 { 0.0 } else { tw * 0.5 };
        let mut x = -HALF_W - offset;
        let mut col = 0u32;
        while x < HALF_W {
            let c = Vec2::new(x + tw * 0.5, y + th * 0.5);
            let vary = 0.97 + 0.05 * rand(col * 31 + row as u32 * 7, 3);
            let base = shade(rgb(240, 236, 228), vary);
            let pts = Shape::rounded_rect_points(c, Vec2::new(tw - gap, th - gap), 7.0);
            // Glaze: a soft bevel lit from above, a little darker at the
            // bottom edge, and the window's light across the face.
            s.poly_with(&pts, |p| {
                let t = ((p.y - c.y) / (th * 0.5)).clamp(-1.0, 1.0);
                lit(base, wall_light(p) * (0.97 + 0.06 * t))
            });
            x += tw;
            col += 1;
        }
        y += th;
        row += 1;
    }
    window(s);
    shelf(s);
}

fn window(s: &mut Shape) {
    let (min, max) = (Vec2::new(-1000.0, 190.0), Vec2::new(-540.0, 540.0));
    // Recess shadow, then the painted frame.
    shadow(s, Vec2::new(-760.0, 345.0), Vec2::new(300.0, 230.0), 0.25);
    let frame = rgb(246, 244, 239);
    s.rounded_rect(
        (min + max) * 0.5,
        max - min + Vec2::splat(44.0),
        6.0,
        frame,
        shade(frame, 0.86),
    );
    // Daylight: a pale sky over a soft green garden.
    rect(s, min, max, 12, 16, |_, v, p| {
        let sky = mix(rgb(236, 244, 250), rgb(150, 196, 236), v);
        let trees = fbm(p * 0.012, 41);
        let ground = (0.38 + 0.12 * trees - v).clamp(0.0, 0.12) / 0.12;
        mix(
            sky,
            mix(rgb(120, 170, 96), rgb(70, 120, 60), trees),
            ground * 0.85,
        )
    });
    // Mullions and a sill.
    let bar = rgb(244, 242, 236);
    s.line(Vec2::new(min.x, 365.0), Vec2::new(max.x, 365.0), 16.0, bar);
    s.line(
        Vec2::new(-770.0, min.y),
        Vec2::new(-770.0, max.y),
        16.0,
        bar,
    );
    s.rounded_rect(
        Vec2::new(-770.0, 168.0),
        Vec2::new(560.0, 26.0),
        5.0,
        rgb(250, 249, 245),
        rgb(210, 206, 198),
    );
    shadow(s, Vec2::new(-770.0, 150.0), Vec2::new(300.0, 14.0), 0.3);
    // Glass: a faint reflection streak.
    s.quad(
        [
            Vec2::new(-960.0, 200.0),
            Vec2::new(-900.0, 200.0),
            Vec2::new(-800.0, 360.0),
            Vec2::new(-860.0, 360.0),
        ],
        [
            white().with_alpha(0.0),
            white().with_alpha(0.18),
            white().with_alpha(0.18),
            white().with_alpha(0.0),
        ],
    );
    // A small basil pot on the sill.
    pot_plant(s, Vec2::new(-640.0, 182.0), 0.8);
}

fn shelf(s: &mut Shape) {
    let (x0, x1, y) = (480.0, 1080.0, 300.0);
    shadow(s, Vec2::new(785.0, y - 26.0), Vec2::new(330.0, 30.0), 0.35);
    let oak = rgb(196, 150, 104);
    rect(
        s,
        Vec2::new(x0, y - 24.0),
        Vec2::new(x1, y),
        30,
        4,
        |_, v, p| {
            let grain = 0.92 + 0.1 * noise(Vec2::new(p.x * 0.02, p.y * 0.6), 5);
            lit(oak, grain * (0.78 + 0.25 * v))
        },
    );
    s.quad(
        [
            Vec2::new(x0, y),
            Vec2::new(x1, y),
            Vec2::new(x1 - 12.0, y + 10.0),
            Vec2::new(x0 + 12.0, y + 10.0),
        ],
        [shade(oak, 1.15); 4],
    );
    jar(
        s,
        Vec2::new(560.0, y + 10.0),
        Vec2::new(90.0, 150.0),
        rgb(242, 196, 80),
        1,
    );
    jar(
        s,
        Vec2::new(690.0, y + 10.0),
        Vec2::new(80.0, 120.0),
        rgb(150, 70, 40),
        2,
    );
    jar(
        s,
        Vec2::new(810.0, y + 10.0),
        Vec2::new(70.0, 104.0),
        rgb(236, 230, 214),
        3,
    );
    pot_plant(s, Vec2::new(960.0, y + 10.0), 1.0);
}

/// A glass storage jar with a wooden lid, filled (pasta, beans, rice).
fn jar(s: &mut Shape, base: Vec2, size: Vec2, fill: Color, seed: u32) {
    let (l, r) = (base.x - size.x * 0.5, base.x + size.x * 0.5);
    let top = base.y + size.y;
    let level = base.y + size.y * 0.72;
    rect(
        s,
        Vec2::new(l + 4.0, base.y + 4.0),
        Vec2::new(r - 4.0, level),
        12,
        10,
        |u, _, p| {
            let grain = fbm(p * 0.09, seed);
            cyl(shade(fill, 0.7 + 0.5 * grain), 1.0 - 2.0 * u, 0.0)
        },
    );
    // The glass: a faint body, bright edges and a streak.
    rect(
        s,
        Vec2::new(l, base.y),
        Vec2::new(r, top - 12.0),
        10,
        1,
        |u, _, _| {
            let edge = ((u - 0.5).abs() * 2.0).powi(6);
            Color::srgba(0.85, 0.92, 0.95, 0.12 + 0.45 * edge)
        },
    );
    s.line(
        Vec2::new(l + size.x * 0.25, base.y + 14.0),
        Vec2::new(l + size.x * 0.25, top - 26.0),
        6.0,
        white().with_alpha(0.45),
    );
    s.rounded_rect(
        Vec2::new(base.x, top - 6.0),
        Vec2::new(size.x + 6.0, 22.0),
        5.0,
        rgb(184, 140, 96),
        rgb(140, 100, 64),
    );
}

/// Terracotta pot with a bushy basil plant.
fn pot_plant(s: &mut Shape, base: Vec2, k: f32) {
    let (w, h) = (90.0 * k, 80.0 * k);
    let pot = [
        base + Vec2::new(-w * 0.4, 0.0),
        base + Vec2::new(w * 0.4, 0.0),
        base + Vec2::new(w * 0.5, h),
        base + Vec2::new(-w * 0.5, h),
    ];
    patch(s, pot, 10, 2, |u, _, _| {
        cyl(rgb(196, 104, 64), 1.0 - 2.0 * u, 0.1)
    });
    s.rounded_rect(
        base + Vec2::new(0.0, h),
        Vec2::new(w * 1.1, 18.0 * k),
        4.0,
        rgb(214, 124, 80),
        rgb(170, 90, 56),
    );
    for i in 0..22u32 {
        let a = 0.3 + 2.5 * rand(i, 77);
        let d = (25.0 + 45.0 * rand(i, 78)) * k;
        let c = base + Vec2::new(0.0, h + 30.0 * k) + Vec2::from_angle(a) * d;
        let light = 0.75 + 0.4 * ((a - 1.0).cos() * 0.5 + 0.5);
        let leaf = shade(rgb(70, 140, 50), light);
        s.ellipse_with(c, Vec2::new(22.0 * k, 13.0 * k), |p| {
            mix(
                shade(leaf, 1.25),
                shade(leaf, 0.75),
                ((p.y - c.y) / (13.0 * k) * -0.5 + 0.5).clamp(0.0, 1.0),
            )
        });
    }
}

/// Marble colour on the counter at surface point `q` (pixels, flattened).
fn marble(q: Vec2) -> Color {
    let n = fbm(q * 0.0032, 11);
    let vein = 1.0 - ((q.x * 0.0022 + q.y * 0.004 + n * 7.0) * 2.4).sin().abs();
    let fine = 1.0
        - ((q.x * 0.004 - q.y * 0.006 + fbm(q * 0.006, 12) * 9.0) * 3.1)
            .sin()
            .abs();
    let c = mix(rgb(240, 238, 234), rgb(226, 224, 222), fbm(q * 0.01, 13));
    let c = mix(c, rgb(150, 150, 158), vein.powi(22) * 0.55);
    mix(c, rgb(176, 176, 184), fine.powi(40) * 0.4)
}

/// The counter: a marble top from `back` (y of its far edge) to `front`, a
/// rounded front edge and sage shaker cabinets below.
fn counter(s: &mut Shape, back: f32, front: f32) {
    let depth = (back - front).max(1.0);
    let corners = [
        Vec2::new(-HALF_W - 60.0, front),
        Vec2::new(HALF_W + 60.0, front),
        Vec2::new(HALF_W, back),
        Vec2::new(-HALF_W, back),
    ];
    patch(
        s,
        corners,
        150,
        (depth / 9.0).clamp(4.0, 48.0) as usize,
        |u, v, p| {
            // Flattened surface coordinates: depth is foreshortened ~2.4x.
            let q = Vec2::new(u * 2700.0, v * depth * 2.4);
            let window = (-((p.x + 700.0) / 900.0).powi(2)).exp() * (0.6 + 0.4 * v);
            lit(marble(q), 0.86 + 0.14 * v + 0.12 * window)
        },
    );
    // The window's reflection on the polished top.
    sheen(
        s,
        Vec2::new(-720.0, back - depth * 0.3),
        Vec2::new(260.0, depth * 0.22),
        white(),
        0.22,
    );
    // Rounded front edge.
    rect(
        s,
        Vec2::new(-HALF_W - 60.0, front - 30.0),
        Vec2::new(HALF_W + 60.0, front),
        60,
        4,
        |u, v, _| {
            let q = Vec2::new(u * 2700.0, -v * 60.0);
            lit(marble(q), 0.62 + 0.42 * v.powf(0.6))
        },
    );
    cabinets(s, front - 30.0);
}

fn cabinets(s: &mut Shape, top: f32) {
    if top <= BOTTOM {
        return;
    }
    let sage = rgb(150, 170, 146);
    // Shadow under the counter's overhang, then the doors.
    rect(
        s,
        Vec2::new(-HALF_W - 60.0, BOTTOM),
        Vec2::new(HALF_W + 60.0, top),
        26,
        6,
        |_, v, p| {
            let under = (v * 8.0 - 7.0).clamp(0.0, 1.0);
            lit(
                sage,
                (0.78 + 0.1 * (-(p.x + 600.0).abs() / 1400.0).exp()) * (1.0 - 0.45 * under),
            )
        },
    );
    let door_w = 420.0;
    let mut x = -HALF_W - 40.0;
    let toe = BOTTOM + 40.0;
    while x < HALF_W + 60.0 {
        let (l, r) = (x + 8.0, x + door_w - 8.0);
        let (b, t) = (toe + 6.0, top - 16.0);
        if t - b > 40.0 {
            // Shaker door: a raised frame round a recessed panel.
            s.rounded_rect(
                Vec2::new((l + r) * 0.5, (b + t) * 0.5),
                Vec2::new(r - l, t - b),
                4.0,
                shade(sage, 0.98),
                shade(sage, 0.8),
            );
            let inset = 42.0f32.min((t - b) * 0.25);
            let (il, ir, ib, it) = (l + inset, r - inset, b + inset, t - inset);
            if it - ib > 10.0 {
                s.line(Vec2::new(il, it), Vec2::new(ir, it), 6.0, shade(sage, 0.62));
                s.line(Vec2::new(il, ib), Vec2::new(ir, ib), 5.0, shade(sage, 1.12));
                rect(
                    s,
                    Vec2::new(il, ib),
                    Vec2::new(ir, it - 3.0),
                    2,
                    4,
                    |_, v, _| shade(sage, 0.84 + 0.08 * v),
                );
            }
            // Brass knob, near the top inside corner.
            let knob = Vec2::new(
                if ((x + HALF_W) / door_w) as i32 % 2 == 0 {
                    r - 30.0
                } else {
                    l + 30.0
                },
                t - 30.0f32.min((t - b) * 0.4),
            );
            shadow(s, knob + Vec2::new(4.0, -6.0), Vec2::splat(15.0), 0.4);
            s.ball(knob, 11.0, rgb(250, 220, 140), rgb(150, 104, 40));
            sheen(
                s,
                knob + Vec2::new(-3.0, 4.0),
                Vec2::splat(4.0),
                white(),
                0.9,
            );
        }
        x += door_w;
    }
    // Toe kick.
    rect(
        s,
        Vec2::new(-HALF_W - 60.0, BOTTOM),
        Vec2::new(HALF_W + 60.0, toe),
        2,
        2,
        |_, v, _| shade(sage, 0.35 + 0.2 * v),
    );
}

/// The kitchen as seen from a station: wall, window, shelf and counter, its
/// top running from `back` to `front` (a lower view shows more counter).
pub fn kitchen(back: f32, front: f32) -> Shape {
    let mut s = Shape::new();
    wall(&mut s, back);
    counter(&mut s, back, front);
    s
}

// ---- the cutting board -----------------------------------------------------

pub const BOARD: [Vec2; 4] = [
    Vec2::new(-650.0, -380.0),
    Vec2::new(650.0, -380.0),
    Vec2::new(570.0, -30.0),
    Vec2::new(-570.0, -30.0),
];

/// An edge-grain maple board: glued strips running left to right, grain
/// that wanders along each strip, a juice groove, worn knife marks and an
/// oiled sheen.
pub fn board() -> Shape {
    let mut s = Shape::new();
    let thick = 36.0;
    // Contact shadow on the counter.
    let mut sh = BOARD.map(|p| p + Vec2::new(18.0, -24.0));
    sh[0].x -= 10.0;
    s.poly(&grow(&sh, 18.0), Color::srgba(0.1, 0.07, 0.05, 0.18));
    s.poly(&sh, Color::srgba(0.1, 0.07, 0.05, 0.28));
    // Front face (the strips' ends show as darker bands).
    let maple = rgb(224, 180, 124);
    let front = [
        BOARD[0] + Vec2::new(0.0, -thick),
        BOARD[1] + Vec2::new(0.0, -thick),
        BOARD[1],
        BOARD[0],
    ];
    patch(&mut s, front, 60, 3, |u, v, _| {
        let strip = (u * 26.0) as u32;
        lit(
            mix(maple, rgb(190, 140, 86), rand(strip, 21)),
            0.66 + 0.12 * v,
        )
    });
    // The top.
    patch(&mut s, BOARD, 46, 110, |u, v, p| {
        let strips = 11.0;
        let strip = (v * strips) as u32;
        let tone = mix(maple, rgb(200, 150, 92), rand(strip, 22) * 0.8);
        let flow = fbm(Vec2::new(u * 3.0, v * strips * 1.6), 23 + strip);
        let grain = 0.5 + 0.5 * ((v * strips * 9.0 + flow * 5.0) * std::f32::consts::TAU).sin();
        let mut c = shade(tone, 0.9 + 0.1 * grain);
        // Knife-worn middle, lighter; edges a touch darker (oil).
        let mid = (-((u - 0.5).powi(2) / 0.06) - ((v - 0.45).powi(2) / 0.08)).exp();
        c = mix(c, rgb(238, 206, 160), mid * 0.25);
        let edge = (u.min(1.0 - u).min(v * 0.5).min(1.0 - v) * 14.0).min(1.0);
        let window = (-((p.x + 500.0) / 700.0).powi(2)).exp();
        lit(c, (0.8 + 0.12 * v + 0.12 * window) * (0.88 + 0.12 * edge))
    });
    // Juice groove: a channel round the edge, shadowed on its far wall.
    let groove: Vec<Vec2> = {
        let (a, b) = (0.045, 0.075);
        let pts = [(a, b), (1.0 - a, b), (1.0 - a, 1.0 - b), (a, 1.0 - b)];
        let mut out = Vec::new();
        for k in 0..4 {
            let (u0, v0) = pts[k];
            let (u1, v1) = pts[(k + 1) % 4];
            for i in 0..12 {
                let t = i as f32 / 12.0;
                out.push(at(&BOARD, u0 + (u1 - u0) * t, v0 + (v1 - v0) * t));
            }
        }
        out.push(out[0]);
        out
    };
    soft_line(
        &mut s,
        &groove,
        7.0,
        4.0,
        Color::srgba(0.35, 0.2, 0.08, 0.45),
    );
    let lit_wall: Vec<Vec2> = groove.iter().map(|p| *p + Vec2::new(0.0, -5.0)).collect();
    soft_line(
        &mut s,
        &lit_wall,
        3.0,
        2.0,
        Color::srgba(1.0, 0.92, 0.78, 0.35),
    );
    // Knife marks.
    for i in 0..26u32 {
        let c = at(&BOARD, 0.25 + 0.5 * rand(i, 30), 0.2 + 0.55 * rand(i, 31));
        let d = Vec2::from_angle(-0.3 + 0.6 * rand(i, 32)) * (18.0 + 40.0 * rand(i, 33));
        soft_line(
            &mut s,
            &[c - d, c + d],
            1.4,
            1.2,
            Color::srgba(0.4, 0.25, 0.12, 0.22),
        );
    }
    // Oiled sheen from the window.
    sheen(
        &mut s,
        at(&BOARD, 0.28, 0.7),
        Vec2::new(300.0, 90.0),
        rgb(255, 246, 228),
        0.18,
    );
    s
}

// ---- produce ---------------------------------------------------------------

/// A ripe tomato, sitting at `c`, radius `r`: glossy, lobed, with its green
/// calyx on top.
pub fn tomato(s: &mut Shape, c: Vec2, r: f32) {
    shadow(
        s,
        c + Vec2::new(r * 0.2, -r * 0.82),
        Vec2::new(r * 1.15, r * 0.34),
        0.5,
    );
    let light = c + Vec2::new(-0.38 * r, 0.42 * r);
    blob(
        s,
        c,
        Vec2::new(r, r * 0.92),
        9,
        60,
        |a| 1.0 + 0.03 * (5.0 * a).cos(),
        |p, rr, a| {
            let d = (p.distance(light) / (1.75 * r)).clamp(0.0, 1.0);
            let base = mix(rgb(240, 70, 44), rgb(112, 10, 8), d.powf(1.15));
            // Lobes: faint vertical creases.
            let crease = 1.0 - 0.08 * ((5.0 * a).cos() * 0.5 + 0.5) * rr;
            // Bounce light from the board along the bottom rim.
            let bounce = ((rr - 0.75) / 0.25).clamp(0.0, 1.0) * (-a.sin()).max(0.0);
            mix(shade(base, crease), rgb(220, 120, 70), bounce * 0.3)
        },
    );
    sheen(
        s,
        c + Vec2::new(-0.34 * r, 0.4 * r),
        Vec2::new(0.26 * r, 0.17 * r),
        white(),
        0.7,
    );
    sheen(
        s,
        c + Vec2::new(-0.3 * r, 0.44 * r),
        Vec2::new(0.07 * r, 0.05 * r),
        white(),
        1.0,
    );
    sheen(
        s,
        c + Vec2::new(0.45 * r, -0.3 * r),
        Vec2::new(0.2 * r, 0.25 * r),
        rgb(255, 160, 120),
        0.18,
    );
    // Calyx: five slender sepals and a stub of stem.
    let top = c + Vec2::new(0.05 * r, 0.5 * r);
    for k in 0..5 {
        let a = 0.4 + k as f32 * std::f32::consts::TAU / 5.0;
        let dir = Vec2::new(a.cos(), a.sin() * 0.55);
        let tip = top + dir * r * (0.42 + 0.06 * (k as f32 * 1.7).sin());
        let mid = (top + tip) * 0.5 + dir.perp() * r * 0.05;
        tube(
            s,
            &smooth(&[top, mid, tip], 5),
            2,
            |t| r * 0.11 * (1.0 - t).powf(0.7),
            |_, side| shade(rgb(84, 140, 52), 0.9 + 0.25 * side),
        );
    }
    s.ball(
        top + Vec2::new(0.0, 0.03 * r),
        r * 0.07,
        rgb(120, 160, 70),
        rgb(50, 90, 30),
    );
}

/// A tomato slice lying flat: skin rim, flesh, gel pockets with seeds.
pub fn tomato_slice(s: &mut Shape, c: Vec2, radii: Vec2, seed: u32) {
    shadow(s, c + Vec2::new(6.0, -8.0), radii * 1.1, 0.4);
    s.ellipse(c + Vec2::new(0.0, -6.0), radii, rgb(150, 20, 12));
    disc(s, c, radii, 4, |_, r, _| {
        mix(
            rgb(244, 96, 76),
            rgb(214, 40, 28),
            ((r - 0.86) / 0.14).clamp(0.0, 1.0),
        )
    });
    for k in 0..4 {
        let a = 0.6 + k as f32 * std::f32::consts::FRAC_PI_2;
        let pc = c + Vec2::new(a.cos() * radii.x, a.sin() * radii.y) * 0.5;
        let pr = radii * 0.26;
        blob(
            s,
            pc,
            pr,
            3,
            24,
            |b| 1.0 + 0.15 * (2.0 * (b - a)).cos(),
            |_, r, _| mix(rgba(255, 176, 104, 1.0), rgb(250, 120, 70), r),
        );
        for i in 0..5u32 {
            let sa = rand(i + k * 7, seed) * std::f32::consts::TAU;
            let sp = pc + Vec2::new(sa.cos() * pr.x, sa.sin() * pr.y) * 0.5;
            s.ellipse(
                sp,
                Vec2::new(radii.x * 0.05, radii.y * 0.035),
                rgb(246, 226, 168),
            );
        }
    }
    s.ellipse_with(c, radii * 0.17, |_| rgb(250, 150, 120));
    sheen(
        s,
        c + Vec2::new(-radii.x * 0.3, radii.y * 0.3),
        radii * 0.4,
        white(),
        0.3,
    );
}

fn rounded(t: f32, power: i32) -> f32 {
    (1.0 - (2.0 * t - 1.0).powi(power)).max(0.0).sqrt()
}

/// A whole cucumber between `a` and `b`, `w` thick.
pub fn cucumber(s: &mut Shape, a: Vec2, b: Vec2, w: f32) {
    let mid = (a + b) * 0.5 + (b - a).normalize_or_zero().perp() * 10.0;
    let path = smooth(&[a, mid, b], 16);
    let shadow_path: Vec<Vec2> = path
        .iter()
        .map(|p| *p + Vec2::new(10.0, -w * 0.45))
        .collect();
    tube(
        s,
        &shadow_path,
        4,
        |t| w * 1.05 * rounded(t, 6),
        |_, side| Color::srgba(0.1, 0.07, 0.04, 0.35 * (1.0 - side.abs())),
    );
    let len = a.distance(b);
    tube(
        s,
        &path,
        14,
        |t| w * rounded(t, 8),
        |t, side| {
            let stripe = ((side * 4.0 + 0.3 * (t * len * 0.02).sin()) * std::f32::consts::PI)
                .sin()
                .max(0.0);
            let mottle = fbm(Vec2::new(t * len * 0.05, side * 3.0), 51);
            let base = mix(
                rgb(34, 84, 30),
                rgb(100, 146, 64),
                stripe * 0.45 + mottle * 0.2,
            );
            cyl(base, side, 0.3)
        },
    );
    // Little bumps.
    let dir = (b - a).normalize_or_zero();
    for i in 0..30u32 {
        let t = 0.08 + 0.84 * rand(i, 52);
        let side = -0.7 + 1.4 * rand(i, 53);
        let p = path[(t * (path.len() - 1) as f32) as usize] + dir.perp() * side * w * 0.5;
        s.ellipse(
            p,
            Vec2::splat(2.6),
            shade(rgb(160, 190, 110), 0.8 + 0.4 * side),
        );
    }
    s.ball(b + dir * -4.0, w * 0.12, rgb(150, 140, 80), rgb(90, 80, 40));
}

pub fn cucumber_slice(s: &mut Shape, c: Vec2, radii: Vec2, seed: u32) {
    shadow(s, c + Vec2::new(5.0, -7.0), radii * 1.1, 0.4);
    s.ellipse(c + Vec2::new(0.0, -5.0), radii, rgb(40, 80, 30));
    disc(s, c, radii, 4, |_, r, _| {
        if r > 0.9 {
            rgb(52, 104, 40)
        } else {
            mix(rgb(226, 238, 190), rgb(176, 214, 130), (r / 0.9).powi(2))
        }
    });
    for k in 0..3 {
        let a = 0.5 + k as f32 * std::f32::consts::TAU / 3.0;
        let pc = c + Vec2::new(a.cos() * radii.x, a.sin() * radii.y) * 0.36;
        s.ellipse(pc, radii * 0.22, Color::srgba(0.86, 0.92, 0.72, 0.8));
        for i in 0..3u32 {
            let off = (i as f32 - 1.0) * 0.35;
            let sp = pc + Vec2::new((a + off).cos() * radii.x, (a + off).sin() * radii.y) * 0.1;
            s.ellipse(
                sp,
                Vec2::new(radii.x * 0.06, radii.y * 0.045),
                rgb(244, 246, 222),
            );
        }
        let _ = seed;
    }
    sheen(
        s,
        c + Vec2::new(-radii.x * 0.3, radii.y * 0.3),
        radii * 0.35,
        white(),
        0.35,
    );
}

/// A carrot from its top (`top`, where the greens are) to its tip.
pub fn carrot(s: &mut Shape, top: Vec2, tip: Vec2, w: f32) {
    let dir = (tip - top).normalize_or_zero();
    let bend = dir.perp() * 8.0;
    let path = smooth(&[top, (top * 0.6 + tip * 0.4) + bend, tip], 14);
    let len = top.distance(tip);
    let shadow_path: Vec<Vec2> = path
        .iter()
        .map(|p| *p + Vec2::new(10.0, -w * 0.4))
        .collect();
    tube(
        s,
        &shadow_path,
        4,
        |t| w * (1.0 - t).powf(0.75) * rounded(t * 0.5, 8),
        |_, side| Color::srgba(0.1, 0.06, 0.03, 0.32 * (1.0 - side.abs())),
    );
    // Greens first, behind the shoulder.
    for k in 0..6 {
        let a = (-dir).to_angle() + (k as f32 - 2.5) * 0.17;
        let d = Vec2::from_angle(a);
        let end = top + d * (120.0 + 30.0 * (k as f32 * 2.3).sin());
        let stem = smooth(&[top, top + d * 60.0 + d.perp() * 6.0, end], 6);
        tube(
            s,
            &stem,
            2,
            |_| 6.0,
            |_, side| shade(rgb(80, 140, 50), 0.85 + 0.3 * side),
        );
        for j in 0..5 {
            let p = stem[stem.len() * (j + 2) / 8];
            for sgn in [-1.0, 1.0] {
                let lc = p + d.perp() * sgn * 12.0 + d * 6.0;
                s.ellipse_with(lc, Vec2::splat(9.0), |q| {
                    mix(
                        rgb(120, 180, 70),
                        rgb(50, 110, 36),
                        ((q - lc).y * -0.06 + 0.5).clamp(0.0, 1.0),
                    )
                });
            }
        }
    }
    tube(
        s,
        &path,
        12,
        |t| w * (1.0 - t).powf(0.75) * rounded(t * 0.5, 8),
        |t, side| {
            let ridge = noise(Vec2::new(t * len * 0.09, side * 0.4), 61);
            let ring = if ridge > 0.72 { 0.8 } else { 1.0 };
            cyl(shade(rgb(240, 120, 32), ring), side, 0.22)
        },
    );
    s.ellipse(top, Vec2::new(w * 0.3, w * 0.45), rgb(170, 130, 60));
}

pub fn carrot_coin(s: &mut Shape, c: Vec2, r: f32) {
    let radii = Vec2::new(r, r * 0.74);
    shadow(s, c + Vec2::new(4.0, -6.0), radii * 1.1, 0.35);
    s.ellipse(c + Vec2::new(0.0, -5.0), radii, rgb(190, 80, 20));
    disc(s, c, radii, 4, |_, rr, _| {
        if rr > 0.55 {
            mix(rgb(250, 140, 44), rgb(232, 112, 26), (rr - 0.55) / 0.45)
        } else {
            mix(rgb(255, 176, 80), rgb(250, 150, 54), rr / 0.55)
        }
    });
    sheen(
        s,
        c + Vec2::new(-r * 0.3, r * 0.2),
        radii * 0.35,
        white(),
        0.3,
    );
}

fn leaf_green(rr: f32, vein: f32, n: f32, pale: f32) -> Color {
    // Deep green at the frilly edge, crisp and pale towards the rib.
    let edge = mix(rgb(156, 206, 92), rgb(58, 128, 40), rr.powf(1.6));
    let c = mix(edge, rgb(222, 240, 170), pale);
    shade(mix(c, rgb(236, 246, 200), vein * 0.75), 0.9 + 0.14 * n)
}

/// One leaf of a head of lettuce, from its base `base` out to `tip`, `w`
/// wide: ruffled at the edge, a pale rib up the middle with veins off it.
fn lettuce_leaf(s: &mut Shape, base: Vec2, tip: Vec2, w: f32, pale: f32, seed: u32) {
    lettuce_leaf_n(s, base, tip, w, pale, seed, 40, 6);
}

/// A leaf drawn with `nx` by `ny` points (small torn pieces need few).
#[allow(clippy::too_many_arguments)]
fn lettuce_leaf_n(
    s: &mut Shape,
    base: Vec2,
    tip: Vec2,
    w: f32,
    pale: f32,
    seed: u32,
    nx: usize,
    ny: usize,
) {
    let axis = tip - base;
    let len = axis.length().max(1.0);
    let dir = axis / len;
    let side = dir.perp();
    let c = base + axis * 0.55;
    // The leaf: an egg shape round the rib, its edge rippling.
    mapped(
        s,
        nx,
        ny,
        |u, v| {
            let a = u * std::f32::consts::TAU;
            let frill = 1.0
                + 0.07 * (a * 9.0 + seed as f32).sin()
                + 0.04 * (a * 23.0 + seed as f32 * 1.7).sin();
            let along = a.cos();
            let across = a.sin() * (1.0 - 0.35 * along.max(0.0));
            c + (dir * along * len * 0.55 + side * across * w * 0.5) * v * frill
        },
        |u, v, p| {
            let a = u * std::f32::consts::TAU;
            let across = a.sin().abs() * v;
            let vein_main = (1.0 - across * 6.0).max(0.0);
            let veins = ((p - base).dot(dir) * 0.06 - across * 4.0 + seed as f32)
                .sin()
                .max(0.0)
                .powi(8)
                * v;
            let n = fbm(p * 0.03, 70 + seed);
            leaf_green(v, (vein_main + veins * 0.5).min(1.0), n, pale)
        },
    );
    // The rib, catching the light.
    soft_line(
        s,
        &[base, base + axis * 0.8],
        w * 0.05,
        w * 0.04,
        rgba(244, 250, 220, 0.85),
    );
}

/// A head of iceberg lettuce sitting at `c`, radius `r`: outer leaves
/// curling round a tight pale heart.
pub fn lettuce_head(s: &mut Shape, c: Vec2, r: f32) {
    shadow(
        s,
        c + Vec2::new(r * 0.18, -r * 0.78),
        Vec2::new(r * 1.15, r * 0.32),
        0.5,
    );
    let base = c + Vec2::new(0.0, -r * 0.7);
    // Outer leaves first (darker, splayed), then inner ones (paler).
    for (k, (ang, len, w, pale)) in [
        (-1.15, 1.3, 1.0, 0.0),
        (1.2, 1.3, 1.0, 0.05),
        (-0.65, 1.45, 1.1, 0.1),
        (0.7, 1.45, 1.1, 0.12),
        (-0.25, 1.5, 1.2, 0.2),
        (0.3, 1.5, 1.2, 0.25),
    ]
    .into_iter()
    .enumerate()
    {
        let dir = Vec2::from_angle(std::f32::consts::FRAC_PI_2 - ang * 0.9);
        lettuce_leaf(s, base, base + dir * r * len, r * w, pale, 3 + k as u32 * 5);
    }
    // The heart: a pale, tightly wrapped ball.
    let heart = c + Vec2::new(0.0, -r * 0.05);
    blob(
        s,
        heart,
        Vec2::new(r * 0.62, r * 0.58),
        6,
        40,
        |a| 1.0 + 0.04 * (5.0 * a).sin(),
        |p, rr, _| {
            let n = fbm(p * 0.04, 77);
            shade(
                mix(rgb(232, 244, 186), rgb(170, 214, 110), rr.powf(1.4)),
                0.93 + 0.1 * n,
            )
        },
    );
    // Two wrapping leaves over the heart's front.
    lettuce_leaf(
        s,
        base + Vec2::new(-r * 0.1, 0.0),
        heart + Vec2::new(-r * 0.55, r * 0.45),
        r * 0.9,
        0.3,
        41,
    );
    lettuce_leaf(
        s,
        base + Vec2::new(r * 0.1, 0.0),
        heart + Vec2::new(r * 0.5, r * 0.5),
        r * 0.9,
        0.35,
        47,
    );
    sheen(
        s,
        heart + Vec2::new(-r * 0.22, r * 0.22),
        Vec2::new(r * 0.24, r * 0.16),
        white(),
        0.35,
    );
}

/// Torn and shredded lettuce: a crinkled ribbon of leaf lying flat.
pub fn lettuce_shred(s: &mut Shape, c: Vec2, radii: Vec2, seed: u32) {
    shadow(s, c + Vec2::new(5.0, -7.0), radii * 1.05, 0.35);
    let tilt = (rand(seed, 90) - 0.5) * 0.8;
    let dir = Vec2::from_angle(tilt);
    lettuce_leaf_n(
        s,
        c - dir * radii.x,
        c + dir * radii.x,
        radii.y * 2.0,
        0.15 + 0.3 * rand(seed, 91),
        seed,
        26,
        3,
    );
}

/// A chef's knife: its tip at `tip`, the handle towards `toward`, the edge
/// on the right of that line (`shadowed`: lying flat, with its shadow).
pub fn knife(s: &mut Shape, tip: Vec2, toward: Vec2, shadowed: bool) {
    let d = (toward - tip).normalize_or_zero();
    let n = d.perp();
    let w = |x: f32, y: f32| tip + d * x + n * y;
    let blade = 290.0;
    if shadowed {
        s.poly(
            &[
                w(10.0, -6.0) + Vec2::new(10.0, -14.0),
                w(blade, 4.0) + Vec2::new(14.0, -18.0),
                w(blade + 150.0, -6.0) + Vec2::new(14.0, -18.0),
                w(blade + 150.0, -50.0) + Vec2::new(14.0, -18.0),
                w(blade, -64.0) + Vec2::new(14.0, -18.0),
            ],
            Color::srgba(0.1, 0.06, 0.03, 0.3),
        );
    }
    // The blade: spine along y = 0, the edge sweeping up to the tip.
    let edge = |x: f32| -62.0 * (x / blade * 2.2).min(1.0).powf(0.55);
    mapped(
        s,
        40,
        8,
        |u, v| w(u * blade, edge(u * blade) * (1.0 - v)),
        |u, v, _| {
            let bevel = (1.0 - v / 0.2).max(0.0);
            let reflect = (-((u * 1.4 - v * 0.6 - 0.45).powi(2)) / 0.02).exp();
            let steel = mix(
                rgb(150, 156, 164),
                rgb(214, 220, 226),
                0.35 + 0.4 * v + 0.5 * reflect,
            );
            mix(steel, rgb(236, 240, 244), bevel * 0.6)
        },
    );
    soft_line(
        s,
        &[w(4.0, 0.0), w(blade, 0.0)],
        2.0,
        1.0,
        Color::srgba(1.0, 1.0, 1.0, 0.6),
    );
    // Bolster and handle.
    mapped(
        s,
        2,
        4,
        |u, v| w(blade + u * 14.0, -64.0 + v * 64.0),
        |_, v, _| mix(rgb(120, 124, 130), rgb(230, 232, 236), v),
    );
    let handle = [w(blade + 14.0, -32.0), w(blade + 150.0, -30.0)];
    tube(
        s,
        &smooth(&handle, 10),
        8,
        |t| 42.0 + 6.0 * (t * 3.0).sin(),
        |_, side| cyl(rgb(34, 30, 30), side, 0.28),
    );
    for k in 0..3 {
        let p = w(blade + 40.0 + k as f32 * 42.0, -30.0);
        s.ball(p, 6.0, rgb(240, 240, 240), rgb(120, 120, 126));
    }
}

/// A white ceramic bowl with a blue rim, holding `fill` (drawn between its
/// back and front so the bowl's lip covers the bottom of the contents).
pub fn bowl(s: &mut Shape, c: Vec2, rx: f32, fill: impl Fn(&mut Shape)) {
    bowl_back(s, c, rx);
    fill(s);
    bowl_front(s, c, rx);
}

/// A bowl's shadow and inside (what's in it goes between this and the front).
pub fn bowl_back(s: &mut Shape, c: Vec2, rx: f32) {
    let ry = rx * 0.3;
    let depth = rx * 0.55;
    shadow(
        s,
        c + Vec2::new(20.0, -depth - 4.0),
        Vec2::new(rx * 0.9, ry * 0.7),
        0.45,
    );
    s.ellipse_with(c, Vec2::new(rx, ry), |p| {
        mix(
            rgb(220, 222, 226),
            rgb(160, 164, 170),
            ((p.y - c.y) / ry * 0.5 + 0.5).clamp(0.0, 1.0),
        )
    });
}

/// A bowl's front wall and rim, over what's in it.
pub fn bowl_front(s: &mut Shape, c: Vec2, rx: f32) {
    let ry = rx * 0.3;
    let depth = rx * 0.55;
    // Front wall: from the rim's front half down to a narrower foot.
    mapped(
        s,
        32,
        6,
        |u, v| {
            let a = std::f32::consts::PI + u * std::f32::consts::PI;
            let rim = c + Vec2::new(a.cos() * rx, a.sin() * ry);
            let foot = c + Vec2::new(a.cos() * rx * 0.55, a.sin() * ry * 0.55 - depth);
            let curve = 1.0 - (1.0 - v).powi(2);
            foot.lerp(rim, curve)
                + Vec2::new(a.cos() * rx * 0.12 * (v * std::f32::consts::PI).sin(), 0.0)
        },
        |u, v, _| cyl(rgb(244, 244, 246), 1.0 - 2.0 * u, 0.2 * v),
    );
    ring(s, c, Vec2::new(rx, ry), 0.97, 1.03, 2, |t, _| {
        mix(rgb(70, 110, 180), rgb(40, 70, 140), t)
    });
}

/// Board view: the counter close up, with the board and fresh produce.
pub fn board_scene() -> Shape {
    let mut s = kitchen(30.0, -430.0);
    let b = board();
    s.extend(b);
    bowl(&mut s, Vec2::new(-930.0, -140.0), 190.0, |s| {
        tomato(s, Vec2::new(-1000.0, -110.0), 62.0);
        tomato(s, Vec2::new(-880.0, -115.0), 58.0);
        tomato(s, Vec2::new(-945.0, -80.0), 52.0);
    });
    cucumber(
        &mut s,
        Vec2::new(-480.0, -95.0),
        Vec2::new(-110.0, -60.0),
        66.0,
    );
    tomato(&mut s, Vec2::new(370.0, -125.0), 80.0);
    for (i, p) in [
        Vec2::new(-30.0, -150.0),
        Vec2::new(50.0, -165.0),
        Vec2::new(130.0, -146.0),
    ]
    .into_iter()
    .enumerate()
    {
        cucumber_slice(&mut s, p, Vec2::new(40.0, 30.0), i as u32);
    }
    carrot(
        &mut s,
        Vec2::new(-530.0, -290.0),
        Vec2::new(-210.0, -320.0),
        46.0,
    );
    for p in [
        Vec2::new(-140.0, -285.0),
        Vec2::new(-80.0, -318.0),
        Vec2::new(-30.0, -270.0),
    ] {
        carrot_coin(&mut s, p, 26.0);
    }
    tomato_slice(&mut s, Vec2::new(90.0, -270.0), Vec2::new(62.0, 46.0), 1);
    tomato_slice(&mut s, Vec2::new(186.0, -300.0), Vec2::new(60.0, 44.0), 2);
    knife(
        &mut s,
        Vec2::new(300.0, -305.0),
        Vec2::new(700.0, -250.0),
        true,
    );
    s
}

use dadtainment_sdk::grow;

// ---- the oven ----------------------------------------------------------------

pub fn knob(s: &mut Shape, c: Vec2, r: f32, angle: f32) {
    shadow(s, c + Vec2::new(5.0, -8.0), Vec2::splat(r * 1.15), 0.45);
    ring(s, c, Vec2::splat(r), 0.86, 1.0, 2, |t, a| {
        shade(
            rgb(40, 40, 44),
            0.8 + 0.5 * (a - 2.3).cos().max(0.0) * (1.0 - t),
        )
    });
    disc(s, c, Vec2::splat(r * 0.86), 4, |p, _, _| {
        let k = ((p - c).dot(Vec2::new(-0.6, 0.8)) / r * 0.5 + 0.5).clamp(0.0, 1.0);
        mix(rgb(120, 124, 130), rgb(236, 238, 240), k)
    });
    let d = Vec2::from_angle(angle);
    s.capsule(c + d * r * 0.1, c + d * r * 0.7, r * 0.14, rgb(44, 44, 48));
}

/// A cookie at `c` (radii for perspective), golden with chocolate chips.
pub fn cookie(s: &mut Shape, c: Vec2, radii: Vec2, seed: u32, bake: f32) {
    shadow(s, c + Vec2::new(4.0, -radii.y * 0.5), radii * 1.05, 0.5);
    let dough = mix(rgb(238, 206, 150), rgb(206, 140, 70), bake);
    s.ellipse(
        c + Vec2::new(0.0, -radii.y * 0.18),
        radii,
        shade(dough, 0.7),
    );
    blob(
        s,
        c,
        radii,
        4,
        32,
        |a| 1.0 + 0.05 * noise(Vec2::new(a * 2.0, 0.0), seed),
        |p, r, _| {
            let crack = fbm(p * 0.08, seed);
            mix(
                shade(dough, 1.05 + 0.1 * crack),
                shade(dough, 0.78),
                r.powi(3),
            )
        },
    );
    for i in 0..6u32 {
        let a = rand(i, seed + 5) * std::f32::consts::TAU;
        let rr = 0.15 + 0.6 * rand(i, seed + 6);
        let p = c + Vec2::new(a.cos() * radii.x, a.sin() * radii.y) * rr;
        s.ellipse(
            p,
            Vec2::new(radii.x * 0.13, radii.y * 0.16),
            rgb(70, 38, 22),
        );
        sheen(
            s,
            p + Vec2::new(-1.5, 2.0),
            Vec2::splat(radii.x * 0.05),
            white(),
            0.5,
        );
    }
}

/// Where the tray's cookies sit behind the oven window: two rows (back,
/// front) of `per_row`.
pub fn oven_cookie_spot(i: usize, per_row: usize) -> (Vec2, Vec2) {
    let rack_y = -250.0;
    let row = i / per_row;
    let k = (i % per_row) as f32 - (per_row as f32 - 1.0) * 0.5;
    let spacing = 560.0 / per_row as f32;
    if row == 0 {
        (
            Vec2::new(k * spacing * 0.88, rack_y + 70.0),
            Vec2::new(46.0, 18.0) * (4.0 / per_row as f32).min(1.0),
        )
    } else {
        (
            Vec2::new(k * spacing, rack_y + 34.0),
            Vec2::new(52.0, 21.0) * (4.0 / per_row as f32).min(1.0),
        )
    }
}

/// Oven view: the range's front with its door window, the lit oven inside
/// (`cookies`: a tray of them baking).
pub fn oven_scene(cookies: bool) -> Shape {
    let mut s = kitchen(150.0, 112.0);
    let (l, r) = (-600.0, 600.0);
    let steel = rgb(196, 200, 204);
    // The gaps beside the range.
    rect(
        &mut s,
        Vec2::new(l - 14.0, -560.0),
        Vec2::new(r + 14.0, 150.0),
        2,
        2,
        |_, _, _| rgb(30, 30, 32),
    );
    // Backguard with the clock window.
    rect(
        &mut s,
        Vec2::new(l, 150.0),
        Vec2::new(r, 250.0),
        40,
        14,
        |_, v, p| lit(brushed(steel, p, 71), 0.8 + 0.2 * v),
    );
    s.rounded_rect(
        Vec2::new(0.0, 200.0),
        Vec2::new(240.0, 64.0),
        10.0,
        rgb(16, 18, 22),
        rgb(30, 32, 36),
    );
    // The cooktop's front lip and grate tops peeking over.
    rect(
        &mut s,
        Vec2::new(l, 112.0),
        Vec2::new(r, 150.0),
        20,
        3,
        |_, v, _| shade(rgb(26, 26, 28), 0.8 + 0.6 * v),
    );
    for k in 0..8 {
        let x = l + 40.0 + k as f32 * 160.0;
        s.line(
            Vec2::new(x, 140.0),
            Vec2::new(x + 90.0, 140.0),
            8.0,
            rgb(50, 50, 54),
        );
    }
    // Control strip with knobs.
    rect(
        &mut s,
        Vec2::new(l, 40.0),
        Vec2::new(r, 112.0),
        40,
        12,
        |_, v, p| lit(brushed(steel, p, 72), 0.84 + 0.18 * v),
    );
    for (i, x) in [-480.0, -330.0, 330.0, 480.0].into_iter().enumerate() {
        knob(&mut s, Vec2::new(x, 76.0), 28.0, 1.6 + 0.5 * i as f32);
    }
    knob(&mut s, Vec2::new(0.0, 76.0), 32.0, -0.6);
    // The door.
    let door = (Vec2::new(l + 6.0, -440.0), Vec2::new(r - 6.0, 34.0));
    rect(&mut s, door.0, door.1, 50, 90, |u, v, p| {
        let edge = ((u.min(1.0 - u) * 30.0).min(1.0)) * ((v.min(1.0 - v) * 30.0).min(1.0));
        lit(
            brushed(steel, p, 73),
            (0.74 + 0.22 * v + 0.08 * (1.0 - u)) * (0.85 + 0.15 * edge),
        )
    });
    // The window, with the lit oven inside.
    let (wmin, wmax) = (Vec2::new(-430.0, -350.0), Vec2::new(430.0, -60.0));
    s.rounded_rect(
        (wmin + wmax) * 0.5,
        wmax - wmin + Vec2::splat(18.0),
        26.0,
        rgb(14, 14, 16),
        rgb(24, 24, 26),
    );
    rect(&mut s, wmin, wmax, 40, 20, |u, v, p| {
        let speck = fbm(p * 0.05, 74);
        let enamel = mix(rgb(34, 36, 46), rgb(58, 60, 72), speck * 0.5);
        let glow = (-((u - 0.5) / 0.5).powi(2) - ((v - 0.95) / 0.7).powi(2)).exp();
        mix(enamel, rgb(255, 170, 70), 0.55 * glow + 0.12)
    });
    // Heating element glowing along the top.
    let coil: Vec<Vec2> = (0..=60)
        .map(|i| {
            Vec2::new(
                -380.0 + i as f32 * 12.66,
                -84.0 + 6.0 * (i as f32 * 1.4).sin(),
            )
        })
        .collect();
    soft_line(&mut s, &coil, 5.0, 8.0, rgba(255, 110, 30, 0.9));
    soft_line(&mut s, &coil, 2.0, 2.0, rgba(255, 220, 140, 0.9));
    // Side rack runners.
    for y in [-150.0, -255.0] {
        s.line(
            Vec2::new(-430.0, y),
            Vec2::new(-400.0, y + 4.0),
            6.0,
            rgb(150, 150, 156),
        );
        s.line(
            Vec2::new(400.0, y + 4.0),
            Vec2::new(430.0, y),
            6.0,
            rgb(150, 150, 156),
        );
    }
    // The rack and the tray of cookies.
    let rack_y = -250.0;
    for k in 0..15 {
        let x = -400.0 + k as f32 * 57.0;
        s.line(
            Vec2::new(x, rack_y - 4.0),
            Vec2::new(x * 0.9, rack_y + 60.0),
            3.0,
            rgb(180, 170, 160),
        );
    }
    s.line(
        Vec2::new(-410.0, rack_y),
        Vec2::new(410.0, rack_y),
        5.0,
        rgb(210, 200, 190),
    );
    let tray = [
        Vec2::new(-330.0, rack_y + 4.0),
        Vec2::new(330.0, rack_y + 4.0),
        Vec2::new(290.0, rack_y + 92.0),
        Vec2::new(-290.0, rack_y + 92.0),
    ];
    patch(&mut s, tray, 12, 6, |u, v, _| {
        shade(
            mix(rgb(210, 190, 170), rgb(160, 140, 120), v),
            0.9 + 0.15 * (1.0 - (u - 0.5).abs() * 2.0),
        )
    });
    rect(
        &mut s,
        Vec2::new(-334.0, rack_y - 10.0),
        Vec2::new(334.0, rack_y + 6.0),
        12,
        2,
        |_, v, _| mix(rgb(160, 140, 120), rgb(240, 220, 190), v),
    );
    // The handle: a chrome bar on two posts.
    for x in [-440.0, 440.0] {
        s.rounded_rect(
            Vec2::new(x, -6.0),
            Vec2::new(28.0, 40.0),
            6.0,
            rgb(220, 222, 226),
            rgb(120, 124, 130),
        );
    }
    shadow(&mut s, Vec2::new(10.0, -32.0), Vec2::new(500.0, 16.0), 0.35);
    tube(
        &mut s,
        &[Vec2::new(-480.0, 2.0), Vec2::new(480.0, 2.0)],
        10,
        |_| 30.0,
        |_, side| cyl(rgb(200, 204, 210), side, 0.85),
    );
    // The drawer.
    rect(
        &mut s,
        Vec2::new(l + 6.0, -560.0),
        Vec2::new(r - 6.0, -452.0),
        30,
        10,
        |_, v, p| lit(brushed(steel, p, 75), 0.68 + 0.2 * v),
    );
    s.line(
        Vec2::new(-200.0, -478.0),
        Vec2::new(200.0, -478.0),
        8.0,
        rgb(90, 92, 96),
    );
    if cookies {
        for i in 0..8 {
            let (c, r) = oven_cookie_spot(i, 4);
            cookie(&mut s, c, r, 80 + i as u32, 0.5);
        }
        s.extend(oven_glass());
    }
    s
}

/// The oven window's glass, drawn over whatever is baking inside.
pub fn oven_glass() -> Shape {
    let mut s = Shape::new();
    let (wmin, wmax) = (Vec2::new(-430.0, -350.0), Vec2::new(430.0, -60.0));
    // Glass: tint and two reflection streaks.
    rect(&mut s, wmin, wmax, 1, 1, |_, _, _| {
        Color::srgba(0.1, 0.06, 0.02, 0.12)
    });
    for (x, w) in [(-300.0, 70.0), (-190.0, 24.0)] {
        s.quad(
            [
                Vec2::new(x, wmin.y),
                Vec2::new(x + w, wmin.y),
                Vec2::new(x + w + 150.0, wmax.y),
                Vec2::new(x + 150.0, wmax.y),
            ],
            [
                white().with_alpha(0.0),
                white().with_alpha(0.12),
                white().with_alpha(0.12),
                white().with_alpha(0.0),
            ],
        );
    }
    // Warm light spilling on the door round the window.
    sheen(
        &mut s,
        Vec2::new(0.0, -200.0),
        Vec2::new(560.0, 240.0),
        rgb(255, 170, 80),
        0.1,
    );
    s
}

// ---- the stovetop ----------------------------------------------------------

/// A gas burner's blue flames round an ellipse (`radii`), lit.
pub fn flames(s: &mut Shape, c: Vec2, radii: Vec2, t: f32) {
    let n = 30;
    for i in 0..n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        let out = Vec2::new(a.cos(), a.sin());
        let base = c + out * radii;
        let flick = 1.0 + 0.15 * (t * 11.0 + i as f32 * 2.1).sin();
        let tip = base + Vec2::new(out.x * 14.0, out.y * 6.0 + 24.0 * flick);
        let side = (tip - base).normalize_or_zero().perp() * 5.5;
        s.quad(
            [base - side, base + side, tip + side * 0.2, tip - side * 0.2],
            [
                rgba(60, 110, 255, 0.85),
                rgba(60, 110, 255, 0.85),
                rgba(170, 220, 255, 0.0),
                rgba(170, 220, 255, 0.0),
            ],
        );
        s.quad(
            [
                base - side * 0.4,
                base + side * 0.4,
                (base + tip) * 0.5,
                (base + tip) * 0.5,
            ],
            [
                rgba(200, 230, 255, 0.8),
                rgba(200, 230, 255, 0.8),
                rgba(120, 180, 255, 0.0),
                rgba(120, 180, 255, 0.0),
            ],
        );
    }
}

/// A burner: steel bowl, black cap, and (when `on`) its flames.
fn burner(s: &mut Shape, c: Vec2, radii: Vec2, on: bool) {
    ring(s, c, radii, 0.55, 1.0, 3, |t, a| {
        shade(rgb(150, 150, 156), 0.7 + 0.4 * t + 0.2 * (a - 2.0).cos())
    });
    disc(s, c, radii * 0.55, 3, |_, r, _| {
        shade(rgb(46, 44, 44), 1.0 - 0.3 * r)
    });
    s.ellipse_with(c + Vec2::new(0.0, 4.0), radii * 0.36, |p| {
        mix(
            rgb(70, 68, 68),
            rgb(20, 20, 20),
            ((p - c).length() / (radii.x * 0.36)).clamp(0.0, 1.0),
        )
    });
    if on {
        sheen(s, c, radii * 1.1, rgb(80, 120, 255), 0.12);
        flames(s, c, radii * 0.55, 0.0);
    }
}

/// Cast-iron grate fingers over a burner.
fn grate(s: &mut Shape, c: Vec2, radii: Vec2) {
    for k in 0..6 {
        let a = k as f32 * std::f32::consts::TAU / 6.0 + 0.5;
        let d = Vec2::new(a.cos() * radii.x, a.sin() * radii.y);
        tube(
            s,
            &[c + d * 0.42, c + d * 1.25],
            4,
            |_| 14.0,
            |_, side| cyl(rgb(44, 42, 42), side, 0.15),
        );
    }
    ring(s, c, radii, 1.22, 1.32, 3, |t, a| {
        cyl(rgb(44, 42, 42), 1.0 - 2.0 * t, 0.15 * a.sin().max(0.0))
    });
}

/// A sunny-side-up egg: lacy golden edges, set white, glossy yolk.
// (The eggs, sauce and steam are the first art review's stove; kept for a
// breakfast station.)
#[allow(dead_code)]
pub fn egg(s: &mut Shape, c: Vec2, r: f32, seed: u32) {
    blob(
        s,
        c,
        Vec2::new(r, r * 0.55),
        6,
        48,
        |a| 1.0 + 0.16 * (noise(Vec2::new(a * 1.6, 0.0), seed) - 0.5) * 2.0,
        |p, rr, _| {
            let lace = ((rr - 0.82) / 0.18).clamp(0.0, 1.0);
            let bubble = fbm(p * 0.05, seed + 1);
            let white = mix(rgb(252, 250, 244), rgb(226, 224, 216), bubble * 0.5);
            mix(white, rgb(214, 160, 80), lace * 0.85)
        },
    );
    let y = c + Vec2::new(r * 0.08, r * 0.1);
    shadow(
        s,
        y + Vec2::new(3.0, -6.0),
        Vec2::new(r * 0.36, r * 0.18),
        0.3,
    );
    disc(s, y, Vec2::new(r * 0.33, r * 0.24), 5, |p, rr, _| {
        let k = ((p - y).dot(Vec2::new(-0.6, 0.8)) / (r * 0.33) * 0.5 + 0.5).clamp(0.0, 1.0);
        mix(
            mix(rgb(230, 120, 10), rgb(255, 196, 60), k),
            rgb(220, 110, 10),
            rr.powi(4) * 0.5,
        )
    });
    sheen(
        s,
        y + Vec2::new(-r * 0.1, r * 0.08),
        Vec2::new(r * 0.09, r * 0.06),
        white(),
        0.9,
    );
}

/// A frying pan centred at `c` (rim radii), its handle reaching `handle`.
pub fn frying_pan(s: &mut Shape, c: Vec2, radii: Vec2, handle: Vec2) {
    let wall = 30.0;
    shadow(
        s,
        c + Vec2::new(16.0, -wall - 10.0),
        radii * Vec2::new(1.02, 1.0),
        0.55,
    );
    // Handle: a long black grip on a steel neck.
    let dir = (handle - c).normalize_or_zero();
    let start = c + Vec2::new(dir.x * radii.x, dir.y * radii.y) * 0.96;
    tube(
        s,
        &[start, start + dir * 70.0],
        6,
        |_| 24.0,
        |_, side| cyl(rgb(160, 164, 170), side, 0.6),
    );
    tube(
        s,
        &smooth(&[start + dir * 60.0, handle], 8),
        8,
        |t| 34.0 - 4.0 * t + 6.0 * (t * std::f32::consts::PI).sin(),
        |_, side| cyl(rgb(30, 30, 32), side, 0.25),
    );
    s.circle(start + dir * 20.0, 6.0, rgb(200, 200, 204));
    // Outside wall (front), then the floor of the pan.
    mapped(
        s,
        40,
        3,
        |u, v| {
            let a = std::f32::consts::PI + u * std::f32::consts::PI;
            c + Vec2::new(a.cos() * radii.x, a.sin() * radii.y) * (0.94 + 0.06 * v)
                + Vec2::new(0.0, -wall * (1.0 - v))
        },
        |u, _, _| cyl(rgb(70, 70, 76), 1.0 - 2.0 * u, 0.3),
    );
    disc(s, c, radii, 6, |p, r, _| {
        let speck = noise(p * 0.3, 81);
        let base = mix(rgb(52, 52, 56), rgb(28, 28, 30), r);
        let wallband = ((r - 0.86) / 0.14).clamp(0.0, 1.0);
        shade(mix(base, rgb(64, 64, 70), wallband), 0.95 + 0.1 * speck)
    });
    sheen(
        s,
        c + Vec2::new(-radii.x * 0.35, radii.y * 0.35),
        radii * 0.35,
        white(),
        0.12,
    );
    ring(s, c, radii, 0.97, 1.02, 2, |t, a| {
        shade(
            rgb(140, 144, 150),
            0.8 + 0.6 * (a - 2.2).cos().max(0.0) * (1.0 - t),
        )
    });
}

/// A saucepan of bubbling tomato sauce.
#[allow(dead_code)]
pub fn saucepan(s: &mut Shape, c: Vec2, radii: Vec2, handle: Vec2) {
    let wall = 70.0;
    shadow(s, c + Vec2::new(16.0, -wall - 8.0), radii, 0.5);
    let dir = (handle - c).normalize_or_zero();
    let start = c + Vec2::new(dir.x * radii.x, dir.y * radii.y) * 0.96 + Vec2::new(0.0, -10.0);
    tube(
        s,
        &smooth(&[start, handle], 8),
        8,
        |_| 24.0,
        |_, side| cyl(rgb(186, 190, 196), side, 0.7),
    );
    mapped(
        s,
        40,
        6,
        |u, v| {
            let a = std::f32::consts::PI + u * std::f32::consts::PI;
            c + Vec2::new(a.cos() * radii.x, a.sin() * radii.y) + Vec2::new(0.0, -wall * (1.0 - v))
        },
        |u, v, _| cyl(rgb(176, 180, 188), 1.0 - 2.0 * u, 0.7 * (0.5 + 0.5 * v)),
    );
    ring(s, c, radii, 0.9, 1.0, 2, |t, a| {
        shade(rgb(200, 204, 210), 0.6 + 0.4 * t + 0.3 * a.sin().max(0.0))
    });
    disc(s, c, radii * 0.9, 5, |p, r, _| {
        let n = fbm(p * 0.03, 91);
        mix(rgb(220, 70, 30), rgb(170, 36, 16), r * 0.6 + n * 0.3)
    });
    for i in 0..9u32 {
        let a = rand(i, 92) * std::f32::consts::TAU;
        let rr = 0.65 * rand(i, 93);
        let p = c + Vec2::new(a.cos() * radii.x, a.sin() * radii.y) * 0.9 * rr;
        let br = 6.0 + 10.0 * rand(i, 94);
        ring(s, p, Vec2::new(br, br * 0.6), 0.6, 1.0, 1, |_, a| {
            rgba(255, 150, 100, 0.5 + 0.4 * a.sin().max(0.0))
        });
    }
    sheen(
        s,
        c + Vec2::new(-radii.x * 0.3, radii.y * 0.3),
        radii * 0.3,
        white(),
        0.18,
    );
}

/// A wisp of steam rising from `base`.
#[allow(dead_code)]
pub fn steam(s: &mut Shape, base: Vec2, seed: u32) {
    for i in 0..7u32 {
        let t = i as f32 / 6.0;
        let p = base + Vec2::new(30.0 * (t * 5.0 + seed as f32).sin(), t * 220.0);
        let r = 24.0 + 30.0 * t;
        sheen(s, p, Vec2::new(r, r * 1.2), white(), 0.14 * (1.0 - t * 0.7));
    }
}

// ---- a cook's own griddle --------------------------------------------------

/// A cook's flat-top griddle, close up, in the station's own drawing: its
/// cooking surface (front edge, then back edge).
pub const GRIDDLE: [Vec2; 4] = [
    Vec2::new(-255.0, -250.0),
    Vec2::new(255.0, -250.0),
    Vec2::new(225.0, 70.0),
    Vec2::new(-225.0, 70.0),
];
/// The four places for batter (2 x 2), and how big each is drawn (the back
/// row a little smaller: further away).
pub const GRIDDLE_SPOTS: [(Vec2, f32); 4] = [
    (Vec2::new(-117.0, -165.0), 1.0),
    (Vec2::new(117.0, -165.0), 1.0),
    (Vec2::new(-104.0, -32.0), 0.88),
    (Vec2::new(104.0, -32.0), 0.88),
];
/// The griddle's knobs, along its front panel.
const GRIDDLE_KNOBS: [f32; 4] = [-180.0, -60.0, 60.0, 180.0];
const GRIDDLE_PANEL_Y: f32 = -300.0;

/// A seasoned steel griddle on its burner box: the dark, faintly oiled
/// plate with a splash guard round its back and sides, the grease trough
/// along the front, faint rounds where the batter goes, and a brushed
/// steel front panel with four knobs.
pub fn griddle() -> Shape {
    let mut s = Shape::new();
    let g = GRIDDLE;
    let sh = g.map(|p| p + Vec2::new(18.0, -26.0));
    s.poly(&grow(&sh, 22.0), Color::srgba(0.1, 0.07, 0.05, 0.2));
    // The splash guard: up from the back and side edges.
    let guard = [
        g[3] + Vec2::new(-18.0, 0.0),
        g[2] + Vec2::new(18.0, 0.0),
        g[2] + Vec2::new(18.0, 46.0),
        g[3] + Vec2::new(-18.0, 46.0),
    ];
    patch(&mut s, guard, 20, 3, |_, v, p| {
        lit(brushed(rgb(176, 178, 184), p, 63), 0.7 + 0.3 * v)
    });
    for side in [-1.0, 1.0] {
        let (front, back) = if side < 0.0 {
            (g[0], g[3])
        } else {
            (g[1], g[2])
        };
        let wall = [
            front + Vec2::new(side * 16.0, 0.0),
            back + Vec2::new(side * 18.0, 0.0),
            back + Vec2::new(side * 18.0, 46.0),
            front + Vec2::new(side * 16.0, 30.0),
        ];
        patch(&mut s, wall, 3, 12, |_, v, p| {
            lit(brushed(rgb(160, 162, 168), p, 64), 0.66 + 0.25 * v)
        });
    }
    // The plate: dark seasoned steel, the window's light across the back,
    // oiled patches.
    patch(&mut s, g, 30, 24, |u, v, p| {
        let oil = fbm(p * 0.008, 65);
        let sheen = (-((p.x + 140.0) / 220.0).powi(2) - ((v - 0.85) / 0.3).powi(2)).exp();
        let base = shade(rgb(46, 44, 44), 0.86 + 0.2 * v + 0.12 * oil + 0.03 * u);
        mix(base, rgb(150, 146, 140), sheen * 0.3)
    });
    // Where the batter goes: faint, darker seasoned rounds.
    for (c, k) in GRIDDLE_SPOTS {
        ring(
            &mut s,
            c,
            Vec2::new(106.0, 46.0) * k,
            0.0,
            1.0,
            3,
            |t, _| rgba(20, 18, 18, 0.22 * (1.0 - t * t)),
        );
        ring(
            &mut s,
            c,
            Vec2::new(106.0, 46.0) * k,
            0.94,
            1.0,
            1,
            |_, a| rgba(120, 116, 110, 0.18 + 0.12 * a.sin().max(0.0)),
        );
    }
    // The grease trough and the front edge.
    let trough = [
        g[0] + Vec2::new(-16.0, -30.0),
        g[1] + Vec2::new(16.0, -30.0),
        g[1] + Vec2::new(16.0, 0.0),
        g[0] + Vec2::new(-16.0, 0.0),
    ];
    patch(&mut s, trough, 20, 2, |_, v, p| {
        lit(brushed(rgb(150, 152, 158), p, 66), 0.5 + 0.5 * v)
    });
    s.line(
        g[0] + Vec2::new(0.0, -2.0),
        g[1] + Vec2::new(0.0, -2.0),
        3.0,
        rgba(220, 222, 226, 0.7),
    );
    // The burner box's front panel and knobs.
    let face = [
        Vec2::new(-272.0, GRIDDLE_PANEL_Y - 44.0),
        Vec2::new(272.0, GRIDDLE_PANEL_Y - 44.0),
        Vec2::new(272.0, -282.0),
        Vec2::new(-272.0, -282.0),
    ];
    patch(&mut s, face, 24, 4, |_, v, p| {
        lit(brushed(rgb(190, 194, 200), p, 67), 0.68 + 0.25 * v)
    });
    for (k, x) in GRIDDLE_KNOBS.into_iter().enumerate() {
        knob(
            &mut s,
            Vec2::new(x, GRIDDLE_PANEL_Y),
            20.0,
            1.6 + k as f32 * 0.3,
        );
    }
    s
}

/// The griddle in the cook's own colour: a lit strip along its front
/// panel and rings round its knobs, so it's plainly theirs.
pub fn griddle_accent(c: Color) -> Shape {
    let mut s = Shape::new();
    let (a, b) = (
        Vec2::new(-255.0, GRIDDLE_PANEL_Y - 36.0),
        Vec2::new(255.0, GRIDDLE_PANEL_Y - 36.0),
    );
    soft_line(&mut s, &[a, b], 6.0, 10.0, c.with_alpha(0.55));
    soft_line(&mut s, &[a, b], 3.0, 2.0, mix(c, white(), 0.45));
    for x in GRIDDLE_KNOBS {
        ring(
            &mut s,
            Vec2::new(x, GRIDDLE_PANEL_Y),
            Vec2::splat(20.0),
            1.08,
            1.32,
            2,
            |t, _| mix(mix(c, white(), 0.3), c, t).with_alpha(0.95 - 0.3 * t),
        );
    }
    s
}

/// The station kitchens' backdrop for the hobs and the bowls: the wall
/// and a deep counter (a lower view than the board's).
pub fn counter_scene() -> Shape {
    kitchen(210.0, -470.0)
}

// ---- a cook's own grill ----------------------------------------------------

/// The backyard (sky, trees, fence, lawn and patio) for the grills.
pub fn yard() -> Shape {
    let mut s = Shape::new();
    backyard(&mut s);
    s
}

/// A cook's grill: the cooking grate in the station's own drawing (front
/// edge, then back edge).
pub const GRATE: [Vec2; 4] = [
    Vec2::new(-262.0, -235.0),
    Vec2::new(262.0, -235.0),
    Vec2::new(222.0, 40.0),
    Vec2::new(-222.0, 40.0),
];

/// A cook's gas grill on its cart: lid up, glowing coals under the grate,
/// a shelf either side and the front panel with its knobs.
pub fn grill_cart() -> Shape {
    let mut s = Shape::new();
    let rim = GRATE;
    shadow(
        &mut s,
        Vec2::new(20.0, -470.0),
        Vec2::new(470.0, 50.0),
        0.45,
    );
    // Legs and the bottom shelf.
    for x in [-250.0, 250.0] {
        tube(
            &mut s,
            &[Vec2::new(x, -330.0), Vec2::new(x * 0.98, -470.0)],
            4,
            |_| 22.0,
            |_, side| cyl(rgb(40, 40, 44), side, 0.3),
        );
    }
    rect(
        &mut s,
        Vec2::new(-260.0, -440.0),
        Vec2::new(260.0, -420.0),
        6,
        2,
        |_, v, _| shade(rgb(60, 60, 64), 0.7 + 0.3 * v),
    );
    // The open lid behind: its sooty inside face.
    let lid: Vec<Vec2> = (0..=32)
        .map(|i| {
            let a = i as f32 / 32.0 * std::f32::consts::PI;
            Vec2::new(a.cos() * 238.0, 36.0 + a.sin() * 210.0)
        })
        .collect();
    s.poly(&grow(&lid, 12.0), rgb(30, 30, 32));
    s.poly_with(&lid, |p| {
        let soot = fbm(p * 0.012, 130);
        shade(
            rgb(64, 62, 60),
            0.6 + 0.5 * soot + 0.3 * ((p.y - 40.0) / 210.0),
        )
    });
    tube(
        &mut s,
        &[Vec2::new(-120.0, 252.0), Vec2::new(120.0, 252.0)],
        6,
        |_| 14.0,
        |_, side| cyl(rgb(200, 204, 210), side, 0.8),
    );
    // The tongs' hook, out from the lid's side.
    tube(
        &mut s,
        &smooth(
            &[
                Vec2::new(-236.0, 200.0),
                Vec2::new(-286.0, 214.0),
                Vec2::new(-300.0, 232.0),
                Vec2::new(-312.0, 222.0),
            ],
            6,
        ),
        4,
        |_| 7.0,
        |_, side| cyl(rgb(190, 194, 200), side, 0.8),
    );
    // Side shelves.
    for side in [-1.0, 1.0] {
        let x0 = side * 262.0;
        let shelf = [
            Vec2::new(x0, -160.0),
            Vec2::new(x0 + side * 195.0, -160.0),
            Vec2::new(x0 + side * 172.0, 70.0),
            Vec2::new(x0 - side * 34.0, 70.0),
        ];
        let shelf = if side < 0.0 {
            [shelf[1], shelf[0], shelf[3], shelf[2]]
        } else {
            shelf
        };
        patch(&mut s, shelf, 12, 8, |_, v, p| {
            lit(brushed(rgb(196, 200, 206), p, 131), 0.82 + 0.2 * v)
        });
        let front = [
            shelf[0] + Vec2::new(0.0, -18.0),
            shelf[1] + Vec2::new(0.0, -18.0),
            shelf[1],
            shelf[0],
        ];
        patch(&mut s, front, 4, 2, |_, v, _| {
            shade(rgb(140, 144, 150), 0.7 + 0.3 * v)
        });
    }
    // The firebox rim and the coal bed.
    s.poly(&grow(&rim, 30.0), rgb(26, 26, 28));
    let rim_out = grow(&rim, 26.0);
    s.poly_with(&rim_out, |p| {
        shade(rgb(46, 46, 50), 0.7 + 0.5 * ((p.y + 235.0) / 275.0))
    });
    patch(&mut s, rim, 50, 30, |u, v, _| {
        let q = Vec2::new(u * 18.0, v * 9.0);
        let heat = fbm(q, 140);
        let lump = noise(q * 2.4, 141);
        let t = (heat * 0.9 + lump * 0.35 - 0.2).clamp(0.0, 1.0);
        let ash = mix(rgb(80, 74, 70), rgb(30, 26, 24), lump);
        let ember = if t < 0.45 {
            ash
        } else if t < 0.62 {
            mix(ash, rgb(170, 30, 8), (t - 0.45) / 0.17)
        } else if t < 0.8 {
            mix(rgb(170, 30, 8), rgb(255, 110, 20), (t - 0.62) / 0.18)
        } else {
            mix(rgb(255, 110, 20), rgb(255, 210, 110), (t - 0.8) / 0.2)
        };
        shade(ember, 0.75 + 0.3 * v)
    });
    sheen(
        &mut s,
        Vec2::new(0.0, -100.0),
        Vec2::new(300.0, 140.0),
        rgb(255, 120, 40),
        0.15,
    );
    // The grate: bars running front to back.
    for k in 0..14 {
        let u = (k as f32 + 0.5) / 14.0;
        let a = at(&rim, u, 0.0);
        let b = at(&rim, u, 1.0);
        tube(
            &mut s,
            &[a, b],
            4,
            |t| 14.0 - 4.0 * t,
            |t, side| {
                let hot = (fbm(Vec2::new(u * 18.0, t * 9.0), 140) - 0.55).max(0.0) * 2.0;
                cyl(mix(rgb(60, 58, 58), rgb(140, 70, 40), hot), side, 0.3)
            },
        );
    }
    // The front panel with burner knobs.
    let face = [
        Vec2::new(-290.0, -340.0),
        Vec2::new(290.0, -340.0),
        Vec2::new(290.0, -265.0),
        Vec2::new(-290.0, -265.0),
    ];
    patch(&mut s, face, 24, 6, |_, v, p| {
        lit(brushed(rgb(190, 194, 200), p, 170), 0.7 + 0.25 * v)
    });
    for k in 0..3 {
        knob(
            &mut s,
            Vec2::new(-150.0 + k as f32 * 150.0, -302.0),
            24.0,
            1.2 + k as f32 * 0.4,
        );
    }
    s
}

/// The grill in the cook's own colour: a lit strip along its front panel
/// and rings round its knobs.
pub fn grill_accent(c: Color) -> Shape {
    let mut s = Shape::new();
    let (a, b) = (Vec2::new(-270.0, -334.0), Vec2::new(270.0, -334.0));
    soft_line(&mut s, &[a, b], 6.0, 10.0, c.with_alpha(0.55));
    soft_line(&mut s, &[a, b], 3.0, 2.0, mix(c, white(), 0.45));
    for k in 0..3 {
        let p = Vec2::new(-150.0 + k as f32 * 150.0, -302.0);
        ring(&mut s, p, Vec2::splat(24.0), 1.08, 1.3, 2, |t, _| {
            mix(mix(c, white(), 0.3), c, t).with_alpha(0.95 - 0.3 * t)
        });
    }
    s
}

/// The dressing table, close up: the backyard, and a weathered plank
/// picnic table top filling the lower screen (world units).
pub fn picnic_table() -> Shape {
    let mut s = Shape::new();
    backyard(&mut s);
    let top = [
        Vec2::new(-HALF_W, BOTTOM),
        Vec2::new(HALF_W, BOTTOM),
        Vec2::new(HALF_W * 0.8, 120.0),
        Vec2::new(-HALF_W * 0.8, 120.0),
    ];
    shadow(
        &mut s,
        Vec2::new(0.0, 110.0),
        Vec2::new(HALF_W * 0.8, 24.0),
        0.4,
    );
    // Planks running across, a dark gap between each.
    let planks = 7;
    for j in 0..planks {
        let (v0, v1) = (j as f32 / planks as f32, (j + 1) as f32 / planks as f32);
        let quad = [
            at(&top, 0.0, v0),
            at(&top, 1.0, v0),
            at(&top, 1.0, v1 - 0.012),
            at(&top, 0.0, v1 - 0.012),
        ];
        let tone = 0.88 + 0.14 * rand(j, 140);
        patch(&mut s, quad, 40, 4, |u, v, p| {
            let grain = fbm(Vec2::new(u * 30.0, v * 2.0 + j as f32 * 3.0), 141);
            let knot =
                (1.0 - (p - Vec2::new(-600.0 + 300.0 * j as f32, 0.0)).length() / 40.0).max(0.0);
            lit(
                shade(
                    rgb(196, 150, 100),
                    tone * (0.86 + 0.18 * grain) * (1.0 - 0.3 * knot),
                ),
                0.78 + 0.25 * v,
            )
        });
        let gap = [
            at(&top, 0.0, v1 - 0.012),
            at(&top, 1.0, v1 - 0.012),
            at(&top, 1.0, v1),
            at(&top, 0.0, v1),
        ];
        s.quad(gap, [rgb(70, 48, 30); 4]);
    }
    // The window's (sun's) soft light across the table.
    sheen(
        &mut s,
        Vec2::new(-300.0, -60.0),
        Vec2::new(700.0, 220.0),
        rgb(255, 244, 220),
        0.12,
    );
    s
}

/// Stovetop view: a gas cooktop from above, eggs frying and sauce simmering.
#[allow(dead_code)]
pub fn stove_scene() -> Shape {
    let mut s = kitchen(150.0, -440.0);
    let top = [
        Vec2::new(-720.0, -400.0),
        Vec2::new(720.0, -400.0),
        Vec2::new(620.0, 120.0),
        Vec2::new(-620.0, 120.0),
    ];
    shadow(&mut s, Vec2::new(0.0, -140.0), Vec2::new(760.0, 300.0), 0.2);
    patch(
        &mut s,
        grow(&top, 12.0).try_into().unwrap_or(top),
        2,
        2,
        |_, _, _| rgb(160, 162, 168),
    );
    patch(&mut s, top, 30, 30, |u, v, p| {
        let sheen = (-((p.x + 360.0) / 300.0).powi(2) - ((v - 0.75) / 0.25).powi(2)).exp();
        mix(
            shade(rgb(24, 24, 26), 0.9 + 0.2 * v + 0.05 * u),
            rgb(120, 124, 132),
            sheen * 0.3,
        )
    });
    let (fl, fr, bl, br) = (
        Vec2::new(-340.0, -190.0),
        Vec2::new(340.0, -190.0),
        Vec2::new(-300.0, 20.0),
        Vec2::new(300.0, 20.0),
    );
    burner(&mut s, fl, Vec2::new(150.0, 70.0), true);
    burner(&mut s, fr, Vec2::new(150.0, 70.0), true);
    burner(&mut s, bl, Vec2::new(115.0, 52.0), false);
    burner(&mut s, br, Vec2::new(115.0, 52.0), true);
    for (c, r) in [
        (fl, Vec2::new(150.0, 70.0)),
        (fr, Vec2::new(150.0, 70.0)),
        (bl, Vec2::new(115.0, 52.0)),
        (br, Vec2::new(115.0, 52.0)),
    ] {
        grate(&mut s, c, r);
    }
    frying_pan(
        &mut s,
        fl + Vec2::new(0.0, 32.0),
        Vec2::new(250.0, 120.0),
        Vec2::new(-720.0, -390.0),
    );
    egg(&mut s, fl + Vec2::new(-80.0, 40.0), 92.0, 1);
    egg(&mut s, fl + Vec2::new(85.0, 22.0), 88.0, 2);
    saucepan(
        &mut s,
        br + Vec2::new(0.0, 60.0),
        Vec2::new(170.0, 80.0),
        Vec2::new(620.0, 40.0),
    );
    steam(&mut s, br + Vec2::new(-30.0, 90.0), 1);
    steam(&mut s, br + Vec2::new(50.0, 80.0), 4);
    // Knobs along the front edge.
    for x in [-520.0, -400.0, 400.0, 520.0] {
        knob(&mut s, Vec2::new(x, -470.0), 26.0, 1.9);
    }
    s
}

// ---- the grill ---------------------------------------------------------------

fn backyard(s: &mut Shape) {
    // Sky and clouds.
    rect(
        s,
        Vec2::new(-HALF_W, 100.0),
        Vec2::new(HALF_W, TOP),
        4,
        12,
        |_, v, _| mix(rgb(206, 228, 246), rgb(110, 170, 232), v),
    );
    for (c, k) in [
        (Vec2::new(-700.0, 450.0), 1.0),
        (Vec2::new(250.0, 480.0), 0.8),
        (Vec2::new(900.0, 400.0), 0.9),
    ] {
        for i in 0..7u32 {
            let p = c + Vec2::new(
                (rand(i, 101) - 0.5) * 300.0 * k,
                (rand(i, 102) - 0.3) * 60.0 * k,
            );
            sheen(
                s,
                p,
                Vec2::new(110.0, 60.0) * k * (0.7 + 0.5 * rand(i, 103)),
                white(),
                0.55,
            );
        }
    }
    // Trees beyond the fence.
    for i in 0..12u32 {
        let x = -HALF_W + i as f32 * 230.0 + 60.0 * rand(i, 104);
        let c = Vec2::new(x, 250.0 + 40.0 * rand(i, 105));
        let r = 150.0 + 60.0 * rand(i, 106);
        blob(
            s,
            c,
            Vec2::new(r, r * 0.9),
            5,
            40,
            |a| 1.0 + 0.1 * (noise(Vec2::new(a * 3.0, i as f32), 107) - 0.5),
            |p, rr, _| {
                let leaf = fbm(p * 0.03, 108);
                let lightk = ((p - c).dot(Vec2::new(-0.5, 0.85)) / r * 0.5 + 0.5).clamp(0.0, 1.0);
                mix(
                    shade(
                        mix(rgb(40, 90, 40), rgb(110, 160, 70), lightk),
                        0.85 + 0.3 * leaf,
                    ),
                    rgb(150, 190, 200),
                    0.15 * (1.0 - rr),
                )
            },
        );
    }
    // Cedar fence.
    let cedar = rgb(178, 124, 84);
    let mut x = -HALF_W;
    let mut i = 0u32;
    while x < HALF_W {
        let w = 96.0;
        let tone = 0.88 + 0.16 * rand(i, 110);
        rect(
            s,
            Vec2::new(x + 3.0, -80.0),
            Vec2::new(x + w - 3.0, 250.0),
            3,
            40,
            |u, v, p| {
                let grain = noise(Vec2::new(p.x * 0.08, p.y * 0.008), 111 + i);
                lit(
                    cedar,
                    tone * (0.85 + 0.15 * grain) * (0.8 + 0.25 * v) * (0.92 + 0.08 * (1.0 - u)),
                )
            },
        );
        x += w;
        i += 1;
    }
    rect(
        s,
        Vec2::new(-HALF_W, 200.0),
        Vec2::new(HALF_W, 222.0),
        4,
        2,
        |_, v, _| shade(cedar, 0.7 + 0.3 * v),
    );
    // Lawn and a stone patio under the grill.
    rect(
        s,
        Vec2::new(-HALF_W, BOTTOM),
        Vec2::new(HALF_W, -60.0),
        60,
        30,
        |_, v, p| {
            let tuft = fbm(p * 0.02, 120);
            lit(
                mix(rgb(70, 130, 46), rgb(120, 170, 70), tuft * 0.6 + v * 0.3),
                0.85 + 0.2 * v,
            )
        },
    );
    shadow(s, Vec2::new(0.0, -80.0), Vec2::new(HALF_W, 30.0), 0.35);
    let patio = [
        Vec2::new(-1000.0, BOTTOM),
        Vec2::new(1000.0, BOTTOM),
        Vec2::new(780.0, -110.0),
        Vec2::new(-780.0, -110.0),
    ];
    patch(s, patio, 12, 6, |u, v, _| {
        let stone = rand((u * 12.0) as u32 + (v * 6.0) as u32 * 13, 121);
        shade(rgb(180, 172, 160), 0.8 + 0.2 * stone + 0.1 * v)
    });
}

/// A burger patty with grill marks.
pub fn patty(s: &mut Shape, c: Vec2, radii: Vec2, seed: u32, char_marks: Vec2) {
    shadow(s, c + Vec2::new(6.0, -radii.y * 0.5), radii * 1.05, 0.5);
    s.ellipse(c + Vec2::new(0.0, -radii.y * 0.25), radii, rgb(70, 38, 22));
    blob(
        s,
        c,
        radii,
        5,
        40,
        |a| 1.0 + 0.06 * (noise(Vec2::new(a * 2.0, 0.0), seed) - 0.5) * 2.0,
        |p, r, _| {
            let n = fbm(p * 0.08, seed);
            mix(
                shade(rgb(140, 84, 50), 0.8 + 0.4 * n),
                rgb(90, 50, 30),
                r.powi(3),
            )
        },
    );
    let d = char_marks.normalize_or_zero();
    for k in -2..=2 {
        let o = d.perp() * k as f32 * radii.x * 0.32;
        let a = c + o - d * radii.x * 0.75;
        let b = c + o + d * radii.x * 0.75;
        let clip = 1.0 - (k as f32 * 0.32).powi(2);
        soft_line(
            s,
            &[
                c + (a - c) * Vec2::new(clip, clip * 0.5).max(Vec2::splat(0.3)),
                c + (b - c) * Vec2::new(clip, clip * 0.5).max(Vec2::splat(0.3)),
            ],
            8.0,
            3.0,
            rgba(40, 20, 10, 0.75),
        );
    }
    sheen(
        s,
        c + Vec2::new(-radii.x * 0.3, radii.y * 0.3),
        radii * 0.35,
        white(),
        0.15,
    );
}

/// A corn cob with kernels and charred spots.
pub fn corn(s: &mut Shape, a: Vec2, b: Vec2, w: f32, seed: u32) {
    corn_charred(s, a, b, w, seed, 1.0);
}

/// A corn cob part way through grilling: `amount` 0 fresh and pale, 1
/// golden with charred spots (each turn on the grill chars a bit more).
pub fn corn_charred(s: &mut Shape, a: Vec2, b: Vec2, w: f32, seed: u32, amount: f32) {
    let len = a.distance(b);
    // Four vertices per kernel each way, so the rows read as kernels.
    let kernel_len = 15.0;
    let path = smooth(&[a, b], (len / kernel_len * 4.0) as usize);
    let shadow_path: Vec<Vec2> = path
        .iter()
        .map(|p| *p + Vec2::new(10.0, -w * 0.4))
        .collect();
    tube(
        s,
        &shadow_path,
        4,
        |t| w * rounded(t, 6),
        |_, side| Color::srgba(0.1, 0.06, 0.03, 0.35 * (1.0 - side.abs())),
    );
    let rows = 5.0;
    tube(
        s,
        &path,
        (rows * 2.0 * 4.0) as usize,
        |t| w * rounded(t, 6),
        |t, side| {
            // Kernels in staggered rows: bright domes, dark seams between.
            let row = (side + 1.0) * rows;
            let stagger = if (row.floor() as i32) % 2 == 0 {
                0.0
            } else {
                0.5
            };
            let fr = row.fract();
            let fc = (t * len / kernel_len + stagger).fract();
            let dome = ((fr * std::f32::consts::PI).sin() * (fc * std::f32::consts::PI).sin())
                .max(0.0)
                .powf(0.6);
            let char_spot = (fbm(Vec2::new(t * len * 0.03, side * 1.5), seed)
                - (0.6 + 0.25 * (1.0 - amount)))
                .max(0.0)
                * 4.0
                * amount;
            let c = mix(
                mix(rgb(196, 170, 70), rgb(150, 96, 18), amount),
                mix(rgb(255, 238, 140), rgb(255, 214, 80), amount),
                dome,
            );
            let c = mix(c, rgb(255, 240, 170), dome.powi(6) * 0.5);
            cyl(
                mix(c, rgb(60, 34, 14), (char_spot * dome).min(0.85)),
                side,
                0.0,
            )
        },
    );
}

/// A fresh corn cob, pale and even (before the grill).
pub fn corn_fresh(s: &mut Shape, a: Vec2, b: Vec2, w: f32) {
    let len = a.distance(b);
    let kernel_len = 15.0;
    let path = smooth(&[a, b], (len / kernel_len * 4.0) as usize);
    let shadow_path: Vec<Vec2> = path
        .iter()
        .map(|p| *p + Vec2::new(10.0, -w * 0.4))
        .collect();
    tube(
        s,
        &shadow_path,
        4,
        |t| w * rounded(t, 6),
        |_, side| Color::srgba(0.1, 0.06, 0.03, 0.35 * (1.0 - side.abs())),
    );
    let rows = 5.0;
    tube(
        s,
        &path,
        (rows * 2.0 * 4.0) as usize,
        |t| w * rounded(t, 6),
        |t, side| {
            let row = (side + 1.0) * rows;
            let stagger = if (row.floor() as i32) % 2 == 0 {
                0.0
            } else {
                0.5
            };
            let dome = ((row.fract() * std::f32::consts::PI).sin()
                * (((t * len / kernel_len + stagger).fract()) * std::f32::consts::PI).sin())
            .max(0.0)
            .powf(0.6);
            cyl(mix(rgb(196, 170, 70), rgb(255, 238, 140), dome), side, 0.0)
        },
    );
}

/// A glass jar of sugar with a cork lid, about 150 tall, centred.
pub fn sugar_jar(s: &mut Shape) {
    shadow(s, Vec2::new(8.0, -78.0), Vec2::new(60.0, 12.0), 0.4);
    jar(
        s,
        Vec2::new(0.0, -75.0),
        Vec2::new(110.0, 150.0),
        rgb(250, 248, 244),
        9,
    );
}

/// A skewer of peppers, onion and mushrooms.
// (The first art review's whole-grill scene and its pieces: kept for a
// skewer to come; the stations now draw each cook's own grill.)
#[allow(dead_code)]
pub fn skewer(s: &mut Shape, a: Vec2, b: Vec2) {
    let d = (b - a).normalize_or_zero();
    shadow(
        s,
        (a + b) * 0.5 + Vec2::new(10.0, -26.0),
        Vec2::new(a.distance(b) * 0.5, 22.0),
        0.35,
    );
    tube(
        s,
        &[a - d * 40.0, b + d * 30.0],
        4,
        |_| 8.0,
        |_, side| cyl(rgb(210, 180, 130), side, 0.2),
    );
    let pieces = [
        rgb(220, 40, 30),
        rgb(240, 230, 210),
        rgb(60, 140, 40),
        rgb(170, 120, 80),
        rgb(250, 190, 30),
        rgb(220, 40, 30),
    ];
    for (i, col) in pieces.into_iter().enumerate() {
        let c = a + (b - a) * (i as f32 + 0.5) / pieces.len() as f32;
        let sz = Vec2::new(26.0, 32.0);
        let pts = Shape::rounded_rect_points(c, sz * 2.0, 18.0);
        s.poly_with(&pts, |p| {
            let k = ((p - c).dot(Vec2::new(-0.5, 0.8)) / sz.x * 0.5 + 0.5).clamp(0.0, 1.0);
            mix(shade(col, 0.6), shade(col, 1.1), k)
        });
        soft_line(
            s,
            &[c - Vec2::new(18.0, 12.0), c + Vec2::new(18.0, 12.0)],
            5.0,
            2.0,
            rgba(40, 20, 10, 0.55),
        );
    }
}

/// A burger bun on a plate.
#[allow(dead_code)]
fn bun(s: &mut Shape, c: Vec2, r: f32, seed: u32) {
    shadow(
        s,
        c + Vec2::new(4.0, -r * 0.4),
        Vec2::new(r * 1.05, r * 0.4),
        0.4,
    );
    disc(s, c, Vec2::new(r, r * 0.62), 5, |p, rr, _| {
        let k = ((p - c).dot(Vec2::new(-0.5, 0.85)) / r * 0.5 + 0.5).clamp(0.0, 1.0);
        mix(
            mix(rgb(170, 100, 40), rgb(236, 170, 90), k),
            rgb(150, 80, 30),
            rr.powi(4) * 0.5,
        )
    });
    for i in 0..12u32 {
        let a = rand(i, seed) * std::f32::consts::TAU;
        let rr = 0.7 * rand(i, seed + 1).sqrt();
        let p = c + Vec2::new(a.cos() * r, a.sin() * r * 0.62) * rr;
        s.ellipse(p, Vec2::new(4.0, 2.4), rgb(250, 240, 210));
    }
}

/// Where the grill's serving plate is (the buns wait there).
#[allow(dead_code)]
pub const GRILL_PLATE: Vec2 = Vec2::new(-860.0, -110.0);

/// Grill view: a backyard gas grill, lid up, over glowing coals (`food`:
/// burgers, corn and a skewer on it).
#[allow(dead_code)]
pub fn grill_scene(food: bool) -> Shape {
    let mut s = Shape::new();
    backyard(&mut s);
    let rim = [
        Vec2::new(-700.0, -330.0),
        Vec2::new(700.0, -330.0),
        Vec2::new(600.0, 90.0),
        Vec2::new(-600.0, 90.0),
    ];
    shadow(&mut s, Vec2::new(30.0, -520.0), Vec2::new(820.0, 80.0), 0.5);
    // The open lid behind the firebox: its sooty inside face.
    let lid: Vec<Vec2> = (0..=32)
        .map(|i| {
            let a = i as f32 / 32.0 * std::f32::consts::PI;
            Vec2::new(a.cos() * 620.0, 80.0 + a.sin() * 300.0)
        })
        .collect();
    s.poly(&grow(&lid, 16.0), rgb(30, 30, 32));
    s.poly_with(&lid, |p| {
        let soot = fbm(p * 0.01, 130);
        shade(
            rgb(64, 62, 60),
            0.6 + 0.5 * soot + 0.3 * ((p.y - 80.0) / 300.0),
        )
    });
    // Side shelves.
    for side in [-1.0, 1.0] {
        let x0 = side * 700.0;
        let shelf = [
            Vec2::new(x0, -250.0),
            Vec2::new(x0 + side * 360.0, -250.0),
            Vec2::new(x0 + side * 320.0, 0.0),
            Vec2::new(x0 - side * 70.0, 0.0),
        ];
        let shelf = if side < 0.0 {
            [shelf[1], shelf[0], shelf[3], shelf[2]]
        } else {
            shelf
        };
        patch(&mut s, shelf, 20, 10, |_, v, p| {
            lit(brushed(rgb(196, 200, 206), p, 131), 0.82 + 0.2 * v)
        });
        let front = [
            shelf[0] + Vec2::new(0.0, -22.0),
            shelf[1] + Vec2::new(0.0, -22.0),
            shelf[1],
            shelf[0],
        ];
        patch(&mut s, front, 4, 2, |_, v, _| {
            shade(rgb(140, 144, 150), 0.7 + 0.3 * v)
        });
    }
    // Buns waiting on a plate.
    let plate = GRILL_PLATE;
    shadow(
        &mut s,
        plate + Vec2::new(10.0, -12.0),
        Vec2::new(150.0, 60.0),
        0.4,
    );
    disc(&mut s, plate, Vec2::new(140.0, 56.0), 4, |_, r, _| {
        mix(
            rgb(250, 250, 250),
            rgb(210, 214, 220),
            (r - 0.6).max(0.0) * 2.5,
        )
    });
    bun(&mut s, plate + Vec2::new(-50.0, 6.0), 60.0, 140);
    bun(&mut s, plate + Vec2::new(54.0, 0.0), 58.0, 150);
    // Tongs on the right shelf.
    for o in [0.0, 14.0] {
        tube(
            &mut s,
            &[Vec2::new(780.0 + o, -200.0), Vec2::new(1000.0, -60.0 + o)],
            4,
            |_| 12.0,
            |_, side| cyl(rgb(190, 194, 200), side, 0.8),
        );
    }
    // The firebox rim and the coal bed.
    s.poly(&grow(&rim, 34.0), rgb(26, 26, 28));
    let rim_out = grow(&rim, 30.0);
    s.poly_with(&rim_out, |p| {
        shade(rgb(46, 46, 50), 0.7 + 0.5 * ((p.y + 330.0) / 420.0))
    });
    patch(&mut s, rim, 90, 48, |u, v, _| {
        let q = Vec2::new(u * 30.0, v * 14.0);
        let heat = fbm(q, 140);
        let lump = noise(q * 2.4, 141);
        let t = (heat * 0.9 + lump * 0.35 - 0.2).clamp(0.0, 1.0);
        let ash = mix(rgb(80, 74, 70), rgb(30, 26, 24), lump);
        let ember = if t < 0.45 {
            ash
        } else if t < 0.62 {
            mix(ash, rgb(170, 30, 8), (t - 0.45) / 0.17)
        } else if t < 0.8 {
            mix(rgb(170, 30, 8), rgb(255, 110, 20), (t - 0.62) / 0.18)
        } else {
            mix(rgb(255, 110, 20), rgb(255, 210, 110), (t - 0.8) / 0.2)
        };
        shade(ember, 0.75 + 0.3 * v)
    });
    sheen(
        &mut s,
        Vec2::new(0.0, -120.0),
        Vec2::new(700.0, 240.0),
        rgb(255, 120, 40),
        0.15,
    );
    // The grate: bars running front to back.
    for k in 0..24 {
        let u = (k as f32 + 0.5) / 24.0;
        let a = at(&rim, u, 0.0);
        let b = at(&rim, u, 1.0);
        tube(
            &mut s,
            &[a, b],
            4,
            |t| 15.0 - 4.0 * t,
            |t, side| {
                let hot = (fbm(Vec2::new(u * 30.0, t * 14.0), 140) - 0.55).max(0.0) * 2.0;
                cyl(mix(rgb(60, 58, 58), rgb(140, 70, 40), hot), side, 0.3)
            },
        );
    }
    if food {
        patty(
            &mut s,
            Vec2::new(-360.0, -90.0),
            Vec2::new(115.0, 62.0),
            150,
            Vec2::new(1.0, 0.45),
        );
        patty(
            &mut s,
            Vec2::new(-110.0, -190.0),
            Vec2::new(120.0, 64.0),
            151,
            Vec2::new(1.0, 0.45),
        );
        patty(
            &mut s,
            Vec2::new(-340.0, -250.0),
            Vec2::new(118.0, 63.0),
            152,
            Vec2::new(1.0, 0.45),
        );
        corn(
            &mut s,
            Vec2::new(120.0, -30.0),
            Vec2::new(470.0, 10.0),
            70.0,
            160,
        );
        corn(
            &mut s,
            Vec2::new(150.0, -140.0),
            Vec2::new(520.0, -110.0),
            72.0,
            161,
        );
        skewer(&mut s, Vec2::new(160.0, -260.0), Vec2::new(520.0, -230.0));
    }
    // Smoke drifting up.
    for (i, x) in [-300.0, 40.0, 340.0].into_iter().enumerate() {
        for j in 0..6u32 {
            let t = j as f32 / 5.0;
            let p = Vec2::new(x + 60.0 * (t * 4.0 + i as f32).sin(), 40.0 + t * 380.0);
            sheen(
                &mut s,
                p,
                Vec2::splat(60.0 + 70.0 * t),
                rgb(230, 230, 236),
                0.14 * (1.0 - t * 0.6),
            );
        }
    }
    // The grill's front panel with burner knobs.
    let face = [
        Vec2::new(-734.0, -460.0),
        Vec2::new(734.0, -460.0),
        Vec2::new(734.0, -364.0),
        Vec2::new(-734.0, -364.0),
    ];
    patch(&mut s, face, 40, 10, |_, v, p| {
        lit(brushed(rgb(190, 194, 200), p, 170), 0.7 + 0.25 * v)
    });
    for k in 0..4 {
        knob(
            &mut s,
            Vec2::new(-330.0 + k as f32 * 220.0, -412.0),
            30.0,
            1.2 + k as f32 * 0.4,
        );
    }
    rect(
        &mut s,
        Vec2::new(-700.0, BOTTOM),
        Vec2::new(700.0, -460.0),
        10,
        4,
        |u, v, _| shade(rgb(40, 40, 44), 0.7 + 0.3 * v + 0.15 * (1.0 - u)),
    );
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
    fn scenes_are_finite() {
        for s in [
            board_scene(),
            oven_scene(true),
            oven_glass(),
            stove_scene(),
            grill_scene(true),
            kitchen(30.0, -430.0),
            griddle(),
            griddle_accent(Color::WHITE),
            picnic_table(),
            counter_scene(),
            yard(),
            grill_cart(),
            grill_accent(Color::WHITE),
        ] {
            assert!(finite(&s));
            assert!(s.pos.len() < 200_000, "{} vertices", s.pos.len());
        }
    }
}
