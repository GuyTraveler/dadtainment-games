//! Bounce House: each player has their own big trampoline (padded frame,
//! springs, a safety net behind, legs on the grass) with three toys on it,
//! and a row of dim stars up in the sky over it. Jump, and the mat dips
//! under you and springs back, launching your toys in big arcs; jump
//! again as they land and they go higher ("Higher!", "Super high!", up to
//! MAX_COMBO), and two players jumping together send everyone's toys up
//! extra high. A toy that reaches a star lights it; the bouncy-castle
//! tower beside each trampoline lights up as high as its toys fly. Light
//! every star and a new row comes. Hands can tap a toy in the air too.
//! A round is short (30 s, the last 5 counted out); when time's up every
//! toy goes up in one last big "Hooray!" bounce.
//!
//! Someone playing alone gets the whole screen: one big trampoline in the
//! middle (five toys, a longer row of stars, a tower at each edge), not a
//! second, empty one. The layout changes only between rounds.
//!
//! Everything is built once and moved by transforms (the mat's dip is a
//! scale), so a frame only sends transforms.

use dadtainment_sdk::protocol::GESTURE_JUMP;
use dadtainment_sdk::ui::{cream, gold, ink, z};
use dadtainment_sdk::{
    Color, Ctx, MeshId, Node, Shape, Tf, Vec2, ellipse_points, landmark as lm, mix, shade, star,
};

use crate::{MAX_PLAYERS, body_x};

/// A trampoline's mat: its half width and (seen from a little above) half
/// depth, and the height of its centre.
const RX: f32 = 260.0;
const RY: f32 = 44.0;
const MAT_Y: f32 = -360.0;
/// The safety net's height over the mat.
const NET_H: f32 = 300.0;
const TOY_R: f32 = 42.0;
/// Toys per trampoline (one player's big trampoline: TOYS_SOLO).
const TOYS: usize = 3;
const TOYS_SOLO: usize = 5;
/// One player's trampoline: in the middle, this much bigger.
const SOLO_SIZE: f32 = 1.5;
/// On the title, the trampolines are set out again this long after the
/// players seated change between one and two.
const RELAYOUT_SECS: f32 = 0.6;

/// One player (or nobody seated yet): one big trampoline.
fn solo(ctx: &Ctx) -> bool {
    ctx.player_count() <= 1
}
const GRAVITY: f32 = 1500.0;
/// A jump sends the toys on the jumper's mat up this fast, plus
/// COMBO_BOOST per bounce in a row (a jump within COMBO_WINDOW of the toy
/// landing), plus TEAM_BOOST when two players jump within TEAM_WINDOW.
/// (Base: about halfway to the stars; a third bounce in a row, or jumping
/// together, reaches them.)
const BOUNCE: f32 = 1150.0;
const COMBO_BOOST: f32 = 150.0;
const MAX_COMBO: u32 = 4;
const COMBO_WINDOW: f32 = 1.6;
const TEAM_BOOST: f32 = 250.0;
const TEAM_WINDOW: f32 = 0.45;
/// A toy this close over the mat is launched by a jump.
const ON_MAT: f32 = 60.0;
/// The mat: a jump kicks it down this fast, a spring brings it back; it
/// sags this much under someone standing on it. The toys leave as it
/// springs back up (LAUNCH_DELAY after the jump).
const KICK: f32 = 700.0;
const SPRING_K: f32 = 260.0;
const SPRING_C: f32 = 10.0;
const SAG: f32 = 7.0;
const MAX_DIP: f32 = 70.0;
const LAUNCH_DELAY: f32 = 0.09;
/// Stars per trampoline (one player's: STARS_SOLO), how far apart, and
/// how high.
const STARS_PER: usize = 3;
const STARS_SOLO: usize = 5;
const STAR_SPREAD: f32 = 165.0;
const STAR_Y: f32 = 330.0;
const STAR_R: f32 = 44.0;
/// The tower's lights (a height meter beside each trampoline).
const LIGHTS: usize = 7;
/// Trail dots behind a fast toy.
const TRAIL: usize = 6;
const TRAIL_EVERY: f32 = 0.035;
/// A big launch gives the trampolines and towers one soft dip down and
/// back (pixels; a single smooth bob, never a rapid shake: visual
/// stability).
const SHAKE: f32 = 4.0;
/// Autoplay (simulator bots don't jump): a jump this often.
const AUTO_JUMP: f32 = 0.8;

struct Toy {
    /// The toy's root (squash and stretch, unrotated) and its picture
    /// (spinning).
    root: Node,
    pic: Node,
    trail: [Node; TRAIL],
    trail_on: bool,
    /// Recent positions (newest first) and since the last was taken.
    path: [Vec2; TRAIL],
    path_t: f32,
    tramp: usize,
    pos: Vec2,
    vel: Vec2,
    rot: f32,
    combo: u32,
    landed: f32,
    in_air: bool,
    /// Landing squash (1 just landed, fading).
    squash: f32,
    by: Option<usize>,
    tap_cooldown: f32,
}

struct Target {
    node: Node,
    pos: Vec2,
    tramp: usize,
    lit: bool,
}

/// A bouncy-castle tower by the screen's edge, and its lights.
struct Tower {
    node: Node,
    x: f32,
    lights: Vec<Node>,
}

struct Tramp {
    /// The mat's centre across, and its size (1: a trampoline each; one
    /// player gets one big trampoline in the middle).
    x: f32,
    s: f32,
    back: Node,
    mat: Node,
    front: Node,
    /// Its tower (one player: a tower at each edge, both its own).
    towers: Vec<Tower>,
    lit: usize,
    /// The mat's dip (down) and its speed.
    dip: f32,
    dip_v: f32,
    /// How high its toys flew lately (0..1, falling slowly).
    level: f32,
}

/// A word floating up over a trampoline ("Higher!").
struct Word {
    node: Node,
    pos: Vec2,
    colour: Color,
    age: f32,
}

/// What a frame did.
#[derive(Default)]
pub struct Events {
    /// Stars lit: by whom, where.
    pub stars: Vec<(Option<usize>, Vec2)>,
    pub super_bounce: bool,
    pub all_lit: bool,
    /// The biggest launch this frame (1..=MAX_COMBO, +1 together), for the
    /// boing's pitch.
    pub boing: Option<u32>,
    /// Sparkle bursts (big launches, a full row).
    pub bursts: Vec<Vec2>,
}

