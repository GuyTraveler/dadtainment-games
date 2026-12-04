//! Bubble Pop: three little bubble blowers sit on the grass, one in the
//! middle and one at each edge of the screen. Their wand wheels turn
//! through the soap and their fans shoot giant soap bubbles up in arcs,
//! never on a beat: a few at a time, a quiet moment, a sudden flurry, a
//! lone big one, high lobs and low ones. Over time both sides get as many.
//!
//! Two players each have their own half: the middle blower arcs its
//! bubbles well out over each player's side and the edge blowers shoot in
//! over them, so the bubbles come down all across a player's half (and
//! keep them moving side to side in it), never near the middle line. A
//! bubble still rising through the middle can't be popped yet: nobody
//! reaches across. Alone, the player has the whole screen and all three
//! blowers.
//!
//! The bubbles float down, wobbling; any touch pops them (hands, head,
//! feet). Some carry a surprise inside (a fish, a star, a heart, a duck)
//! that floats free when its bubble pops. Now and then (as often on each
//! side) comes a shimmering rainbow bubble: it counts RAINBOW_WORTH pops,
//! and popping it puts a rainbow in the sky, washes the colours across
//! the scene and showers sparkles for a few seconds. A bubble nobody
//! caught lands softly on the grass and pops by itself: nothing is lost.

use dadtainment_sdk::ui::{gold, ink, z};
use dadtainment_sdk::{
    Color, Ctx, MeshId, Node, Shape, Tf, Vec2, ellipse_points, landmark as lm, mix, shade, star,
};

use crate::{MAX_PLAYERS, body_x};

/// Three blowers: a few more in the sky at once than one had.
const MAX_BUBBLES: usize = 20;
/// One in this many bubbles has a surprise.
const SURPRISE_ONE_IN: u32 = 5;
/// One in this many bubbles is a rainbow bubble, the first RAINBOW_FIRST
/// in; they go to each side in turn (so both get as many), one at a time
/// (none while one is in the air or the sky is still celebrating).
const RAINBOW_ONE_IN: u32 = 40;
const RAINBOW_FIRST: u32 = 14;
/// A rainbow bubble counts this many pops.
pub const RAINBOW_WORTH: u32 = 5;
/// The rainbow's celebration: this long, fading in and out over these.
const RAINBOW_SECS: f32 = 5.0;
const RAINBOW_IN: f32 = 0.6;
const RAINBOW_OUT: f32 = 1.2;
/// The rainbow's fade in steps (one mesh each, built once).
const FADE_STEPS: usize = 4;
/// The rainbow in the sky: centred this far down (its feet behind the
/// hills), its outer edge this far out, the bands this wide.
const ARC_Y: f32 = -560.0;
const ARC_R: f32 = 980.0;
const ARC_BAND: f32 = 38.0;
/// Sparkles in the shower (a warm phone: fewer, and no colour wash).
const SHOWER: [usize; 2] = [28, 12];
/// A touch this far outside a bubble's edge pops it.
const TOUCH: f32 = 24.0;
/// A freed surprise floats up for this long.
const FLOAT_SECS: f32 = 1.6;
/// The blowers stand this far up from the bottom of the screen; bubbles
/// leave from their wand wheels (NOZZLE, over the base). The edge blowers
/// stand this far in from the screen's sides, a little smaller.
const BLOWER_UP: f32 = 50.0;
const EDGE_IN: f32 = 130.0;
const EDGE_SCALE: f32 = 0.85;
const NOZZLE: Vec2 = Vec2::new(0.0, 170.0);
/// The wand wheel's centre and the fan's, on the blower.
const WHEEL: Vec2 = Vec2::new(0.0, 120.0);
const FAN: Vec2 = Vec2::new(-46.0, 62.0);
const FAN_SCALE: f32 = 0.6;
/// A bubble grows out of the wheel over this long.
const GROW_SECS: f32 = 0.35;
/// Shot up: slowed by the air (RISE_DRAG, and SIDE_DRAG across) until it
/// turns over, then it floats down at its own gentle speed, steered to
/// where it was blown.
const RISE_DRAG: f32 = 1100.0;
const SIDE_DRAG: f32 = 0.7;
const MAX_SIDE: f32 = 1100.0;
const STEER: f32 = 1.2;
const FALL_MIN: f32 = 95.0;
const FALL_MAX: f32 = 145.0;
/// Two players: nothing comes down within CENTRE_CLEAR of the middle line,
/// and a bubble within CENTRE_BAND of it can't be popped.
const CENTRE_CLEAR: f32 = 300.0;
const CENTRE_BAND: f32 = 280.0;
/// Alone: bubbles come down this close to the middle at the nearest.
const SOLO_INNER: f32 = 120.0;
/// And this far in from the screen's sides at the furthest.
const OUTER_IN: f32 = 130.0;
/// The middle blower's share of the shots (the rest: the edge blower on
/// the bubble's side).
const MIDDLE_SHARE: f32 = 0.4;
/// The middle blower's shots: high, but not so steep they hang over the
/// middle (they lean well out as they go up).
const MIDDLE_LIFT: (f32, f32) = (820.0, 1080.0);
const MIDDLE_OUT: f32 = 520.0;
/// The motor's hum while blowing (between rounds: quieter).
const HUM: f32 = 0.22;
const HUM_IDLE: f32 = 0.1;

struct Bubble {
    node: Node,
    /// A rainbow bubble's shine (kept upright while its film swirls).
    shine: Option<Node>,
    pos: Vec2,
    vel: Vec2,
    r: f32,
    fall: f32,
    /// Where across it was blown to (a spot on its player's side).
    aim: f32,
    age: f32,
    phase: f32,
    surprise: Option<usize>,
    rainbow: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// A pop's droplets, spreading.
    Splash,
    /// A freed surprise, floating up.
    Surprise,
    /// A puff of air from the wheel.
    Puff,
}

struct Fading {
    node: Node,
    pos: Vec2,
    scale: f32,
    age: f32,
    life: f32,
    kind: Kind,
}

/// The blowers, left to right.
const LEFT: usize = 0;
const MIDDLE: usize = 1;
const RIGHT: usize = 2;

/// A blower's moving parts.
struct Machine {
    root: Node,
    fan: Node,
    wheel: Node,
    wheel_turn: f32,
    fan_turn: f32,
    /// A shot's kick (1 just blown, fading): the body hops, the wheel and
    /// fan speed up.
    kick: f32,
}

/// How the blowers are shooting: a run of `left` more bubbles, `gap`
/// apart, mostly to `side` (None: spraying both ways).
struct Run {
    left: u32,
    gap: (f32, f32),
    side: Option<usize>,
}

/// A sparkle in the rainbow's shower.
struct Sparkle {
    node: Node,
    pos: Vec2,
    fall: f32,
    spin: f32,
    size: f32,
    phase: f32,
}

/// The rainbow's celebration in progress.
struct Celebration {
    age: f32,
    /// The rainbow's fade step shown (0: hidden).
    level: usize,
    sparkles: Vec<Sparkle>,
}