pub struct Bounce {
    toy_meshes: Vec<MeshId>,
    trail_mesh: MeshId,
    star_dim: MeshId,
    star_lit: MeshId,
    back_mesh: MeshId,
    mat_mesh: MeshId,
    front_mesh: MeshId,
    tower_mesh: MeshId,
    light_dim: [MeshId; 2],
    light_lit: [MeshId; 2],
    toys: Vec<Toy>,
    targets: Vec<Target>,
    tramps: Vec<Tramp>,
    words: Vec<Word>,
    /// Words ("Sky high!") pop up only while this is on (the round itself:
    /// never over the card, the results or the count-in).
    pub words_on: bool,
    /// Launches waiting for their mat to spring back: (when, trampoline,
    /// who, together).
    pending: Vec<(f32, usize, Option<usize>, bool)>,
    shake: f32,
    /// When each player last jumped.
    jumped: [f32; MAX_PLAYERS],
    auto: f32,
    auto_slot: usize,
    /// A new row of stars after the last is lit, at this time.
    new_row_at: Option<f32>,
    row: u32,
    seed: u32,
    /// After the round's finale: toys fly, stars don't light.
    celebrating: bool,
    /// How long the players seated have wanted the other layout (one
    /// big trampoline or two), on the title.
    relayout: f32,
}

fn outlined_ball(s: &mut Shape, c: Vec2, r: f32, colour: Color) {
    s.circle(c, r + 5.0, ink());
    s.ellipse_with(c, Vec2::splat(r), |p| {
        let light = c + Vec2::new(-0.35, 0.4) * r;
        mix(
            mix(colour, Color::WHITE, 0.3),
            shade(colour, 0.85),
            ((p - light).length() / (1.5 * r)).clamp(0.0, 1.0),
        )
    });
}

/// The toys, about TOY_R in radius: a beach ball, a duck, a teddy, a
/// ring, a block, a ball.
fn toy_shapes() -> Vec<Shape> {
    let r = TOY_R;
    // A beach ball: coloured wedges, a white cap.
    let mut ball = Shape::new();
    ball.circle(Vec2::ZERO, r + 5.0, ink());
    let colours = [
        Color::srgb(1.0, 0.2, 0.25),
        Color::WHITE,
        Color::srgb(0.1, 0.55, 1.0),
        Color::WHITE,
        Color::srgb(1.0, 0.8, 0.0),
        Color::WHITE,
    ];
    for (k, c) in colours.iter().enumerate() {
        let a0 = k as f32 * std::f32::consts::TAU / 6.0;
        let pts: Vec<Vec2> = std::iter::once(Vec2::ZERO)
            .chain(
                (0..=6).map(|i| Vec2::from_angle(a0 + i as f32 * std::f32::consts::TAU / 36.0) * r),
            )
            .collect();
        ball.poly(&pts, *c);
    }
    ball.circle(Vec2::ZERO, r * 0.22, Color::WHITE);
    ball.ellipse(
        Vec2::new(-r * 0.35, r * 0.4),
        Vec2::new(r * 0.2, r * 0.12),
        Color::srgba(1.0, 1.0, 1.0, 0.7),
    );
    // A rubber duck.
    let mut duck = Shape::new();
    let yellow = Color::srgb(1.0, 0.84, 0.05);
    duck.ellipse(
        Vec2::new(0.0, -r * 0.2),
        Vec2::new(r + 5.0, r * 0.62 + 5.0),
        ink(),
    );
    duck.circle(Vec2::new(-r * 0.3, r * 0.42), r * 0.48 + 5.0, ink());
    duck.ellipse(Vec2::new(0.0, -r * 0.2), Vec2::new(r, r * 0.62), yellow);
    duck.circle(Vec2::new(-r * 0.3, r * 0.42), r * 0.48, yellow);
    duck.poly(
        &[
            Vec2::new(-r * 0.72, r * 0.45),
            Vec2::new(-r * 1.15, r * 0.32),
            Vec2::new(-r * 0.72, r * 0.22),
        ],
        Color::srgb(1.0, 0.45, 0.05),
    );
    duck.circle(Vec2::new(-r * 0.4, r * 0.55), r * 0.09, ink());
    duck.ellipse(
        Vec2::new(r * 0.2, -r * 0.08),
        Vec2::new(r * 0.45, r * 0.2),
        shade(yellow, 0.85),
    );
    // A teddy bear's face.
    let mut teddy = Shape::new();
    let brown = Color::srgb(0.75, 0.45, 0.2);
    for (c, d) in [(ink(), 5.0), (brown, 0.0)] {
        teddy.circle(Vec2::new(-r * 0.62, r * 0.62), r * 0.32 + d, c);
        teddy.circle(Vec2::new(r * 0.62, r * 0.62), r * 0.32 + d, c);
        teddy.circle(Vec2::ZERO, r + d, c);
    }
    teddy.ellipse(
        Vec2::new(0.0, -r * 0.3),
        Vec2::new(r * 0.42, r * 0.3),
        Color::srgb(0.95, 0.8, 0.6),
    );
    teddy.ellipse(
        Vec2::new(0.0, -r * 0.18),
        Vec2::new(r * 0.13, r * 0.09),
        ink(),
    );
    teddy.circle(Vec2::new(-r * 0.35, r * 0.15), r * 0.1, ink());
    teddy.circle(Vec2::new(r * 0.35, r * 0.15), r * 0.1, ink());
    // A swim ring.
    let mut ring = Shape::new();
    let outer = ellipse_points(Vec2::ZERO, Vec2::splat(r + 5.0), 36);
    ring.poly(&outer, ink());
    let segs = ellipse_points(Vec2::ZERO, Vec2::splat(r), 36);
    for k in 0..36 {
        let c = if (k / 6) % 2 == 0 {
            Color::srgb(1.0, 0.3, 0.45)
        } else {
            Color::WHITE
        };
        ring.poly(&[Vec2::ZERO, segs[k], segs[(k + 1) % 36]], c);
    }
    ring.circle(Vec2::ZERO, r * 0.45 + 5.0, ink());
    ring.circle(Vec2::ZERO, r * 0.45, Color::srgb(0.55, 0.85, 1.0));
    // A letter block.
    let mut block = Shape::new();
    block.rounded_rect(Vec2::ZERO, Vec2::splat(r * 1.7 + 10.0), 14.0, ink(), ink());
    block.rounded_rect(
        Vec2::ZERO,
        Vec2::splat(r * 1.7),
        10.0,
        Color::srgb(0.25, 0.8, 0.35),
        Color::srgb(0.12, 0.6, 0.25),
    );
    block.rounded_rect(
        Vec2::ZERO,
        Vec2::splat(r * 1.15),
        8.0,
        Color::WHITE,
        Color::srgb(0.9, 0.95, 0.9),
    );
    star(
        &mut block,
        Vec2::ZERO,
        r * 0.45,
        Color::srgb(1.0, 0.75, 0.0),
    );
    let mut beach = Shape::new();
    outlined_ball(&mut beach, Vec2::ZERO, r, Color::srgb(0.65, 0.35, 1.0));
    beach.ellipse(
        Vec2::new(-r * 0.35, r * 0.4),
        Vec2::new(r * 0.2, r * 0.12),
        Color::srgba(1.0, 1.0, 1.0, 0.75),
    );
    vec![ball, duck, teddy, ring, block, beach]
}

/// Diagonal net lines (both ways) clipped to a rectangle.
fn net(s: &mut Shape, lo: Vec2, hi: Vec2, step: f32, width: f32, color: Color) {
    let size = hi - lo;
    let mut k = -size.y;
    while k < size.x {
        for dir in [1.0f32, -1.0] {
            // The line x = k + t (dir 1) or x = size.x - k - t, y = t, for
            // t where x stays inside (the same range either way).
            let (t0, t1) = ((-k).max(0.0), (size.x - k).min(size.y));
            let x_at = |t: f32| if dir > 0.0 { k + t } else { size.x - k - t };
            if t1 > t0 {
                s.line(
                    lo + Vec2::new(x_at(t0), t0),
                    lo + Vec2::new(x_at(t1), t1),
                    width,
                    color,
                );
            }
        }
        k += step;
    }
}

/// The pad ring's band between two ellipses, for angles a0..a1, in
/// stripes.
fn pad_band(
    s: &mut Shape,
    inner: Vec2,
    outer: Vec2,
    a0: f32,
    a1: f32,
    segs: usize,
    colours: [Color; 2],
) {
    for k in 0..segs {
        let (u0, u1) = (
            a0 + (a1 - a0) * k as f32 / segs as f32,
            a0 + (a1 - a0) * (k + 1) as f32 / segs as f32,
        );
        let p = |a: f32, r: Vec2| Vec2::new(a.cos() * r.x, a.sin() * r.y);
        let c = colours[(k / 2) % 2];
        // Lit along the top of the tube.
        let (top, bottom) = (mix(c, Color::WHITE, 0.25), shade(c, 0.78));
        s.quad(
            [p(u0, outer), p(u1, outer), p(u1, inner), p(u0, inner)],
            [top, top, bottom, bottom],
        );
    }
}

/// Everything behind the mat (behind the players too): the net and its
/// poles, the legs, the back of the padded frame, the springs.
fn back_shape() -> Shape {
    let mut s = Shape::new();
    let pole_x = RX + 22.0;
    // The net: a faint panel with a diamond mesh and a top rope.
    let lo = Vec2::new(-pole_x, RY * 0.2);
    let hi = Vec2::new(pole_x, NET_H);
    s.quad(
        [Vec2::new(lo.x, hi.y), hi, Vec2::new(hi.x, lo.y), lo],
        [
            Color::srgba(1.0, 1.0, 1.0, 0.1),
            Color::srgba(1.0, 1.0, 1.0, 0.1),
            Color::srgba(1.0, 1.0, 1.0, 0.18),
            Color::srgba(1.0, 1.0, 1.0, 0.18),
        ],
    );
    net(&mut s, lo, hi, 46.0, 2.5, Color::srgba(1.0, 1.0, 1.0, 0.38));
    s.capsule(
        Vec2::new(-pole_x, NET_H - 10.0),
        Vec2::new(pole_x, NET_H - 10.0),
        12.0,
        ink(),
    );
    s.capsule(
        Vec2::new(-pole_x, NET_H - 10.0),
        Vec2::new(pole_x, NET_H - 10.0),
        6.0,
        Color::WHITE,
    );
    // The poles: foam-padded, striped, with a ball on top.
    for side in [-1.0f32, 1.0] {
        let x = side * pole_x;
        s.capsule(
            Vec2::new(x, -RY * 0.4),
            Vec2::new(x, NET_H + 10.0),
            30.0,
            ink(),
        );
        s.capsule(
            Vec2::new(x, -RY * 0.4),
            Vec2::new(x, NET_H + 10.0),
            20.0,
            Color::srgb(0.15, 0.55, 1.0),
        );
        for k in 0..4 {
            let y = 40.0 + k as f32 * 70.0;
            s.line(
                Vec2::new(x, y),
                Vec2::new(x, y + 24.0),
                20.0,
                Color::srgb(1.0, 0.85, 0.2),
            );
        }
        s.line(
            Vec2::new(x - 4.0, -RY * 0.2),
            Vec2::new(x - 4.0, NET_H),
            4.0,
            Color::srgba(1.0, 1.0, 1.0, 0.45),
        );
        outlined_ball(
            &mut s,
            Vec2::new(x, NET_H + 26.0),
            17.0,
            Color::srgb(1.0, 0.3, 0.4),
        );
    }
    // The legs: bent steel, from under the frame down to the grass.
    for x in [-RX * 0.72, 0.0, RX * 0.72] {
        for (a, b) in [
            (
                Vec2::new(x - 34.0, -RY - 10.0),
                Vec2::new(x - 54.0, -RY - 150.0),
            ),
            (
                Vec2::new(x + 34.0, -RY - 10.0),
                Vec2::new(x + 54.0, -RY - 150.0),
            ),
        ] {
            s.capsule(a, b, 20.0, ink());
            s.capsule(a, b, 11.0, Color::srgb(0.62, 0.66, 0.74));
        }
        s.capsule(
            Vec2::new(x - 56.0, -RY - 150.0),
            Vec2::new(x + 56.0, -RY - 150.0),
            18.0,
            ink(),
        );
        s.capsule(
            Vec2::new(x - 56.0, -RY - 150.0),
            Vec2::new(x + 56.0, -RY - 150.0),
            9.0,
            Color::srgb(0.5, 0.54, 0.62),
        );
    }
    // The padded frame (a full ring; its front is redrawn over the mat),
    // the spring band inside it, and the springs.
    s.ellipse(Vec2::ZERO, Vec2::new(RX + 40.0, RY + 27.0), ink());
    pad_band(
        &mut s,
        Vec2::new(RX + 14.0, RY + 9.0),
        Vec2::new(RX + 34.0, RY + 22.0),
        0.0,
        std::f32::consts::TAU,
        32,
        [Color::srgb(0.12, 0.5, 1.0), Color::srgb(1.0, 0.82, 0.1)],
    );
    s.ellipse(
        Vec2::ZERO,
        Vec2::new(RX + 14.0, RY + 9.0),
        Color::srgb(0.16, 0.17, 0.24),
    );
    for k in 0..40 {
        let a = k as f32 * std::f32::consts::TAU / 40.0;
        let d = Vec2::new(a.cos(), a.sin());
        let p = |r: f32| Vec2::new(d.x * (RX + r), d.y * (RY + r * 0.65));
        let mut prev = p(-4.0);
        for i in 1..=4 {
            let q = p(-4.0 + i as f32 * 4.5) + d.perp() * if i % 2 == 0 { -3.0 } else { 3.0 };
            s.line(prev, q, 2.5, Color::srgb(0.82, 0.86, 0.92));
            prev = q;
        }
    }
    s
}