pub struct Bubbles {
    bubble_mesh: MeshId,
    rainbow_mesh: MeshId,
    shine_mesh: MeshId,
    splash_mesh: MeshId,
    puff_mesh: MeshId,
    surprise_meshes: Vec<MeshId>,
    blower_mesh: MeshId,
    fan_mesh: MeshId,
    wheel_mesh: MeshId,
    arc_meshes: Vec<MeshId>,
    wash_mesh: MeshId,
    sparkle_meshes: Vec<MeshId>,
    machines: Vec<Machine>,
    /// The rainbow in the sky and the colour wash (spawned with the
    /// blowers, hidden until a rainbow bubble pops).
    arc: Option<Node>,
    wash: Option<Node>,
    celebration: Option<Celebration>,
    bubbles: Vec<Bubble>,
    fading: Vec<Fading>,
    /// Own clock (the game's restarts each state), the next shot's time,
    /// and the run in progress.
    time: f32,
    next_at: f32,
    run: Option<Run>,
    /// Bubbles sent to each side so far (left, right): the side behind
    /// is more likely next, so it evens out.
    sent: [u32; 2],
    /// Bubbles until the next rainbow one, and the side it goes to (the
    /// turns carry on from round to round).
    until_rainbow: u32,
    rainbow_side: usize,
    /// The first rainbow bubble's place (RAINBOW_FIRST; tests can bring
    /// it forward: `rainbow=<n>` in the game arguments).
    first_rainbow: u32,
    count: u32,
    seed: u32,
    hum: f32,
}

/// What a frame's bubbles did: pops (who, where, a surprise inside, a
/// rainbow bubble).
pub struct Pop {
    pub by: usize,
    pub at: Vec2,
    pub surprise: bool,
    pub rainbow: bool,
}

/// The rainbow's colours, red (0) round to violet and back to red (1).
fn spectrum(u: f32) -> Color {
    let bands = [
        Color::srgb(1.0, 0.25, 0.3),
        Color::srgb(1.0, 0.6, 0.15),
        Color::srgb(1.0, 0.92, 0.25),
        Color::srgb(0.3, 0.86, 0.4),
        Color::srgb(0.25, 0.62, 1.0),
        Color::srgb(0.72, 0.4, 0.98),
        Color::srgb(1.0, 0.25, 0.3),
    ];
    let u = u.rem_euclid(1.0) * 6.0;
    let i = (u.floor() as usize).min(5);
    mix(bands[i], bands[i + 1], u - i as f32)
}

/// A soap bubble of radius 1: a faint fill, a rainbow rim, a crisp edge
/// and a window highlight.
fn bubble_shape() -> Shape {
    let mut s = Shape::new();
    s.circle(Vec2::ZERO, 1.0, Color::srgba(0.75, 0.9, 1.0, 0.12));
    let outer = ellipse_points(Vec2::ZERO, Vec2::splat(1.0), 48);
    let inner = ellipse_points(Vec2::ZERO, Vec2::splat(0.9), 48);
    let edge = ellipse_points(Vec2::ZERO, Vec2::splat(1.04), 48);
    let rainbow = [
        Color::srgb(0.3, 0.75, 1.0),
        Color::srgb(0.75, 0.45, 1.0),
        Color::srgb(1.0, 0.45, 0.75),
        Color::srgb(1.0, 0.85, 0.35),
        Color::srgb(0.45, 1.0, 0.7),
        Color::srgb(0.3, 0.75, 1.0),
    ];
    let hue = |k: usize| {
        let u = k as f32 / 48.0 * 5.0;
        let i = (u.floor() as usize).min(4);
        mix(rainbow[i], rainbow[i + 1], u - i as f32)
    };
    for k in 0..48 {
        let j = (k + 1) % 48;
        let (a, b) = (hue(k), hue(j));
        s.quad(
            [outer[k], outer[j], inner[j], inner[k]],
            [
                a.with_alpha(0.75),
                b.with_alpha(0.75),
                b.with_alpha(0.0),
                a.with_alpha(0.0),
            ],
        );
        let rim = Color::srgba(0.15, 0.35, 0.75, 0.55);
        s.quad([edge[k], edge[j], outer[j], outer[k]], [rim; 4]);
    }
    s.ellipse(
        Vec2::new(-0.38, 0.42),
        Vec2::new(0.2, 0.11),
        Color::srgba(1.0, 1.0, 1.0, 0.85),
    );
    s.circle(Vec2::new(-0.12, 0.6), 0.06, Color::WHITE);
    s.ellipse(
        Vec2::new(0.45, -0.5),
        Vec2::new(0.08, 0.14),
        Color::srgba(1.0, 1.0, 1.0, 0.4),
    );
    s
}

/// A rainbow bubble of radius 1 (it turns, so its colours swirl): a soft
/// glow, a film of every colour, a bold rainbow rim and a bright edge. Its
/// shine is separate (it stays upright).
fn rainbow_bubble_shape() -> Shape {
    let mut s = Shape::new();
    s.glow(
        Vec2::ZERO,
        Vec2::splat(1.5),
        Color::srgba(1.0, 0.95, 1.0, 0.45),
        Color::srgba(1.0, 0.85, 1.0, 0.0),
    );
    let n = 48;
    let edge = ellipse_points(Vec2::ZERO, Vec2::splat(1.06), n);
    let outer = ellipse_points(Vec2::ZERO, Vec2::splat(1.0), n);
    let inner = ellipse_points(Vec2::ZERO, Vec2::splat(0.72), n);
    for k in 0..n {
        let j = (k + 1) % n;
        let (u, v) = (k as f32 / n as f32, j as f32 / n as f32);
        let (a, b) = (spectrum(u), spectrum(v));
        // The film: the colours the other way round, clear at the middle.
        let (fa, fb) = (spectrum(u + 0.5), spectrum(v + 0.5));
        s.quad(
            [Vec2::ZERO, Vec2::ZERO, inner[j], inner[k]],
            [
                fa.with_alpha(0.1),
                fb.with_alpha(0.1),
                fb.with_alpha(0.55),
                fa.with_alpha(0.55),
            ],
        );
        s.quad(
            [outer[k], outer[j], inner[j], inner[k]],
            [a, b, fb.with_alpha(0.55), fa.with_alpha(0.55)],
        );
        s.quad(
            [edge[k], edge[j], outer[j], outer[k]],
            [
                Color::srgba(1.0, 1.0, 1.0, 0.0),
                Color::srgba(1.0, 1.0, 1.0, 0.0),
                Color::srgba(1.0, 1.0, 1.0, 0.9),
                Color::srgba(1.0, 1.0, 1.0, 0.9),
            ],
        );
    }
    s
}

/// A rainbow bubble's shine (radius 1): the window highlight and a twinkle.
fn shine_shape() -> Shape {
    let mut s = Shape::new();
    s.ellipse(
        Vec2::new(-0.38, 0.42),
        Vec2::new(0.22, 0.12),
        Color::srgba(1.0, 1.0, 1.0, 0.9),
    );
    s.circle(Vec2::new(-0.12, 0.62), 0.07, Color::WHITE);
    star(&mut s, Vec2::new(0.42, 0.45), 0.2, Color::WHITE);
    s.ellipse(
        Vec2::new(0.45, -0.5),
        Vec2::new(0.08, 0.14),
        Color::srgba(1.0, 1.0, 1.0, 0.45),
    );
    s
}