/// The mat: a deep blue, lit in the middle, a stitched edge, a bright
/// target ring, a sheen.
fn mat_shape() -> Shape {
    let mut s = Shape::new();
    s.ellipse(Vec2::ZERO, Vec2::new(RX, RY), Color::WHITE);
    s.ellipse_with(Vec2::ZERO, Vec2::new(RX - 5.0, RY - 3.5), |p| {
        let d = (p / Vec2::new(RX, RY)).length();
        mix(
            Color::srgb(0.22, 0.3, 0.68),
            Color::srgb(0.05, 0.07, 0.22),
            d.clamp(0.0, 1.0),
        )
    });
    let ring = |s: &mut Shape, k: f32, w: f32, c: Color| {
        let outer = ellipse_points(Vec2::ZERO, Vec2::new(RX * k, RY * k), 48);
        let inner = ellipse_points(
            Vec2::ZERO,
            Vec2::new(RX * k - w, RY * k - w * RY / RX * 1.8),
            48,
        );
        for i in 0..48 {
            let j = (i + 1) % 48;
            s.quad([outer[i], outer[j], inner[j], inner[i]], [c; 4]);
        }
    };
    ring(&mut s, 0.82, 4.0, Color::srgba(1.0, 1.0, 1.0, 0.35));
    ring(&mut s, 0.42, 14.0, Color::srgb(1.0, 0.8, 0.15));
    s.ellipse(
        Vec2::ZERO,
        Vec2::new(RX * 0.16, RY * 0.16),
        Color::srgb(1.0, 0.35, 0.4),
    );
    s.ellipse(
        Vec2::new(-RX * 0.35, RY * 0.35),
        Vec2::new(RX * 0.3, RY * 0.18),
        Color::srgba(1.0, 1.0, 1.0, 0.12),
    );
    s
}

/// The front of the padded frame (over the mat and the players' feet).
fn front_shape() -> Shape {
    let mut s = Shape::new();
    let (a0, a1) = (std::f32::consts::PI, std::f32::consts::TAU);
    pad_band(
        &mut s,
        Vec2::new(RX + 34.0, RY + 22.0),
        Vec2::new(RX + 40.0, RY + 27.0),
        a0,
        a1,
        32,
        [ink(), ink()],
    );
    pad_band(
        &mut s,
        Vec2::new(RX + 8.0, RY + 5.0),
        Vec2::new(RX + 14.0, RY + 9.0),
        a0,
        a1,
        32,
        [ink(), ink()],
    );
    pad_band(
        &mut s,
        Vec2::new(RX + 14.0, RY + 9.0),
        Vec2::new(RX + 34.0, RY + 22.0),
        a0,
        a1,
        16,
        [Color::srgb(0.12, 0.5, 1.0), Color::srgb(1.0, 0.82, 0.1)],
    );
    // A shine along the tube.
    let shine = ellipse_points(Vec2::ZERO, Vec2::new(RX + 24.0, RY + 15.0), 64);
    for w in shine[34..62].windows(2) {
        s.line(w[0], w[1], 3.0, Color::srgba(1.0, 1.0, 1.0, 0.55));
    }
    s
}

/// A bouncy-castle tower (its lights are separate nodes): an ink column,
/// a blue ball on top, a flag.
fn tower_shape() -> Shape {
    let mut s = Shape::new();
    s.rounded_rect(Vec2::ZERO, Vec2::new(150.0, 860.0), 60.0, ink(), ink());
    s.rounded_rect(
        Vec2::ZERO,
        Vec2::new(138.0, 848.0),
        54.0,
        Color::srgb(0.95, 0.95, 1.0),
        Color::srgb(0.75, 0.78, 0.9),
    );
    outlined_ball(
        &mut s,
        Vec2::new(0.0, 460.0),
        60.0,
        Color::srgb(0.2, 0.6, 1.0),
    );
    s.poly(
        &[
            Vec2::new(-6.0, 515.0),
            Vec2::new(6.0, 515.0),
            Vec2::new(6.0, 590.0),
            Vec2::new(-6.0, 590.0),
        ],
        ink(),
    );
    s.poly(
        &[
            Vec2::new(6.0, 590.0),
            Vec2::new(70.0, 570.0),
            Vec2::new(6.0, 550.0),
        ],
        Color::srgb(1.0, 0.82, 0.1),
    );
    s
}

/// One of a tower's lights: a puffy segment, dim or lit (with a glow).
fn light_shape(c: Color, lit: bool) -> Shape {
    let mut s = Shape::new();
    let size = Vec2::new(122.0, 104.0);
    if lit {
        s.glow(
            Vec2::ZERO,
            size * 0.85,
            c.with_alpha(0.5),
            c.with_alpha(0.0),
        );
        s.rounded_rect(Vec2::ZERO, size, 40.0, mix(c, Color::WHITE, 0.35), c);
        s.ellipse(
            Vec2::new(-28.0, 24.0),
            Vec2::new(22.0, 12.0),
            Color::srgba(1.0, 1.0, 1.0, 0.7),
        );
    } else {
        let dull = mix(c, Color::srgb(0.6, 0.62, 0.75), 0.65);
        s.rounded_rect(
            Vec2::ZERO,
            size,
            40.0,
            mix(dull, Color::WHITE, 0.1),
            shade(dull, 0.85),
        );
    }
    s
}