/// The rainbow in the sky (centred on its circle), at this opacity: the
/// bands blend into each other, the edges soft.
fn arc_shape(alpha: f32) -> Shape {
    let mut s = Shape::new();
    let segs = 64;
    // Rings from the outside in: a soft edge, red ... violet, a soft edge.
    let mut rings: Vec<(f32, Color, f32)> = Vec::new();
    rings.push((ARC_R + 26.0, spectrum(0.0), 0.0));
    for k in 0..=6 {
        rings.push((ARC_R - k as f32 * ARC_BAND, spectrum(k as f32 / 7.2), alpha));
    }
    rings.push((ARC_R - 6.0 * ARC_BAND - 30.0, spectrum(6.0 / 7.2), 0.0));
    for w in rings.windows(2) {
        let ((r0, c0, a0), (r1, c1, a1)) = (w[0], w[1]);
        for i in 0..segs {
            let (t0, t1) = (
                i as f32 / segs as f32 * std::f32::consts::PI,
                (i + 1) as f32 / segs as f32 * std::f32::consts::PI,
            );
            let (d0, d1) = (Vec2::from_angle(t0), Vec2::from_angle(t1));
            s.quad(
                [d0 * r0, d1 * r0, d1 * r1, d0 * r1],
                [
                    c0.with_alpha(a0),
                    c0.with_alpha(a0),
                    c1.with_alpha(a1),
                    c1.with_alpha(a1),
                ],
            );
        }
    }
    s
}

/// The colour wash: a wide band of soft rainbow stripes, clear at its
/// ends, that sweeps across the scene.
fn wash_shape(width: f32) -> Shape {
    let mut s = Shape::new();
    let cols = 21;
    let (top, bottom) = (620.0, -620.0);
    for i in 0..cols {
        let (u0, u1) = (i as f32 / cols as f32, (i + 1) as f32 / cols as f32);
        let (x0, x1) = ((u0 - 0.5) * width, (u1 - 0.5) * width);
        let a = |u: f32| 0.2 * (u * std::f32::consts::PI).sin();
        let (c0, c1) = (spectrum(u0 * 2.0), spectrum(u1 * 2.0));
        s.quad(
            [
                Vec2::new(x0, top),
                Vec2::new(x1, top),
                Vec2::new(x1, bottom),
                Vec2::new(x0, bottom),
            ],
            [
                c0.with_alpha(a(u0)),
                c1.with_alpha(a(u1)),
                c1.with_alpha(a(u1) * 0.5),
                c0.with_alpha(a(u0) * 0.5),
            ],
        );
    }
    s
}

/// A sparkle for the shower (radius about 1): a glowing little star.
fn sparkle_shape(c: Color) -> Shape {
    let mut s = Shape::new();
    s.glow(
        Vec2::ZERO,
        Vec2::splat(2.2),
        c.with_alpha(0.55),
        c.with_alpha(0.0),
    );
    star(&mut s, Vec2::ZERO, 1.15, ink());
    star(&mut s, Vec2::ZERO, 1.0, c);
    star(
        &mut s,
        Vec2::new(-0.12, 0.15),
        0.4,
        Color::srgba(1.0, 1.0, 1.0, 0.85),
    );
    s
}

/// A pop: droplets flung out in a ring (radius 1).
fn splash_shape() -> Shape {
    let mut s = Shape::new();
    for k in 0..10 {
        let d = Vec2::from_angle(k as f32 * std::f32::consts::TAU / 10.0);
        s.capsule(d * 0.75, d * 1.05, 0.09, Color::srgba(0.8, 0.95, 1.0, 0.9));
        s.circle(d * 1.15, 0.06, Color::WHITE);
    }
    s
}

/// A puff of air (radius about 1): soft white blobs.
fn puff_shape() -> Shape {
    let mut s = Shape::new();
    for (x, y, r) in [(-0.45, 0.0, 0.5), (0.1, 0.2, 0.6), (0.5, -0.1, 0.45)] {
        s.glow(
            Vec2::new(x, y),
            Vec2::splat(r * 1.4),
            Color::srgba(1.0, 1.0, 1.0, 0.75),
            Color::srgba(1.0, 1.0, 1.0, 0.0),
        );
    }
    s
}

/// The surprises, about 0.55 across (inside a bubble of radius 1).
fn surprise_shapes() -> Vec<Shape> {
    let o = 0.06;
    // A fish.
    let mut fish = Shape::new();
    let orange = Color::srgb(1.0, 0.5, 0.1);
    fish.poly(
        &[
            Vec2::new(0.2, 0.0),
            Vec2::new(0.55, 0.28),
            Vec2::new(0.55, -0.28),
        ],
        ink(),
    );
    fish.ellipse(Vec2::new(-0.08, 0.0), Vec2::new(0.4 + o, 0.26 + o), ink());
    fish.poly(
        &[
            Vec2::new(0.25, 0.0),
            Vec2::new(0.5, 0.2),
            Vec2::new(0.5, -0.2),
        ],
        orange,
    );
    fish.ellipse(Vec2::new(-0.08, 0.0), Vec2::new(0.4, 0.26), orange);
    fish.ellipse(
        Vec2::new(-0.1, -0.08),
        Vec2::new(0.3, 0.12),
        Color::srgb(1.0, 0.75, 0.4),
    );
    fish.circle(Vec2::new(-0.28, 0.06), 0.06, ink());
    // A star.
    let mut st = Shape::new();
    star(&mut st, Vec2::ZERO, 0.5, ink());
    star(&mut st, Vec2::ZERO, 0.42, gold());
    // A heart.
    let mut heart = Shape::new();
    let pink = Color::srgb(1.0, 0.3, 0.55);
    for (c, r, d) in [(ink(), 0.22 + o, o * 1.4), (pink, 0.22, 0.0)] {
        heart.circle(Vec2::new(-0.18, 0.1), r, c);
        heart.circle(Vec2::new(0.18, 0.1), r, c);
        heart.poly(
            &[
                Vec2::new(-0.38 - d, 0.02),
                Vec2::new(0.38 + d, 0.02),
                Vec2::new(0.0, -0.42 - d),
            ],
            c,
        );
    }
    heart.circle(
        Vec2::new(-0.22, 0.16),
        0.06,
        Color::srgba(1.0, 1.0, 1.0, 0.7),
    );
    // A rubber duck.
    let mut duck = Shape::new();
    let yellow = Color::srgb(1.0, 0.85, 0.1);
    duck.ellipse(Vec2::new(0.0, -0.12), Vec2::new(0.42 + o, 0.26 + o), ink());
    duck.circle(Vec2::new(-0.14, 0.2), 0.2 + o, ink());
    duck.ellipse(Vec2::new(0.0, -0.12), Vec2::new(0.42, 0.26), yellow);
    duck.circle(Vec2::new(-0.14, 0.2), 0.2, yellow);
    duck.poly(
        &[
            Vec2::new(-0.32, 0.2),
            Vec2::new(-0.5, 0.14),
            Vec2::new(-0.32, 0.1),
        ],
        Color::srgb(1.0, 0.5, 0.1),
    );
    duck.circle(Vec2::new(-0.18, 0.25), 0.04, ink());
    duck.ellipse(
        Vec2::new(0.1, -0.06),
        Vec2::new(0.18, 0.08),
        shade(yellow, 0.85),
    );
    vec![fish, st, heart, duck]
}