impl Bounce {
    pub fn new(ctx: &mut Ctx) -> Self {
        let toy_meshes = toy_shapes().iter().map(|s| ctx.mesh(s, false)).collect();
        let mut dim = Shape::new();
        star(
            &mut dim,
            Vec2::ZERO,
            STAR_R + 6.0,
            Color::srgba(0.05, 0.1, 0.35, 0.55),
        );
        star(
            &mut dim,
            Vec2::ZERO,
            STAR_R,
            Color::srgba(1.0, 1.0, 1.0, 0.4),
        );
        let mut lit = Shape::new();
        lit.glow(
            Vec2::ZERO,
            Vec2::splat(STAR_R * 2.4),
            Color::srgba(1.0, 0.92, 0.45, 0.75),
            Color::srgba(1.0, 0.8, 0.3, 0.0),
        );
        star(&mut lit, Vec2::ZERO, STAR_R + 6.0, ink());
        star(&mut lit, Vec2::ZERO, STAR_R, gold());
        star(
            &mut lit,
            Vec2::new(-5.0, 7.0),
            STAR_R * 0.45,
            Color::srgb(1.0, 0.97, 0.75),
        );
        let mut trail = Shape::new();
        trail.glow(
            Vec2::ZERO,
            Vec2::splat(1.0),
            Color::srgba(1.0, 0.97, 0.75, 0.75),
            Color::srgba(1.0, 0.85, 0.4, 0.0),
        );
        let (red, yellow) = (Color::srgb(1.0, 0.25, 0.35), Color::srgb(1.0, 0.8, 0.1));
        Bounce {
            toy_meshes,
            trail_mesh: ctx.mesh(&trail, false),
            star_dim: ctx.mesh(&dim, false),
            star_lit: ctx.mesh(&lit, false),
            back_mesh: ctx.mesh(&back_shape(), false),
            mat_mesh: ctx.mesh(&mat_shape(), false),
            front_mesh: ctx.mesh(&front_shape(), false),
            tower_mesh: ctx.mesh(&tower_shape(), false),
            light_dim: [red, yellow].map(|c| ctx.mesh(&light_shape(c, false), false)),
            light_lit: [red, yellow].map(|c| ctx.mesh(&light_shape(c, true), false)),
            toys: Vec::new(),
            targets: Vec::new(),
            tramps: Vec::new(),
            words: Vec::new(),
            words_on: false,
            pending: Vec::new(),
            shake: 0.0,
            jumped: [-10.0; MAX_PLAYERS],
            auto: 0.0,
            auto_slot: 0,
            new_row_at: None,
            row: 0,
            seed: 4242,
            celebrating: false,
            relayout: 0.0,
        }
    }