/// The blower, standing on the grass (origin at its base): a glossy
/// rounded body about knee high, a soap window, little feet and a fan
/// housing (the fan and wand wheel are separate, they turn).
fn blower_shape() -> Shape {
    let mut s = Shape::new();
    // Its shadow on the grass, and feet.
    s.glow(
        Vec2::new(8.0, 0.0),
        Vec2::new(150.0, 24.0),
        Color::srgba(0.05, 0.2, 0.05, 0.45),
        Color::srgba(0.05, 0.2, 0.05, 0.0),
    );
    for x in [-64.0, 64.0] {
        s.rounded_rect(Vec2::new(x, 8.0), Vec2::new(44.0, 20.0), 8.0, ink(), ink());
        s.rounded_rect(
            Vec2::new(x, 9.0),
            Vec2::new(34.0, 12.0),
            5.0,
            Color::srgb(0.3, 0.32, 0.4),
            Color::srgb(0.2, 0.22, 0.28),
        );
    }
    // The body: ink edge, then glossy plastic lit from the upper left.
    let (c, size) = (Vec2::new(0.0, 66.0), Vec2::new(200.0, 112.0));
    s.rounded_rect(c, size + Vec2::splat(10.0), 40.0, ink(), ink());
    let body = Shape::rounded_rect_points(c, size, 36.0);
    s.poly_with(&body, |p| {
        let light = c + Vec2::new(-60.0, 40.0);
        mix(
            Color::srgb(0.35, 0.82, 1.0),
            Color::srgb(0.06, 0.42, 0.78),
            ((p - light).length() / 190.0).clamp(0.0, 1.0),
        )
    });
    // A darker base band and a sheen along the top.
    s.rounded_rect(
        Vec2::new(0.0, 22.0),
        Vec2::new(196.0, 22.0),
        10.0,
        Color::srgb(0.05, 0.36, 0.66),
        Color::srgb(0.03, 0.28, 0.55),
    );
    s.rounded_rect(
        Vec2::new(-30.0, 110.0),
        Vec2::new(110.0, 9.0),
        4.5,
        Color::srgba(1.0, 1.0, 1.0, 0.6),
        Color::srgba(1.0, 1.0, 1.0, 0.25),
    );
    // The soap window: purple liquid with bubbles in it, a glass glint.
    let win = Vec2::new(46.0, 64.0);
    s.rounded_rect(win, Vec2::new(70.0, 60.0), 14.0, ink(), ink());
    s.rounded_rect(
        win,
        Vec2::new(60.0, 50.0),
        10.0,
        Color::srgb(0.88, 0.94, 1.0),
        Color::srgb(0.75, 0.85, 0.95),
    );
    s.rounded_rect(
        win + Vec2::new(0.0, -8.0),
        Vec2::new(60.0, 34.0),
        10.0,
        Color::srgb(0.82, 0.6, 1.0),
        Color::srgb(0.55, 0.3, 0.95),
    );
    for (x, y, r) in [(-14.0, -12.0, 6.0), (6.0, -4.0, 8.0), (16.0, -16.0, 4.0)] {
        s.circle(win + Vec2::new(x, y), r, Color::srgba(1.0, 1.0, 1.0, 0.55));
    }
    s.line(
        win + Vec2::new(-18.0, 18.0),
        win + Vec2::new(-24.0, -14.0),
        4.0,
        Color::srgba(1.0, 1.0, 1.0, 0.6),
    );
    // The fan housing (the fan spins inside it).
    s.circle(FAN, 42.0, ink());
    s.circle(FAN, 36.0, Color::srgb(0.12, 0.14, 0.2));
    // A yellow button.
    s.circle(Vec2::new(46.0, 106.0), 11.0, ink());
    s.ball(
        Vec2::new(46.0, 106.0),
        7.0,
        Color::srgb(1.0, 0.95, 0.5),
        Color::srgb(1.0, 0.7, 0.05),
    );
    s
}

/// The fan: three blades in a ring (the whole fan spins).
fn fan_shape() -> Shape {
    let mut s = Shape::new();
    s.circle(Vec2::ZERO, 51.0, Color::srgb(0.2, 0.24, 0.32));
    for k in 0..3 {
        let a = k as f32 * std::f32::consts::TAU / 3.0;
        let d = Vec2::from_angle(a);
        let n = d.perp();
        s.poly(
            &[
                d * 8.0 + n * 6.0,
                d * 46.0 + n * 18.0,
                d * 48.0 - n * 4.0,
                d * 8.0 - n * 6.0,
            ],
            Color::srgb(1.0, 0.85, 0.3),
        );
    }
    // Grille bars over it (they turn with it, too fast to see).
    for y in [-24.0, 0.0, 24.0] {
        let w = (51.0f32 * 51.0 - y * y).sqrt();
        s.line(
            Vec2::new(-w, y),
            Vec2::new(w, y),
            3.0,
            Color::srgba(0.85, 0.9, 1.0, 0.5),
        );
    }
    s.circle(Vec2::ZERO, 12.0, ink());
    s.circle(Vec2::ZERO, 8.0, Color::srgb(0.85, 0.9, 0.95));
    s
}

/// The wand wheel, radius about 54: a pink disc rimmed with little wands,
/// each with a soap film (it turns behind the body's top).
fn wheel_shape() -> Shape {
    let mut s = Shape::new();
    s.circle(Vec2::ZERO, 50.0, ink());
    s.circle(Vec2::ZERO, 44.0, Color::srgb(1.0, 0.45, 0.65));
    for k in 0..8 {
        let a = k as f32 * std::f32::consts::TAU / 8.0;
        let p = Vec2::from_angle(a) * 46.0;
        s.circle(p, 15.0, ink());
        s.circle(p, 11.0, Color::srgb(1.0, 0.85, 0.3));
        s.circle(p, 7.5, Color::srgb(0.8, 0.92, 1.0));
        s.circle(p + Vec2::new(-2.5, 2.5), 2.5, Color::WHITE);
    }
    s.circle(Vec2::ZERO, 12.0, ink());
    s.circle(Vec2::ZERO, 8.0, Color::srgb(1.0, 0.85, 0.3));
    s
}

/// Where a blower stands across the screen (LEFT, MIDDLE, RIGHT), its size
/// and which way it faces (the edge ones turn their soap window inwards).
fn blower_spot(half_x: f32, which: usize) -> (f32, f32, f32) {
    match which {
        LEFT => (-(half_x - EDGE_IN), EDGE_SCALE, 1.0),
        RIGHT => (half_x - EDGE_IN, EDGE_SCALE, -1.0),
        _ => (0.0, 1.0, 1.0),
    }
}

/// How far from the middle (both ends) a bubble to one side comes down:
/// the middle blower's to the inner part of the side, an edge blower's to
/// the outer part (they overlap), so a player moves to and fro across
/// their half. Two players: never within CENTRE_CLEAR of the middle line.
fn landing_range(half_x: f32, solo: bool, from_middle: bool) -> (f32, f32) {
    let inner = if solo { SOLO_INNER } else { CENTRE_CLEAR };
    let outer = (half_x - OUTER_IN).max(inner + 200.0);
    let width = outer - inner;
    if from_middle {
        (inner + width * 0.08, inner + width * 0.6)
    } else {
        (inner + width * 0.4, outer)
    }
}

/// The sideways speed that carries a bubble from `from` across to `aim`
/// (shot up at `lift`, falling at `fall`): the way it goes rising, and
/// the drift left over as it turns over (the steering takes that out).
/// The middle blower's leave at MIDDLE_OUT at least, so they lean well out
/// of the middle straight away (one aimed near it floats back in a little
/// to its spot, never past it).
fn launch_vx(from: f32, aim: f32, lift: f32, fall: f32, from_middle: bool) -> f32 {
    let t = (lift + fall) / RISE_DRAG;
    let left = (-SIDE_DRAG * t).exp();
    let carry = (1.0 - left) / SIDE_DRAG + left / STEER;
    let vx = ((aim - from) / carry.max(0.1)).clamp(-MAX_SIDE, MAX_SIDE);
    if from_middle {
        vx.signum() * vx.abs().max(MIDDLE_OUT)
    } else {
        vx
    }
}