    fn rand(&mut self) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }

    /// The trampolines, their towers and toys (kept from the title through
    /// the round), and a row of stars: two players have one each, under
    /// their seats' spots; one player (or nobody seated yet) has one big
    /// trampoline in the middle, with a tower at each edge: the whole
    /// screen is theirs, nothing set out for someone missing.
    pub fn show(&mut self, ctx: &mut Ctx) {
        if !self.tramps.is_empty() {
            return;
        }
        self.relayout = 0.0;
        let half = ctx.field() * 0.5;
        let spot = (ctx.field().x * 0.3).min(half.x - RX - 120.0);
        let layout: &[(f32, f32, &[f32])] = if solo(ctx) {
            &[(0.0, SOLO_SIZE, &[-1.0, 1.0])]
        } else {
            &[(-spot, 1.0, &[-1.0]), (spot, 1.0, &[1.0])]
        };
        for (k, &(x, s, sides)) in layout.iter().enumerate() {
            // (Towers scaled down to stay under the HUD's corners.)
            let towers = sides
                .iter()
                .map(|side| {
                    let x = side * (half.x - 62.0);
                    let node = ctx.spawn_mesh(
                        self.tower_mesh,
                        None,
                        Tf::at(x, -150.0, z::STAGE_FRONT + 1.0).scaled(0.72),
                    );
                    let lights = (0..LIGHTS)
                        .map(|i| {
                            let y = -400.0 + i as f32 * 120.0 + 60.0;
                            ctx.spawn_mesh(self.light_dim[i % 2], Some(node), Tf::at(0.0, y, 0.1))
                        })
                        .collect();
                    Tower { node, x, lights }
                })
                .collect();
            let back = ctx.spawn_mesh(
                self.back_mesh,
                None,
                Tf::at(x, MAT_Y, z::STAGE_FRONT + 2.0).scaled(s),
            );
            let mat = ctx.spawn_mesh(
                self.mat_mesh,
                None,
                Tf::at(x, MAT_Y, z::STAGE_FRONT + 2.5).scaled(s),
            );
            // The frame's front goes over the players' feet: they stand in it.
            let front = ctx.spawn_mesh(
                self.front_mesh,
                None,
                Tf::at(x, MAT_Y, z::AVATAR + 2.0).scaled(s),
            );
            self.tramps.push(Tramp {
                x,
                s,
                back,
                mat,
                front,
                towers,
                lit: 0,
                dip: 0.0,
                dip_v: 0.0,
                level: 0.0,
            });
            let toys = if layout.len() == 1 { TOYS_SOLO } else { TOYS };
            for i in 0..toys {
                let tx = x + (i as f32 - (toys as f32 - 1.0) * 0.5) * 150.0;
                let pos = Vec2::new(tx, MAT_Y + TOY_R);
                let root = ctx.spawn_empty(None, Tf::at_v(pos, z::EFFECT));
                let pic = ctx.spawn_mesh(
                    self.toy_meshes[(k * toys + i) % self.toy_meshes.len()],
                    Some(root),
                    Tf::at(0.0, 0.0, 0.0),
                );
                let trail = [(); TRAIL].map(|_| {
                    let n = ctx.spawn_mesh(
                        self.trail_mesh,
                        None,
                        Tf::at_v(pos, z::EFFECT - 0.5).scaled(TOY_R),
                    );
                    ctx.set_visible(n, false);
                    n
                });
                self.toys.push(Toy {
                    root,
                    pic,
                    trail,
                    trail_on: false,
                    path: [pos; TRAIL],
                    path_t: 0.0,
                    tramp: k,
                    pos,
                    vel: Vec2::ZERO,
                    rot: 0.0,
                    combo: 0,
                    landed: -10.0,
                    in_air: false,
                    squash: 0.0,
                    by: None,
                    tap_cooldown: 0.0,
                });
            }
        }
        self.new_row(ctx);
    }

    fn new_row(&mut self, ctx: &mut Ctx) {
        for s in self.targets.drain(..) {
            ctx.despawn(s.node);
        }
        // Each row a little higher or lower, so the stars aren't always in
        // one place.
        let lift = [0.0, -40.0, 30.0][self.row as usize % 3];
        self.row += 1;
        let n = if self.tramps.len() == 1 {
            STARS_SOLO
        } else {
            STARS_PER
        };
        let mid = (n as f32 - 1.0) * 0.5;
        for (k, t) in self.tramps.iter().enumerate() {
            for i in 0..n {
                // An arch over the mat, as wide as it (the middle highest);
                // one player's longer row zigzags so the stars aren't packed.
                let u = (i as f32 - mid) / mid;
                let zig = if n > STARS_PER && i % 2 == 1 {
                    70.0
                } else {
                    0.0
                };
                let pos = Vec2::new(
                    t.x + u * STAR_SPREAD * t.s,
                    STAR_Y + lift + 30.0 * (1.0 - u.abs()) - zig,
                );
                let node = ctx.spawn_mesh(self.star_dim, None, Tf::at_v(pos, z::EFFECT + 0.5));
                ctx.bot_target(node);
                self.targets.push(Target {
                    node,
                    pos,
                    tramp: k,
                    lit: false,
                });
            }
        }
    }

    pub fn clear(&mut self, ctx: &mut Ctx) {
        for t in self.toys.drain(..) {
            ctx.despawn(t.root);
            for n in t.trail {
                ctx.despawn(n);
            }
        }
        for s in self.targets.drain(..) {
            ctx.despawn(s.node);
        }
        for t in self.tramps.drain(..) {
            for n in [t.back, t.mat, t.front]
                .into_iter()
                .chain(t.towers.iter().map(|w| w.node))
            {
                ctx.despawn(n);
            }
        }
        for w in self.words.drain(..) {
            ctx.despawn(w.node);
        }
        self.pending.clear();
        self.new_row_at = None;
    }

    /// Between rounds only: sets the trampolines out again if the players
    /// seated now want the other layout (one big trampoline or two).
    /// On the title, only once they have for a moment (not for a seat
    /// lost for a blink); `now` (a round about to start): at once.
    /// During a round nothing moves: a second player who joins shares the
    /// big trampoline, and someone left alone bounces both.
    pub fn fit(&mut self, ctx: &mut Ctx, now: bool) {
        if self.tramps.is_empty() || (self.tramps.len() == 1) == solo(ctx) {
            self.relayout = 0.0;
            return;
        }
        self.relayout += ctx.dt();
        if now || self.relayout >= RELAYOUT_SECS {
            self.clear(ctx);
            self.show(ctx);
        }
    }

    /// A fresh row of stars for a new round.
    pub fn start_round(&mut self, ctx: &mut Ctx) {
        self.new_row_at = None;
        self.celebrating = false;
        self.new_row(ctx);
    }

    /// Time's up: every toy goes up in one last big bounce (it lights no
    /// more stars) and each trampoline cheers. Returns where to sparkle.
    pub fn finale(&mut self, ctx: &mut Ctx) -> Vec<Vec2> {
        self.celebrating = true;
        self.shake = 1.0;
        let speed = BOUNCE + TEAM_BOOST + COMBO_BOOST;
        for i in 0..self.toys.len() {
            let r = self.rand();
            let tr = &self.tramps[self.toys[i].tramp];
            let (tx, rx) = (tr.x, RX * tr.s);
            let toy = &mut self.toys[i];
            let land = tx + (r - 0.5) * (rx - TOY_R) * 1.4;
            toy.vel = Vec2::new(
                (land - toy.pos.x) / (2.0 * speed / GRAVITY),
                speed * (0.9 + 0.2 * r),
            );
            toy.in_air = true;
            toy.squash = -0.6;
        }
        for k in 0..self.tramps.len() {
            self.tramps[k].dip_v += KICK;
            self.tramps[k].level = 1.0;
        }
        let spots: Vec<Vec2> = self
            .tramps
            .iter()
            .map(|t| Vec2::new(t.x, MAT_Y + 170.0))
            .collect();
        for &at in &spots {
            self.word(ctx, "Hooray!", at, gold());
        }
        spots.iter().map(|p| *p + Vec2::new(0.0, 120.0)).collect()
    }

    /// The trampoline someone at `x` stands on.
    fn tramp_at(&self, x: f32) -> usize {
        self.tramps
            .iter()
            .enumerate()
            .min_by(|a, b| (a.1.x - x).abs().total_cmp(&(b.1.x - x).abs()))
            .map_or(0, |(k, _)| k)
    }

    /// The mat's surface under `x` on trampoline `k` (it dips most in the
    /// middle).
    fn surface(&self, k: usize, x: f32) -> f32 {
        let t = &self.tramps[k];
        let u = ((x - t.x) / (RX * t.s)).clamp(-1.0, 1.0);
        MAT_Y - t.dip * (1.0 - u * u)
    }

    /// Takes away any words still showing.
    pub fn clear_words(&mut self, ctx: &mut Ctx) {
        for w in self.words.drain(..) {
            ctx.despawn(w.node);
        }
    }

    fn word(&mut self, ctx: &mut Ctx, text: &str, at: Vec2, colour: Color) {
        if !self.words_on {
            return;
        }
        let node = ctx.spawn_text(text, 62.0, colour, 7.0, None, Tf::at_v(at, z::HUD - 1.0));
        self.words.push(Word {
            node,
            pos: at,
            colour,
            age: 0.0,
        });
    }

    pub fn step(&mut self, ctx: &mut Ctx, t: f32) -> Events {
        let mut ev = Events::default();
        let dt = ctx.dt().min(0.05);
        let half = ctx.field() * 0.5;
        if self.tramps.is_empty() {
            return ev;
        }
        if self.new_row_at.is_some_and(|at| t >= at) {
            self.new_row_at = None;
            self.new_row(ctx);
        }

        // Jumps (simulator bots don't jump: autoplay makes some).
        let mut jumps: Vec<(Option<usize>, f32)> = ctx
            .gestures(GESTURE_JUMP)
            .filter(|&s| s < MAX_PLAYERS)
            .map(|s| {
                (
                    Some(s),
                    ctx.player(s).and_then(|b| body_x(&b)).unwrap_or(0.0),
                )
            })
            .collect();
        if ctx.autoplay() {
            self.auto += dt;
            if self.auto >= AUTO_JUMP {
                self.auto = 0.0;
                self.auto_slot = (self.auto_slot + 1) % 2;
                let slot = ctx.player(self.auto_slot).map(|_| self.auto_slot);
                let x = slot
                    .and_then(|s| ctx.player(s))
                    .and_then(|b| body_x(&b))
                    .unwrap_or(0.0);
                jumps.push((slot, x));
            }
        }
        // Someone playing alone bounces both trampolines.
        let alone = ctx.player_count() <= 1;
        for &(slot, x) in &jumps {
            // Another player jumped just now: together, extra high.
            let team = slot.is_some_and(|s| {
                (0..MAX_PLAYERS).any(|o| o != s && t - self.jumped[o] < TEAM_WINDOW)
            });
            if let Some(s) = slot {
                self.jumped[s] = t;
            }
            if team {
                ev.super_bounce = true;
                // Their partner's mat goes up extra high too.
                for k in 0..self.tramps.len() {
                    self.pending.push((t + LAUNCH_DELAY, k, slot, true));
                }
            }
            let mine = self.tramp_at(x);
            for k in 0..self.tramps.len() {
                if k == mine || alone {
                    self.tramps[k].dip_v += KICK;
                    self.pending.push((t + LAUNCH_DELAY, k, slot, team));
                }
            }
        }

        // Launches as the mats spring back.
        let mut due = Vec::new();
        self.pending.retain(|&(at, k, slot, team)| {
            if t >= at {
                due.push((k, slot, team));
                false
            } else {
                true
            }
        });
        let mut words: Vec<(usize, u32, bool)> = Vec::new();
        for (k, slot, team) in due {
            let unlit: Vec<f32> = self
                .targets
                .iter()
                .filter(|s| s.tramp == k && !s.lit)
                .map(|s| s.pos.x)
                .collect();
            let mut best = 0;
            for i in 0..self.toys.len() {
                let (tramp, x, y) = (self.toys[i].tramp, self.toys[i].pos.x, self.toys[i].pos.y);
                if tramp != k || y > self.surface(k, x) + TOY_R + ON_MAT {
                    continue;
                }
                let toy = &mut self.toys[i];
                toy.combo = if t - toy.landed < COMBO_WINDOW {
                    (toy.combo + 1).min(MAX_COMBO)
                } else {
                    1
                };
                let speed = BOUNCE
                    + COMBO_BOOST * (toy.combo - 1) as f32
                    + if team { TEAM_BOOST } else { 0.0 };
                best = best.max(toy.combo + team as u32);
                // Aimed so the top of its arc passes under a dim star (or
                // anywhere over the mat), landing back on the mat.
                let r = self.rand();
                let pick = if unlit.is_empty() {
                    None
                } else {
                    Some(unlit[((r * unlit.len() as f32) as usize).min(unlit.len() - 1)])
                };
                let (tx, rx) = (self.tramps[k].x, RX * self.tramps[k].s);
                let apex = pick.unwrap_or(tx + (r - 0.5) * 300.0);
                let land = (2.0 * apex - x).clamp(tx - rx + TOY_R + 20.0, tx + rx - TOY_R - 20.0);
                let flight = 2.0 * speed / GRAVITY;
                let toy = &mut self.toys[i];
                toy.vel = Vec2::new((land - x) / flight, speed);
                toy.in_air = true;
                toy.squash = -0.6;
                toy.by = slot;
            }
            if best > 0 {
                ev.boing = Some(ev.boing.unwrap_or(0).max(best));
                words.push((k, best, team));
            }
        }
        for (k, best, team) in words {
            let at = Vec2::new(self.tramps[k].x, MAT_Y + 170.0);
            let (text, colour) = match (team, best) {
                (true, _) => ("Together!", gold()),
                (_, 2) => ("Higher!", cream()),
                (_, 3) => ("Super high!", gold()),
                (_, b) if b >= 4 => ("Sky high!", gold()),
                _ => continue,
            };
            self.word(ctx, text, at, colour);
            if team || best >= 3 {
                self.shake = 1.0;
                ev.bursts.push(at + Vec2::new(0.0, -60.0));
            }
        }

        // Hands tap a toy in the air.
        let mut hands: Vec<(usize, Vec2)> = Vec::new();
        for slot in 0..MAX_PLAYERS {
            if let Some(b) = ctx.player(slot) {
                for j in [lm::LEFT_WRIST, lm::RIGHT_WRIST] {
                    if let Some(p) = b.joint(j) {
                        hands.push((slot, p));
                    }
                }
            }
        }

        // The mats: springs, a little sag under whoever stands on them.
        let standing: Vec<usize> = ctx
            .players()
            .filter_map(|b| body_x(&b))
            .map(|x| self.tramp_at(x))
            .collect();
        for (k, tr) in self.tramps.iter_mut().enumerate() {
            let rest = if standing.contains(&k) { SAG } else { 0.0 };
            let a = -SPRING_K * (tr.dip - rest) - SPRING_C * tr.dip_v;
            tr.dip_v += a * dt;
            tr.dip = (tr.dip + tr.dip_v * dt).clamp(-12.0, MAX_DIP);
            tr.level = (tr.level - 0.35 * dt).max(0.0);
        }

        let mut lit: Vec<(usize, Option<usize>)> = Vec::new();
        for i in 0..self.toys.len() {
            let k = self.toys[i].tramp;
            let (tx, rx) = (self.tramps[k].x, RX * self.tramps[k].s);
            let floor = self.surface(k, self.toys[i].pos.x) + TOY_R;
            let toy = &mut self.toys[i];
            toy.tap_cooldown = (toy.tap_cooldown - dt).max(0.0);
            let tapped = (toy.in_air && toy.pos.y > floor + 60.0 && toy.tap_cooldown == 0.0)
                .then(|| {
                    hands
                        .iter()
                        .find(|(_, p)| p.distance(toy.pos) < TOY_R + 30.0)
                })
                .flatten();
            if let Some(&(slot, p)) = tapped {
                let away = (toy.pos - p).normalize_or(Vec2::Y);
                toy.vel =
                    (toy.vel * 0.3 + away * 260.0 + Vec2::new(0.0, 520.0)).clamp_length_max(1500.0);
                toy.tap_cooldown = 0.3;
                toy.by = Some(slot);
            }
            if toy.in_air {
                toy.vel.y -= GRAVITY * dt;
                toy.pos += toy.vel * dt;
                toy.rot += -toy.vel.x / TOY_R * dt * 0.6 + toy.vel.y.signum() * dt * 1.5;
                // The net keeps it over its own trampoline.
                let side = rx - TOY_R;
                if (toy.pos.x - tx).abs() > side {
                    toy.pos.x = tx + (toy.pos.x - tx).clamp(-side, side);
                    toy.vel.x = -toy.vel.x * 0.5;
                }
                let top = half.y - TOY_R;
                if toy.pos.y > top {
                    toy.pos.y = top;
                    toy.vel.y = -toy.vel.y.abs() * 0.3;
                }
                if toy.pos.y <= floor && toy.vel.y < 0.0 {
                    // Lands: a little hop, a squash; it can be launched again.
                    toy.pos.y = floor;
                    toy.squash = 1.0;
                    if toy.vel.y < -500.0 {
                        toy.vel.y = -toy.vel.y * 0.2;
                        toy.vel.x *= 0.5;
                    } else {
                        toy.in_air = false;
                        toy.vel = Vec2::ZERO;
                    }
                    toy.landed = t;
                }
            } else {
                // Riding the mat as it dips.
                toy.pos.y = floor;
                toy.rot *= 1.0 - (6.0 * dt).min(1.0);
            }
            // How high, for the tower.
            let height =
                ((toy.pos.y - (MAT_Y + TOY_R)) / (STAR_Y - (MAT_Y + TOY_R))).clamp(0.0, 1.0);
            let tr = &mut self.tramps[k];
            tr.level = tr.level.max(height);
            for (s, star) in self.targets.iter_mut().enumerate() {
                if !self.celebrating && !star.lit && star.pos.distance(toy.pos) < STAR_R + TOY_R {
                    star.lit = true;
                    lit.push((s, toy.by));
                }
            }
            // Squash on landing and launch, stretch while fast; trails.
            toy.squash *= 1.0 - (9.0 * dt).min(1.0);
            let stretch = (toy.vel.y.abs() / 2600.0).min(0.22);
            let sq = toy.squash.clamp(-1.0, 1.0);
            let scale = Vec2::new(
                (1.0 + 0.32 * sq) * (1.0 - stretch * 0.6),
                (1.0 - 0.32 * sq) * (1.0 + stretch),
            );
            // (Squashed from the bottom: the root sits on the mat.)
            let foot = Vec2::new(0.0, -TOY_R * (1.0 - scale.y));
            ctx.set_transform(
                toy.root,
                Tf::at_v(toy.pos + foot, z::EFFECT).scaled_xy(scale),
            );
            ctx.set_transform(toy.pic, Tf::at(0.0, 0.0, 0.0).rotated(toy.rot));
            toy.path_t += dt;
            if toy.path_t >= TRAIL_EVERY {
                toy.path_t = 0.0;
                toy.path.rotate_right(1);
                toy.path[0] = toy.pos;
            }
            let fast = toy.in_air && toy.vel.length() > 450.0;
            if fast {
                for (j, n) in toy.trail.iter().enumerate() {
                    let size = TOY_R * (0.9 - j as f32 * 0.12);
                    ctx.set_transform(*n, Tf::at_v(toy.path[j], z::EFFECT - 0.5).scaled(size));
                }
            }
            if fast != toy.trail_on {
                toy.trail_on = fast;
                if fast {
                    toy.path = [toy.pos; TRAIL];
                }
                for n in toy.trail {
                    ctx.set_visible(n, fast);
                }
            }
        }
        for (s, by) in lit {
            let star = &self.targets[s];
            ctx.set_mesh(star.node, self.star_lit);
            ev.stars.push((by, star.pos));
            self.tramps[star.tramp].level = 1.0;
        }
        if !self.targets.is_empty()
            && self.targets.iter().all(|s| s.lit)
            && self.new_row_at.is_none()
        {
            ev.all_lit = true;
            self.shake = 1.0;
            ev.bursts.extend(self.targets.iter().map(|s| s.pos));
            self.new_row_at = Some(t + 1.5);
        }
        // Lit stars twinkle.
        for s in &self.targets {
            let tw = if s.lit {
                1.0 + 0.1 * (t * 6.0 + s.pos.x).sin()
            } else {
                1.0 + 0.04 * (t * 2.0 + s.pos.x).sin()
            };
            ctx.set_transform(
                s.node,
                Tf::at_v(s.pos, z::EFFECT + 0.5)
                    .scaled(tw)
                    .rotated(if s.lit {
                        (t * 2.0 + s.pos.x).sin() * 0.15
                    } else {
                        0.0
                    }),
            );
        }

        // The trampolines and towers: one soft dip after a big launch (down
        // and back up over about 0.4 s), the mat's dip, the towers' lights
        // as high as the toys flew.
        self.shake = (self.shake - dt * 2.5).max(0.0);
        let jolt = Vec2::new(0.0, -(self.shake * std::f32::consts::PI).sin() * SHAKE);
        for tr in &mut self.tramps {
            let at = Vec2::new(tr.x, MAT_Y) + jolt;
            ctx.set_transform(tr.back, Tf::at_v(at, z::STAGE_FRONT + 2.0).scaled(tr.s));
            ctx.set_transform(tr.front, Tf::at_v(at, z::AVATAR + 2.0).scaled(tr.s));
            let ry = RY * tr.s;
            let d = tr.dip.max(-ry * 0.5);
            ctx.set_transform(
                tr.mat,
                Tf::at_v(at - Vec2::new(0.0, d), z::STAGE_FRONT + 2.5)
                    .scaled_xy(Vec2::new(tr.s, tr.s * (ry + d) / ry)),
            );
            let on = ((tr.level * LIGHTS as f32).ceil() as usize).min(LIGHTS);
            for tower in &tr.towers {
                ctx.set_transform(
                    tower.node,
                    Tf::at(
                        tower.x + jolt.x * 0.6,
                        -150.0 + jolt.y * 0.6,
                        z::STAGE_FRONT + 1.0,
                    )
                    .scaled(0.72),
                );
                if on != tr.lit {
                    for (i, n) in tower.lights.iter().enumerate() {
                        if (i < on) != (i < tr.lit) {
                            ctx.set_mesh(
                                *n,
                                if i < on {
                                    self.light_lit[i % 2]
                                } else {
                                    self.light_dim[i % 2]
                                },
                            );
                        }
                    }
                }
            }
            tr.lit = on;
        }
        // Words float up and fade.
        self.words.retain_mut(|w| {
            w.age += dt;
            if w.age > 0.9 {
                ctx.despawn(w.node);
                return false;
            }
            let k = w.age / 0.9;
            // Pops in a little too big, settles, floats up, fades.
            let pop = if k < 0.12 {
                0.5 + 0.7 * k / 0.12
            } else {
                1.2 - 0.2 * ((k - 0.12) / 0.2).min(1.0)
            };
            ctx.set_transform(
                w.node,
                Tf::at_v(w.pos + Vec2::new(0.0, 90.0 * k), z::HUD - 1.0).scaled(pop),
            );
            if k > 0.6 {
                ctx.set_text_color(w.node, w.colour.with_alpha(1.0 - (k - 0.6) / 0.4));
            }
            true
        });
        ev
    }
}