/// One step of a bubble's flight: shooting up, the air slows it until it
/// turns over (its sideways push fading); then it floats down, steered
/// gently to where it was blown.
fn fly(pos: &mut Vec2, vel: &mut Vec2, aim: f32, fall: f32, dt: f32) {
    if vel.y > -fall {
        vel.y = (vel.y - RISE_DRAG * dt).max(-fall);
        vel.x *= 1.0 - (SIDE_DRAG * dt).min(1.0);
    } else {
        vel.x += ((aim - pos.x) * 0.5 - vel.x) * (STEER * dt).min(1.0);
        vel.y = -fall;
    }
    *pos += *vel * dt;
}

impl Bubbles {
    pub fn new(ctx: &mut Ctx) -> Self {
        let wide = ctx.field().x.max(1920.0);
        let sparkle_meshes = (0..6)
            .map(|k| ctx.mesh(&sparkle_shape(spectrum(k as f32 / 6.0)), false))
            .collect();
        let first_rainbow = ctx
            .arg("rainbow")
            .and_then(|n| n.parse().ok())
            .unwrap_or(RAINBOW_FIRST)
            .max(1);
        Bubbles {
            bubble_mesh: ctx.mesh(&bubble_shape(), false),
            rainbow_mesh: ctx.mesh(&rainbow_bubble_shape(), false),
            shine_mesh: ctx.mesh(&shine_shape(), false),
            splash_mesh: ctx.mesh(&splash_shape(), false),
            puff_mesh: ctx.mesh(&puff_shape(), false),
            surprise_meshes: surprise_shapes()
                .iter()
                .map(|s| ctx.mesh(s, false))
                .collect(),
            blower_mesh: ctx.mesh(&blower_shape(), false),
            fan_mesh: ctx.mesh(&fan_shape(), false),
            wheel_mesh: ctx.mesh(&wheel_shape(), false),
            arc_meshes: (1..=FADE_STEPS)
                .map(|k| ctx.mesh(&arc_shape(0.62 * k as f32 / FADE_STEPS as f32), false))
                .collect(),
            wash_mesh: ctx.mesh(&wash_shape(wide * 0.9), false),
            sparkle_meshes,
            until_rainbow: first_rainbow,
            first_rainbow,
            ..Self::bare()
        }
    }

    /// No art yet (the tests' blowers).
    fn bare() -> Self {
        Bubbles {
            bubble_mesh: MeshId(0),
            rainbow_mesh: MeshId(0),
            shine_mesh: MeshId(0),
            splash_mesh: MeshId(0),
            puff_mesh: MeshId(0),
            surprise_meshes: Vec::new(),
            blower_mesh: MeshId(0),
            fan_mesh: MeshId(0),
            wheel_mesh: MeshId(0),
            arc_meshes: Vec::new(),
            wash_mesh: MeshId(0),
            sparkle_meshes: Vec::new(),
            machines: Vec::new(),
            arc: None,
            wash: None,
            celebration: None,
            bubbles: Vec::new(),
            fading: Vec::new(),
            time: 0.0,
            next_at: 0.5,
            run: None,
            sent: [0; 2],
            until_rainbow: RAINBOW_FIRST,
            rainbow_side: 0,
            first_rainbow: RAINBOW_FIRST,
            count: 0,
            seed: 777,
            hum: 0.0,
        }
    }

    fn rand(&mut self) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + self.rand() * (hi - lo)
    }

    /// Where a blower stands (its base on the grass).
    fn base(ctx: &Ctx, which: usize) -> Vec2 {
        let half = ctx.field() * 0.5;
        Vec2::new(blower_spot(half.x, which).0, -half.y + BLOWER_UP)
    }

    /// The blowers, and the rainbow's sky (kept through the mode's title,
    /// round and results).
    fn show(&mut self, ctx: &mut Ctx) {
        if !self.machines.is_empty() {
            return;
        }
        let half = ctx.field().x * 0.5;
        for which in [LEFT, MIDDLE, RIGHT] {
            let (_, scale, face) = blower_spot(half, which);
            let at = Self::base(ctx, which);
            // Behind the players (anyone passing goes in front of it).
            let root = ctx.spawn_empty(
                None,
                Tf::at_v(at, z::STAGE_FRONT + 3.0).scaled_xy(Vec2::new(face * scale, scale)),
            );
            let wheel = ctx.spawn_mesh(self.wheel_mesh, Some(root), Tf::at_v(WHEEL, 0.0));
            ctx.spawn_mesh(self.blower_mesh, Some(root), Tf::at(0.0, 0.0, 0.05));
            let fan = ctx.spawn_mesh(
                self.fan_mesh,
                Some(root),
                Tf::at_v(FAN, 0.1).scaled(FAN_SCALE),
            );
            self.machines.push(Machine {
                root,
                fan,
                wheel,
                wheel_turn: 0.0,
                fan_turn: 0.0,
                kick: 0.0,
            });
        }
        // The rainbow rises from behind the hills (over the sun, under the
        // land); the wash sweeps over the backdrop, under the blowers.
        if let Some(&mesh) = self.arc_meshes.first() {
            let arc = ctx.spawn_mesh(mesh, None, Tf::at(0.0, ARC_Y, z::STAGE + 0.7));
            ctx.set_visible(arc, false);
            self.arc = Some(arc);
        }
        let wash = ctx.spawn_mesh(self.wash_mesh, None, Tf::at(0.0, 0.0, z::STAGE_FRONT + 1.0));
        ctx.set_visible(wash, false);
        self.wash = Some(wash);
    }

    pub fn clear(&mut self, ctx: &mut Ctx) {
        self.rest(ctx);
        for f in self.fading.drain(..) {
            ctx.despawn(f.node);
        }
        for m in self.machines.drain(..) {
            ctx.despawn(m.root);
        }
        for n in [self.arc.take(), self.wash.take()].into_iter().flatten() {
            ctx.despawn(n);
        }
    }

    /// Clears the sky and stops the motors, keeping the blowers (the
    /// count-in and the results).
    pub fn rest(&mut self, ctx: &mut Ctx) {
        for b in self.bubbles.drain(..) {
            ctx.despawn(b.node);
        }
        self.end_celebration(ctx);
        if self.hum != 0.0 {
            self.hum = 0.0;
            ctx.hum(0.0);
        }
        self.run = None;
        self.next_at = self.time + 0.4;
        self.sent = [0; 2];
        self.until_rainbow = self.first_rainbow;
    }

    /// The side behind gets the next bubble more often (left 0, right 1).
    fn fair_side(&mut self) -> usize {
        let behind = self.sent[1] as f32 - self.sent[0] as f32;
        let left = (0.5 + 0.12 * behind).clamp(0.12, 0.88);
        if self.rand() < left { 0 } else { 1 }
    }

    /// A new run: a burst to one side, a flurry both ways, or a lone one.
    fn new_run(&mut self, playing: bool) -> Run {
        let r = self.rand();
        if !playing {
            // Between rounds: an occasional few, gently.
            let left = 1 + (self.rand() * 2.0) as u32;
            let side = Some(self.fair_side());
            return Run {
                left,
                gap: (0.25, 0.5),
                side,
            };
        }
        if r < 0.18 {
            // A flurry: lots, quickly, both ways.
            let left = 9 + (self.rand() * 7.0) as u32;
            Run {
                left,
                gap: (0.05, 0.13),
                side: None,
            }
        } else if r < 0.78 {
            // A burst, mostly to one side.
            let left = 3 + (self.rand() * 5.0) as u32;
            let side = Some(self.fair_side());
            Run {
                left,
                gap: (0.1, 0.32),
                side,
            }
        } else {
            // A lone bubble or two, slowly.
            let left = 1 + (self.rand() * 2.0) as u32;
            let side = Some(self.fair_side());
            Run {
                left,
                gap: (0.5, 0.9),
                side,
            }
        }
    }

    /// Whether the next bubble is a rainbow one, and the side it goes to
    /// (each in turn; held back while one is in the air or the sky is
    /// still celebrating).
    fn rainbow_next(&mut self) -> Option<usize> {
        self.until_rainbow = self.until_rainbow.saturating_sub(1);
        let busy = self.celebration.is_some() || self.bubbles.iter().any(|b| b.rainbow);
        if self.until_rainbow > 0 || busy {
            return None;
        }
        self.until_rainbow = RAINBOW_ONE_IN;
        let side = self.rainbow_side;
        self.rainbow_side = 1 - side;
        Some(side)
    }

    /// Shoots a bubble towards `side`: from the middle blower, arcing out
    /// over that side, or from that side's edge blower, in over it.
    fn shoot(&mut self, ctx: &mut Ctx, side: usize) {
        let half = ctx.field() * 0.5;
        // A rainbow bubble's turn picks its side.
        let turn = self.rainbow_next();
        let rainbow = turn.is_some();
        let side = turn.unwrap_or(side);
        let dir = if side == 0 { -1.0 } else { 1.0 };
        self.sent[side] += 1;
        let from_middle = self.rand() < MIDDLE_SHARE;
        let which = if from_middle {
            MIDDLE
        } else if side == 0 {
            LEFT
        } else {
            RIGHT
        };
        let solo = ctx.players().filter_map(|b| body_x(&b)).count() == 1;
        let (lo, hi) = landing_range(half.x, solo, from_middle);
        let aim = dir * self.range(lo, hi);
        // Sizes vary: mostly middling, now and then a tiny or a giant one
        // (a rainbow bubble is a big one).
        let size = self.rand();
        let r = if rainbow {
            self.range(76.0, 88.0)
        } else if size < 0.1 {
            self.range(24.0, 32.0)
        } else if size > 0.88 {
            self.range(80.0, 98.0)
        } else {
            self.range(36.0, 72.0)
        };
        // Most go high (the middle blower's always, arcing well over the
        // middle); the edge blowers' are sometimes low lobs.
        let lift = if from_middle {
            self.range(MIDDLE_LIFT.0, MIDDLE_LIFT.1)
        } else if self.rand() < 0.22 {
            self.range(560.0, 720.0)
        } else {
            self.range(760.0, 1100.0)
        };
        let fall = if rainbow {
            FALL_MIN
        } else {
            self.range(FALL_MIN, FALL_MAX)
        };
        let scale = blower_spot(half.x, which).1;
        let pos = Self::base(ctx, which) + NOZZLE * scale;
        let vel = Vec2::new(launch_vx(pos.x, aim, lift, fall, from_middle), lift);
        self.count += 1;
        let surprise = (!rainbow && self.count % SURPRISE_ONE_IN == 0)
            .then(|| (self.count / SURPRISE_ONE_IN) as usize % self.surprise_meshes.len().max(1));
        let mesh = if rainbow {
            self.rainbow_mesh
        } else {
            self.bubble_mesh
        };
        let node = ctx.spawn_mesh(mesh, None, Tf::at_v(pos, z::EFFECT).scaled(r * 0.2));
        let shine =
            rainbow.then(|| ctx.spawn_mesh(self.shine_mesh, Some(node), Tf::at(0.0, 0.0, 0.05)));
        if let Some(k) = surprise {
            ctx.spawn_mesh(
                self.surprise_meshes[k],
                Some(node),
                Tf::at(0.0, 0.0, -0.05).scaled(0.95),
            );
        }
        // Simulator bots chase them (autoplay tests).
        ctx.bot_target(node);
        let phase = self.rand() * std::f32::consts::TAU;
        self.bubbles.push(Bubble {
            node,
            shine,
            pos,
            vel,
            r,
            fall,
            aim,
            age: 0.0,
            phase,
            surprise,
            rainbow,
        });
        // A puff of air at the wheel, and the blower kicks.
        let puff = ctx.spawn_mesh(
            self.puff_mesh,
            None,
            Tf::at_v(pos, z::EFFECT - 0.5).scaled(24.0),
        );
        let lean = vel.x.signum();
        self.fading.push(Fading {
            node: puff,
            pos: pos + Vec2::new(lean * 10.0, 10.0),
            scale: 26.0 * scale,
            age: 0.0,
            life: 0.4,
            kind: Kind::Puff,
        });
        if let Some(m) = self.machines.get_mut(which) {
            m.kick = 1.0;
        }
    }

    /// A rainbow bubble popped: the rainbow rises, the colours sweep
    /// across and sparkles shower down (again from the top if it was
    /// already going).
    fn celebrate(&mut self, ctx: &mut Ctx) {
        let half = ctx.field() * 0.5;
        let warm = ctx.thermal_level() > 0;
        let mut c = self.celebration.take().unwrap_or(Celebration {
            age: 0.0,
            level: 0,
            sparkles: Vec::new(),
        });
        c.age = c.age.min(RAINBOW_IN);
        let count = SHOWER[warm as usize].saturating_sub(c.sparkles.len());
        for _ in 0..count {
            let k = (self.rand() * self.sparkle_meshes.len() as f32) as usize;
            let Some(&mesh) = self.sparkle_meshes.get(k) else {
                break;
            };
            let pos = Vec2::new(
                self.range(-half.x + 40.0, half.x - 40.0),
                half.y + self.range(30.0, 520.0),
            );
            let size = self.range(12.0, 22.0);
            // Behind the players: the sky sparkles, the players stay clear.
            let node = ctx.spawn_mesh(mesh, None, Tf::at_v(pos, z::AVATAR - 1.0).scaled(size));
            let (fall, spin, phase) = (
                self.range(300.0, 430.0),
                self.range(-3.0, 3.0),
                self.rand() * std::f32::consts::TAU,
            );
            c.sparkles.push(Sparkle {
                node,
                pos,
                fall,
                spin,
                size,
                phase,
            });
        }
        if let Some(wash) = self.wash {
            ctx.set_visible(wash, !warm);
        }
        self.celebration = Some(c);
    }

    fn end_celebration(&mut self, ctx: &mut Ctx) {
        if let Some(c) = self.celebration.take() {
            for s in c.sparkles {
                ctx.despawn(s.node);
            }
        }
        for n in [self.arc, self.wash].into_iter().flatten() {
            ctx.set_visible(n, false);
        }
    }

    /// The celebration's frame: the rainbow fades in and out (a mesh per
    /// step), the wash moves across, the sparkles fall and twirl.
    fn celebration_step(&mut self, ctx: &mut Ctx, dt: f32) {
        let Some(c) = self.celebration.as_mut() else {
            return;
        };
        c.age += dt;
        if c.age >= RAINBOW_SECS {
            self.end_celebration(ctx);
            return;
        }
        let half = ctx.field() * 0.5;
        let fade = (c.age / RAINBOW_IN)
            .min((RAINBOW_SECS - c.age) / RAINBOW_OUT)
            .clamp(0.0, 1.0);
        let level = (fade * FADE_STEPS as f32).ceil() as usize;
        if let Some(arc) = self.arc {
            if level != c.level {
                if level == 0 {
                    ctx.set_visible(arc, false);
                } else {
                    ctx.set_mesh(arc, self.arc_meshes[level - 1]);
                    if c.level == 0 {
                        ctx.set_visible(arc, true);
                    }
                }
            }
            // It rises a little out of the hills as it comes.
            let rise = (c.age / RAINBOW_IN).min(1.0);
            ctx.set_transform(
                arc,
                Tf::at(0.0, ARC_Y, z::STAGE + 0.7).scaled(0.88 + 0.12 * rise * (2.0 - rise)),
            );
        }
        c.level = level;
        if let Some(wash) = self.wash {
            let w = half.x.max(960.0) * 1.8 * 0.5;
            let u = c.age / RAINBOW_SECS;
            ctx.set_transform(
                wash,
                Tf::at(
                    -(half.x + w) + u * 2.0 * (half.x + w),
                    0.0,
                    z::STAGE_FRONT + 1.0,
                ),
            );
        }
        let floor = -half.y + 40.0;
        let t = c.age;
        c.sparkles.retain_mut(|s| {
            s.pos.y -= s.fall * dt;
            if s.pos.y < floor {
                ctx.despawn(s.node);
                return false;
            }
            let at = s.pos + Vec2::new((t * 2.2 + s.phase).sin() * 30.0, 0.0);
            let twinkle = 1.0 + 0.25 * (t * 9.0 + s.phase).sin();
            ctx.set_transform(
                s.node,
                Tf::at_v(at, z::AVATAR - 1.0)
                    .rotated(t * s.spin)
                    .scaled(s.size * twinkle),
            );
            true
        });
    }

    /// Shoots, drifts, wobbles and pops the bubbles; returns this frame's
    /// pops (by a player; the ones that reach the grass pop by themselves).
    pub fn step(&mut self, ctx: &mut Ctx, t: f32, playing: bool) -> Vec<Pop> {
        let dt = ctx.dt().min(0.05);
        self.time += dt;
        let half = ctx.field() * 0.5;
        self.show(ctx);
        let hum = if playing { HUM } else { HUM_IDLE };
        if self.hum != hum {
            self.hum = hum;
            ctx.hum(hum);
        }
        // Shots: runs of bubbles with pauses between them, never on a beat.
        if self.time >= self.next_at && self.bubbles.len() < MAX_BUBBLES {
            if self.run.is_none() {
                self.run = Some(self.new_run(playing));
            }
            let (side, gap, done) = {
                let run = self.run.as_mut().unwrap();
                run.left -= 1;
                (run.side, run.gap, run.left == 0)
            };
            // Within a run, one in four goes the other way.
            let side = match side {
                Some(s) if self.rand() < 0.25 => 1 - s,
                Some(s) => s,
                None => self.fair_side(),
            };
            self.shoot(ctx, side);
            if done {
                self.run = None;
                // A pause before the next run: short or long (longer on a
                // warm phone and between rounds).
                let warm = if ctx.thermal_level() > 0 { 1.5 } else { 1.0 };
                let pause = if !playing {
                    self.range(2.2, 4.5)
                } else if self.rand() < 0.3 {
                    self.range(2.0, 3.4)
                } else {
                    self.range(0.5, 1.6)
                };
                self.next_at = self.time + pause * warm;
            } else {
                self.next_at = self.time + self.range(gap.0, gap.1);
            }
        }
        // The blowers: the wheels turn and the fans whir (faster as they
        // shoot), each body hops a little with its shots.
        for (which, m) in self.machines.iter_mut().enumerate() {
            let (_, scale, face) = blower_spot(half.x, which);
            m.kick = (m.kick - dt * 5.0).max(0.0);
            m.wheel_turn -= dt * (1.2 + 5.0 * m.kick);
            m.fan_turn -= dt * (9.0 + 14.0 * m.kick);
            let hop = 5.0 * m.kick * m.kick;
            let chug = (t * 20.0 + which as f32 * 2.1).sin().abs() * 1.5;
            let squash = Vec2::new(
                face * scale * (1.0 - 0.03 * m.kick),
                scale * (1.0 + 0.04 * m.kick),
            );
            ctx.set_transform(
                m.root,
                Tf::at_v(
                    Self::base(ctx, which) + Vec2::new(0.0, hop + chug),
                    z::STAGE_FRONT + 3.0,
                )
                .scaled_xy(squash),
            );
            ctx.set_transform(m.wheel, Tf::at_v(WHEEL, 0.0).rotated(m.wheel_turn));
            ctx.set_transform(
                m.fan,
                Tf::at_v(FAN, 0.1).scaled(FAN_SCALE).rotated(m.fan_turn),
            );
        }
        // Hands, head and feet.
        let mut touches: Vec<(usize, Vec2)> = Vec::new();
        for slot in 0..MAX_PLAYERS {
            if let Some(b) = ctx.player(slot) {
                for j in [
                    lm::LEFT_WRIST,
                    lm::RIGHT_WRIST,
                    lm::NOSE,
                    lm::LEFT_ANKLE,
                    lm::RIGHT_ANKLE,
                ] {
                    if let Some(p) = b.joint(j) {
                        touches.push((slot, p));
                    }
                }
            }
        }
        // Two players: the middle line is nobody's (bubbles rising there
        // can't be popped yet).
        let shared = ctx.player_count() >= 2;
        let floor = -half.y + 70.0;
        let mut pops = Vec::new();
        let mut keep = Vec::with_capacity(self.bubbles.len());
        for mut b in self.bubbles.drain(..) {
            b.age += dt;
            fly(&mut b.pos, &mut b.vel, b.aim, b.fall, dt);
            b.pos.x = b.pos.x.clamp(-half.x + b.r, half.x - b.r);
            if b.pos.y > half.y - b.r {
                b.pos.y = half.y - b.r;
                b.vel.y = b.vel.y.min(0.0);
            }
            let grown = (b.age / GROW_SECS).min(1.0);
            let r = b.r * (0.2 + 0.8 * grown * grown * (3.0 - 2.0 * grown));
            let wobble = (t * 1.6 + b.phase).sin() * grown;
            let at = b.pos + Vec2::new(wobble * 22.0, 0.0);
            let poppable = grown > 0.5 && !(shared && at.x.abs() < CENTRE_BAND);
            let hit = if poppable {
                touches
                    .iter()
                    .find(|(_, p)| p.distance(at) < r + TOUCH)
                    .map(|(s, _)| *s)
            } else {
                None
            };
            if let Some(by) = hit {
                ctx.despawn(b.node);
                pops.push((Some(by), at, r, b.surprise, b.rainbow));
            } else if at.y < floor + r * 0.6 && b.vel.y < 0.0 {
                // Landed on the grass: it pops by itself (a surprise still
                // floats free).
                ctx.despawn(b.node);
                pops.push((None, at, r, b.surprise, b.rainbow));
            } else {
                // A soap bubble's shimmer: a slight squash and stretch (and
                // a stretch while it shoots up); a rainbow one's colours
                // swirl round (its shine stays put).
                let squash =
                    1.0 + 0.04 * (t * 3.1 + b.phase).sin() - (b.vel.y / 6000.0).clamp(0.0, 0.12);
                let swirl = if b.rainbow { t * 1.4 + b.phase } else { 0.0 };
                ctx.set_transform(
                    b.node,
                    Tf::at_v(at, z::EFFECT)
                        .rotated(swirl)
                        .scaled_xy(Vec2::new(r * squash, r / squash)),
                );
                if let Some(shine) = b.shine {
                    ctx.set_transform(shine, Tf::at(0.0, 0.0, 0.05).rotated(-swirl));
                }
                keep.push(b);
            }
        }
        self.bubbles = keep;
        let mut out = Vec::new();
        for (by, at, r, surprise, rainbow) in pops {
            let node = ctx.spawn_mesh(
                self.splash_mesh,
                None,
                Tf::at_v(at, z::EFFECT + 1.0).scaled(r),
            );
            self.fading.push(Fading {
                node,
                pos: at,
                scale: r,
                age: 0.0,
                life: 0.3,
                kind: Kind::Splash,
            });
            if let Some(k) = surprise {
                let node = ctx.spawn_mesh(
                    self.surprise_meshes[k],
                    None,
                    Tf::at_v(at, z::EFFECT + 1.5).scaled(r),
                );
                self.fading.push(Fading {
                    node,
                    pos: at,
                    scale: r * 1.1,
                    age: 0.0,
                    life: FLOAT_SECS,
                    kind: Kind::Surprise,
                });
            }
            if let Some(by) = by {
                if rainbow {
                    self.celebrate(ctx);
                }
                out.push(Pop {
                    by,
                    at,
                    surprise: surprise.is_some(),
                    rainbow,
                });
            } else {
                ctx.sound("core:pop", 0.15);
            }
        }
        self.celebration_step(ctx, dt);
        // Splashes spread and vanish; surprises float up, wiggling, and
        // shrink away at the end; puffs swell and fade.
        self.fading.retain_mut(|f| {
            f.age += dt;
            if f.age >= f.life {
                ctx.despawn(f.node);
                return false;
            }
            let k = f.age / f.life;
            let tf = match f.kind {
                Kind::Splash => Tf::at_v(f.pos, z::EFFECT + 1.0).scaled(f.scale * (1.0 + 0.8 * k)),
                Kind::Puff => {
                    f.pos.y += 60.0 * dt;
                    Tf::at_v(f.pos, z::EFFECT - 0.5)
                        .scaled(f.scale * (0.6 + 0.9 * k) * (1.0 - k * k))
                }
                Kind::Surprise => {
                    f.pos.y += 170.0 * dt;
                    let grow = if k < 0.15 {
                        k / 0.15
                    } else if k > 0.8 {
                        (1.0 - k) / 0.2
                    } else {
                        1.0
                    };
                    Tf::at_v(
                        f.pos + Vec2::new((f.age * 5.0).sin() * 10.0, 0.0),
                        z::EFFECT + 1.5,
                    )
                    .rotated((f.age * 4.0).sin() * 0.25)
                    .scaled(f.scale * (0.6 + 0.6 * grow))
                }
            };
            ctx.set_transform(f.node, tf);
            true
        });
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Over many runs, the fairness keeps the two sides close.
    #[test]
    fn sides_even_out() {
        let mut b = Bubbles {
            seed: 1,
            next_at: 0.0,
            ..Bubbles::bare()
        };
        let mut worst = 0i32;
        for _ in 0..200 {
            let mut run = b.new_run(true);
            while run.left > 0 {
                run.left -= 1;
                let side = match run.side {
                    Some(s) if b.rand() < 0.25 => 1 - s,
                    Some(s) => s,
                    None => b.fair_side(),
                };
                b.sent[side] += 1;
                worst = worst.max((b.sent[0] as i32 - b.sent[1] as i32).abs());
            }
        }
        assert!(worst <= 14, "sides drifted {worst} apart");
        assert!((b.sent[0] as i32 - b.sent[1] as i32).abs() <= 10);
    }

    /// The sides take turns with the rainbow bubbles, one at a time.
    #[test]
    fn rainbows_take_turns() {
        let mut b = Bubbles::bare();
        let mut got = [0u32; 2];
        let mut sides = Vec::new();
        for _ in 0..(RAINBOW_FIRST + 4 * RAINBOW_ONE_IN) {
            if let Some(side) = b.rainbow_next() {
                got[side] += 1;
                sides.push(side);
            }
        }
        assert_eq!(got, [3, 2]);
        assert_eq!(sides, [0, 1, 0, 1, 0]);
        // Never while the sky is still celebrating.
        b.until_rainbow = 1;
        b.celebration = Some(Celebration {
            age: 0.0,
            level: 0,
            sparkles: Vec::new(),
        });
        assert_eq!(b.rainbow_next(), None);
        b.celebration = None;
        assert_eq!(b.rainbow_next(), Some(1));
    }

    /// Two players: from any blower, a bubble shot to a side flies out
    /// over it and comes down well clear of the middle line, at the spot
    /// it was blown to (and from the middle blower it is out of the middle
    /// band before it is head high).
    #[test]
    fn bubbles_land_clear_of_the_middle() {
        let half_x = 960.0;
        for from_middle in [true, false] {
            let (lo, hi) = landing_range(half_x, false, from_middle);
            assert!(lo >= CENTRE_CLEAR && hi <= half_x - OUTER_IN);
            for which in [LEFT, MIDDLE, RIGHT] {
                if (which == MIDDLE) != from_middle {
                    continue;
                }
                let dir = if which == LEFT { -1.0 } else { 1.0 };
                let shots = if from_middle {
                    [
                        (lo, MIDDLE_LIFT.1, FALL_MAX),
                        (lo, MIDDLE_LIFT.0, FALL_MIN),
                        (hi, MIDDLE_LIFT.1, FALL_MIN),
                        (hi, MIDDLE_LIFT.0, FALL_MAX),
                    ]
                } else {
                    [
                        (lo, 1100.0, FALL_MAX),
                        (hi, 760.0, FALL_MIN),
                        (lo, 560.0, FALL_MIN),
                        ((lo + hi) * 0.5, 720.0, 120.0),
                    ]
                };
                for (aim, lift, fall) in shots {
                    let aim = dir * aim;
                    let base = Vec2::new(blower_spot(half_x, which).0, -540.0 + BLOWER_UP);
                    let mut pos = base + NOZZLE * blower_spot(half_x, which).1;
                    let mut vel = Vec2::new(launch_vx(pos.x, aim, lift, fall, from_middle), lift);
                    let mut falling_x = Vec::new();
                    while pos.y > -470.0 {
                        fly(&mut pos, &mut vel, aim, fall, 1.0 / 60.0);
                        if pos.x.abs() < CENTRE_BAND {
                            assert!(
                                pos.y < 150.0 && vel.y > 0.0,
                                "rising over the middle at {pos:?}"
                            );
                        }
                        if vel.y < 0.0 && pos.y < 200.0 {
                            falling_x.push(pos.x);
                        }
                    }
                    for x in falling_x {
                        assert!(
                            x.abs() > CENTRE_CLEAR - 60.0,
                            "coming down at {x} (aim {aim})"
                        );
                    }
                    assert!((pos.x - aim).abs() < 60.0, "landed at {} for {aim}", pos.x);
                }
            }
        }
    }
}
