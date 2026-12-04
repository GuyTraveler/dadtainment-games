//! Hoops: basketball shooting in the lounge's gym corner, for one or two
//! players at one hoop (co-op: every basket goes into one shared count).
//! The look: the retro lounge by day, Glow Night on the lights chip; one
//! fixed, friendly distance; the shot is a one-handed push with a guide
//! hand (trained form), so both arms are up and it never reads as a
//! salute.
//!
//! The shot (`Shooter`): both hands come up near the head (the set, held a
//! moment), then one hand pushes up fast while the other stays up beside
//! it (the guide). A push with the guide hand dropped, or one arm alone,
//! isn't a shot: nothing is thrown and nothing is spoken, and a quiet cue
//! shows for 3 s over that player ("Keep the other hand up!", no sound).
//! Both hands pushing
//! together counts too (a small child's two-handed shot: both arms up).
//! The push's straightness and the guide's stillness give the shot's
//! quality; the assist carries every honest push to the rim, and most
//! drop. One that doesn't rolls away quietly: no word, no sound sting.
//!
//! The arc (2 or 3 minutes): a warm-up at the centre spot; then the spot
//! moves round the arc (always the same distance: the floor's painted arc)
//! with the camera gliding behind, then the hoop sliding on its track; the
//! last 30 s back at the centre for the finale. Every basket lights a lamp
//! under the board; five light the **Glow Net** once (12 s), and the
//! finale is the big Glow Net: a shining gold net, ribbons of light round
//! the rim, a halo and sparkles, the room's lamps dimmed, and every basket
//! counts double. (A glow, never fire wording.) The end cheers the shared total ("24 baskets together!"),
//! then the Play Card's end band.
//!
//! The gym is built once, at `GYM_X` beside the other rooms (world.rs),
//! from the lounge's own fittings (`world::Kit`), so the lights chip
//! dims it with everything else.

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{Alpha, Camera3, MaterialId, Mesh3, Pbr, Quat, Tf3, Vec3};
use dadtainment_sdk::ui::{Bob, PLAYER_COLORS, cream, gold, player_light, player_name, z};
use dadtainment_sdk::{Color, Ctx, Node, Shape, Tf, Vec2, mix};

use crate::Pops;
use crate::arms::{self, Arms};
use crate::mesh::{self, block, slab, tint};
use crate::paint::rgba;
use crate::world::{Place, World};

/// The gym's middle (far off to the side of the other rooms).
pub const GYM_X: f32 = 80.0;
/// The rim's height (a little under regulation: friendly for children)
/// and its radius (a touch wider than a real one).
const RIM_H: f32 = 2.75;
const RIM_R: f32 = 0.25;
const BALL_R: f32 = 0.12;
/// The rim's middle from the centre spot (the one fixed distance: every
/// spot is on the floor's arc at this radius), and the board behind it.
const DIST: f32 = 3.4;
const HOOP_Z: f32 = -3.4;
const BOARD_Z: f32 = HOOP_Z - 0.42;
const BACK_WALL: f32 = BOARD_Z - 0.22;
const FRONT_WALL: f32 = 6.0;
const ROOM_HALF: f32 = 5.0;
const CEILING: f32 = 4.6;
/// Two players stand this far either side of the spot (each in the
/// middle of their half of the screen).
const SPACING: f32 = 1.4;
const G: f32 = 9.0;
/// The new ball comes to the hands this long after a shot (s).
const RELOAD: f32 = 0.9;
/// Every basket lights a lamp under the board (nothing puts one out); all
/// five light the Glow Net, which shines this long (s) whatever happens.
/// The finale's last 30 s shine all the way.
const LAMPS: u32 = 5;
const FIRE_SECS: f32 = 12.0;
/// The warm-up and the finale, at the centre spot (s); the stretches of
/// the middle (each at a spot round the arc; the last one with the hoop
/// sliding on its track).
const WARM_UP: f32 = 30.0;
const FINALE: f32 = 30.0;
const STRETCH: f32 = 20.0;
/// The moving hoop: how far it slides each way (m) and its period (s).
const SLIDE: f32 = 0.55;
const SLIDE_SECS: f32 = 7.0;
/// The spots round the arc (radians from the centre line, + right): the
/// middle, the wings, the far wings. Always the same distance.
const SPOT_ANGLE: [f32; 5] = [0.0, -0.55, 0.55, -0.85, 0.85];
/// A clean push (this quality or better) is on its line: where it lands
/// is the aim's.
const CLEAN: f32 = 0.7;
/// The body's full turn moves the aim this far across at the rim (m).
const AIM_SPAN: f32 = 1.2;
/// Landing this close to the rim's middle (m) is a swish; this close, in
/// off the rim or the board; further, it rolls away (quietly).
const SWISH_WITHIN: f32 = 0.16;
const IN_WITHIN: f32 = 0.4;
/// Balls in play at once (two a player: one in the air, one coming).
const BALLS: usize = 4;
const DOTS: usize = 14;
const FLAMES: usize = 12;
const EMBERS: usize = 14;
const SPARKS: usize = 16;

// ---- the shot -------------------------------------------------------------

/// A hand this high (TL from the shoulder line, y up) counts as up.
const UP: f32 = -0.15;
/// The set is held this long before a push counts (s).
const SET_SECS: f32 = 0.15;
/// The push: the shooting hand rising this fast (TL/s), this far above
/// where the set held it, and reaching over the head.
const PUSH_V: f32 = 1.4;
const PUSH_RISE: f32 = 0.22;
const RELEASE_Y: f32 = 0.3;
/// The guide hand still up when the push ends.
const GUIDE_Y: f32 = -0.22;
/// A wrist gone this long (s) drops the set.
const DROPOUT: f32 = 0.35;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Form {
    /// Holding the ball (or the hands anywhere).
    Hold,
    /// Both hands up near the head: the set.
    Set,
    /// The push under way (the shooting hand, or None: both), and how long
    /// it has run: the shot counts once it ends with the guide hand up.
    Push(Option<usize>, f32),
}

/// A shot read from the body.
#[derive(Clone, Copy, Debug)]
pub struct Shot {
    /// The shooting hand (as labelled), or None: both pushed together.
    pub hand: Option<usize>,
    /// 0.3..1: the push's straightness and the guide hand's stillness.
    pub quality: f32,
    /// The push's speed (TL/s).
    pub speed: f32,
}

/// One player's shot reader (see the module's notes).
#[derive(Clone, Debug)]
pub struct Shooter {
    pub form: Form,
    up_for: f32,
    /// The hands where the set held them (the lowest point of the dip).
    start: [Vec2; 2],
    prev: Option<[Vec2; 2]>,
    vel: [Vec2; 2],
    /// The push's fastest (each hand).
    peak: [Vec2; 2],
    gone: f32,
    since: f32,
    /// A hand has come down since the last shot.
    lowered: bool,
    /// Since both hands were last together at the chest (s): a small
    /// child's two-handed push starts there.
    chest: f32,
    /// A push was read with the guide hand dropped (the game shows a quiet
    /// reminder; it takes this).
    pub rejected: bool,
}

impl Default for Shooter {
    fn default() -> Self {
        Shooter {
            form: Form::Hold,
            up_for: 0.0,
            start: [Vec2::ZERO; 2],
            prev: None,
            vel: [Vec2::ZERO; 2],
            peak: [Vec2::ZERO; 2],
            gone: 0.0,
            since: 10.0,
            lowered: true,
            chest: 10.0,
            rejected: false,
        }
    }
}

impl Shooter {
    pub fn reset(&mut self) {
        *self = Shooter::default();
    }

    /// One frame: `ready` when the player has a ball. Returns a shot the
    /// moment the push is read.
    pub fn update(&mut self, arms: Option<&Arms>, dt: f32, ready: bool) -> Option<Shot> {
        self.since += dt;
        let Some(h) = arms.and_then(|a| a.both()) else {
            self.gone += dt;
            if self.gone > DROPOUT {
                self.form = Form::Hold;
                self.up_for = 0.0;
                self.prev = None;
            }
            return None;
        };
        self.gone = 0.0;
        if let Some(p) = self.prev {
            let k = 1.0 - (-dt / 0.06).exp();
            for i in 0..2 {
                let v = (h[i] - p[i]) / dt.max(1e-3);
                self.vel[i] += (v - self.vel[i]) * k;
            }
        }
        self.prev = Some(h);
        let both_up = h[0].y > UP && h[1].y > UP;
        if !both_up {
            self.lowered = true;
        }
        let can_set = ready && (self.lowered || self.since > 1.8);
        // Both hands together at the chest (the two-handed push's start).
        let at_chest = h.iter().all(|p| (-0.75..-0.05).contains(&p.y)) && h[0].distance(h[1]) < 0.6;
        self.chest = if at_chest { 0.0 } else { self.chest + dt };
        match self.form {
            Form::Hold => {
                // A small child's shot: both hands push up together from
                // the chest, fast, over the head (both arms up).
                // (Right over the head, well past where a set holds the ball,
                // so lifting the ball into the set is never a shot.)
                let both_fast = (0..2).all(|i| self.vel[i].y > PUSH_V * 1.2 && h[i].y > 0.7);
                if ready && (self.lowered || self.since > 1.8) && both_fast && self.chest < 0.6 {
                    self.since = 0.0;
                    self.lowered = false;
                    self.up_for = 0.0;
                    let speed = self.vel[0].y.max(self.vel[1].y);
                    return Some(Shot {
                        hand: None,
                        quality: 0.8,
                        speed,
                    });
                }
                if both_up && can_set {
                    self.up_for += dt;
                    if self.up_for >= SET_SECS {
                        self.form = Form::Set;
                        self.start = h;
                    }
                } else {
                    self.up_for = 0.0;
                }
                None
            }
            Form::Set => {
                // The set's lowest point (its little dip) is where the push
                // starts from.
                for i in 0..2 {
                    if h[i].y < self.start[i].y {
                        self.start[i] = h[i];
                    }
                }
                let rise = [h[0].y - self.start[0].y, h[1].y - self.start[1].y];
                let pushing =
                    |i: usize| self.vel[i].y > PUSH_V && rise[i] > PUSH_RISE && h[i].y > RELEASE_Y;
                let push = match (pushing(0), pushing(1)) {
                    (true, true) => Some(None),
                    (true, false) => Some(Some(0)),
                    (false, true) => Some(Some(1)),
                    _ => None,
                };
                if let Some(hand) = push {
                    self.form = Form::Push(hand, 0.0);
                    self.peak = self.vel;
                } else if !both_up {
                    // Lowered (or the guide hand dropped): no shot, quietly.
                    self.form = Form::Hold;
                    self.up_for = 0.0;
                }
                None
            }
            Form::Push(hand, t) => {
                let t = t + dt;
                let s = hand.unwrap_or(if h[0].y - self.start[0].y > h[1].y - self.start[1].y {
                    0
                } else {
                    1
                });
                for i in 0..2 {
                    self.peak[i].y = self.peak[i].y.max(self.vel[i].y);
                }
                // The guide hand stays up through the push (both hands are
                // up in a two-handed shot): dropped, it's no shot.
                // (Near the head: up, and not flung out to the side.)
                let guide_up = hand.is_none_or(|i| h[1 - i].y > GUIDE_Y && h[1 - i].x.abs() < 0.6);
                if !guide_up {
                    self.form = Form::Hold;
                    self.up_for = 0.0;
                    self.rejected = ready;
                    return None;
                }
                // The push ends: the hand slows (or it's had its moment).
                let ended = self.vel[s].y < 0.5 * self.peak[s].y || t > 0.35;
                if !ended {
                    self.form = Form::Push(hand, t);
                    return None;
                }
                self.form = Form::Hold;
                self.up_for = 0.0;
                if !ready {
                    return None;
                }
                self.since = 0.0;
                self.lowered = false;
                let rise = (h[s].y - self.start[s].y).max(0.1);
                let drift = (h[s].x - self.start[s].x).abs() / rise;
                let guide_move = hand.map_or(0.0, |i| h[1 - i].distance(self.start[1 - i]));
                let quality = (1.0
                    - 0.6 * (drift - 0.25).clamp(0.0, 1.0)
                    - 0.4 * (guide_move - 0.3).clamp(0.0, 1.0))
                .clamp(0.3, 1.0);
                Some(Shot {
                    hand,
                    quality,
                    speed: self.peak[s].y,
                })
            }
        }
    }
}

// ---- the ball ---------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
enum Flight {
    /// In a player's hands.
    Held,
    /// On its arc to the rim: `make` drops it through (`then`: first off
    /// the rim or the board, a hop, and in).
    Arc {
        t: f32,
        from: Vec3,
        vel: Vec3,
        dur: f32,
        make: bool,
        then: Then,
    },
    /// Bouncing about after the rim (`net`: through the net this long).
    Free {
        vel: Vec3,
        net: f32,
    },
    Gone,
}

/// How a basket goes in.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Then {
    /// Straight in (or, not a basket, off the rim).
    Done,
    RimIn,
    BoardIn,
}

struct Ball {
    node: Node,
    shadow: Node,
    dots: [Node; DOTS],
    owner: usize,
    flight: Flight,
    pos: Vec3,
    spin: Quat,
    /// Since it left the arc (s): the dots fade, then the ball.
    after: f32,
    dots_on: bool,
    /// How this shot goes in (for the words: a swish is only a swish).
    way: Then,
}

/// Where the arc is `t` s in.
fn arc_at(from: Vec3, vel: Vec3, t: f32) -> Vec3 {
    from + vel * t + Vec3::new(0.0, -0.5 * G * t * t, 0.0)
}

/// The launch that takes a ball from `from` to `to` over an apex at
/// `apex` (height): its velocity and flight time.
fn launch(from: Vec3, to: Vec3, apex: f32) -> (Vec3, f32) {
    let apex = apex.max(from.y + 0.3).max(to.y + 0.3);
    let vy = (2.0 * G * (apex - from.y)).sqrt();
    let dur = vy / G + (2.0 * (apex - to.y) / G).sqrt();
    let h = Vec3::new(to.x - from.x, 0.0, to.z - from.z) / dur;
    (Vec3::new(h.x, vy, h.z), dur)
}

// ---- the game ---------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    Parked,
    Play,
    /// Time's up: the last balls land.
    Ending,
    Results,
}

/// A text node and what it shows.
struct Label(Node, String);

impl Label {
    fn set(&mut self, ctx: &mut Ctx, s: &str) {
        if self.1 != s {
            ctx.set_text(self.0, s);
            self.1 = s.to_string();
        }
    }
}

/// One player at the hoop.
struct Seat {
    shooter: Shooter,
    /// Their ball in hand (an index into the balls), the reload clock.
    ball: Option<usize>,
    reload: f32,
    /// Where they stand (gliding to the spot's place), and where it was
    /// last sent to the core.
    at: Vec3,
    placed: Option<Vec3>,
    ring: Node,
    cue: Label,
    shots: u32,
    idle: f32,
    /// Autoplay: the bot's shot clock and hands.
    bot_t: f32,
    bot_wait: f32,
    bot_right: bool,
    bot_hands: [Node; 2],
    here: bool,
    /// A push with the guide hand dropped: the reminder shows this long.
    note: f32,
    /// The held ball's place (smoothed between the hands).
    hold_at: Option<Vec3>,
    /// Their body's turn: where they aim across (m at the rim; facing the
    /// TV is the rim's middle).
    turning: dadtainment_sdk::Turning,
    aim: f32,
}

pub struct Hoops {
    state: State,
    clock: f32,
    /// The round's length (s) and how long it has run.
    total: f32,
    played: f32,
    baskets: u32,
    streak: u32,
    best_streak: u32,
    fire: bool,
    fired_once: bool,
    /// The spot in use (SPOT_ANGLE) and the camera's angle gliding to it.
    spot: usize,
    cam_angle: f32,
    seats: [Seat; 2],
    balls: Vec<Ball>,
    /// The hoop's moving parts: the net (it kicks), the streak lamps, the
    /// Glow Net (light ribbons, halo, sparkles, bursts).
    net: Node,
    net_kick: f32,
    lamps: [Node; 5],
    lamp_on: MaterialId,
    lamp_off: MaterialId,
    net_mat: MaterialId,
    net_fire: MaterialId,
    board: Node,
    board_mat: MaterialId,
    board_fire: MaterialId,
    /// The room's pendant bulbs, their usual look and dimmed.
    bulbs: Node,
    bulbs_mat: MaterialId,
    bulbs_dim: MaterialId,
    flames: Vec<Node>,
    halo: Node,
    embers: Vec<Node>,
    sparks: Vec<(Node, Vec3, Vec3, f32)>,
    fire_k: f32,
    /// The last basket: when, whose, and whether it was a swish.
    last_basket: Option<(f32, usize, bool)>,
    /// The hoop's group, how far across it has slid, and whether this is
    /// the moving-hoop stretch.
    hoop: Node,
    hoop_x: f32,
    moving: bool,
    moving_t: f32,
    /// The lamps lit towards the next Glow Net (every basket lights one;
    /// nothing puts one out), and how long the Glow Net has left to shine.
    lit: u32,
    fire_left: f32,
    fanfared: bool,
    /// The seconds the clock shows.
    shown_secs: u32,
    /// Glow Nets lit by the lamps before the finale (one at most: the
    /// finale's is the big one), and when the last cheer played.
    streak_fires: u32,
    cheered_at: f32,
    // ---- on screen
    on: bool,
    pill: Node,
    count: Node,
    clock_label: Node,
    chips: [Node; 2],
    screen: Vec<Node>,
    bobs: Vec<Bob>,
    pops: Pops,
    cheering: [bool; 2],
    seed: u32,
    /// The trail dots' glow in each player's colour.
    glows: [MaterialId; 4],
}

/// A torus lying flat (in XZ), its tube `r` round a ring of radius `big`.
fn torus(big: f32, r: f32, seg: u32, side: u32, c: Color) -> Mesh3 {
    let mut m = Mesh3::new();
    for i in 0..=seg {
        let a = i as f32 / seg as f32 * std::f32::consts::TAU;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        for j in 0..=side {
            let b = j as f32 / side as f32 * std::f32::consts::TAU;
            let n = d * b.cos() + Vec3::Y * b.sin();
            m.vertex(
                d * big + n * r,
                n,
                Some(Vec2::new(i as f32 / seg as f32, j as f32 / side as f32)),
                Some(c),
            );
        }
    }
    let w = side + 1;
    for i in 0..seg {
        for j in 0..side {
            let (a, b) = (i * w + j, (i + 1) * w + j);
            m.idx.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    m
}

/// A thin rod from `a` to `b` (net strands, struts).
fn rod(a: Vec3, b: Vec3, r: f32, c: Color) -> Mesh3 {
    let d = b - a;
    let len = d.length().max(1e-4);
    let rot = Quat::from_rotation_arc(Vec3::Y, d / len);
    let mut m = Mesh3::new();
    m.extend(
        &tint(Mesh3::cylinder(r, len, 5), c),
        &Tf3 {
            pos: a,
            rot,
            scale: Vec3::ONE,
        },
    );
    m
}

/// The knotted diamond net: strands zig-zagging between rings from the
/// rim (y 0) down to its narrow end, each knot a little bead.
fn net_mesh(c: Color) -> Mesh3 {
    let mut m = Mesh3::new();
    let around = 12;
    let rows = 4;
    let depth = 0.45;
    let at = |row: usize, k: f32| {
        let t = row as f32 / rows as f32;
        let r = RIM_R * (1.0 - 0.45 * t) - 0.01;
        let a = (k + if row % 2 == 1 { 0.5 } else { 0.0 }) / around as f32 * std::f32::consts::TAU;
        Vec3::new(a.cos() * r, -depth * t, a.sin() * r)
    };
    for row in 0..rows {
        for k in 0..around {
            let p = at(row, k as f32);
            let next_row = row + 1;
            // Down to both neighbours on the next ring (the diamonds).
            let off = if row % 2 == 1 { 0.0 } else { -1.0 };
            for dk in [0.0, 1.0] {
                m.extend(
                    &rod(p, at(next_row, k as f32 + dk + off), 0.006, c),
                    &Tf3::IDENTITY,
                );
            }
            m.extend(&tint(Mesh3::sphere(0.012, 5, 3), c), &Tf3::at_v(p));
        }
    }
    m
}

/// A basketball: orange with its dark seams (the material tints it).
fn ball_mesh() -> Mesh3 {
    let mut m = Mesh3::sphere(BALL_R, 24, 16);
    let orange = Color::srgb(0.95, 0.5, 0.18);
    let seam = Color::srgb(0.12, 0.06, 0.03);
    m.col = m
        .nrm
        .iter()
        .map(|n| {
            let n = Vec3::from(*n);
            // Two great circles and the two curved seams.
            let curve = (n.x.abs() - 0.62 * (1.0 - n.y * n.y).sqrt()).abs();
            let on = n.y.abs() < 0.045 || n.z.abs() < 0.045 || curve < 0.04;
            if on {
                seam.to_linear_array()
            } else {
                orange.to_linear_array()
            }
        })
        .collect();
    m
}

/// A ribbon of light (the Glow Net's): a soft upright beam on z = 0 facing
/// +Z, its base at y = 0 (near white) through gold to nothing at the top.
fn flame_mesh() -> Mesh3 {
    let mut m = Mesh3::new();
    let rows = 5;
    for j in 0..=rows {
        let t = j as f32 / rows as f32;
        let w = 0.045 * (1.0 - 0.5 * t) + 0.01;
        let c = if t < 0.3 {
            mix(
                Color::srgb(1.0, 0.98, 0.85),
                Color::srgb(1.0, 0.82, 0.35),
                t / 0.3,
            )
        } else {
            mix(
                Color::srgb(1.0, 0.82, 0.35),
                Color::srgb(0.0, 0.0, 0.0),
                (t - 0.3) / 0.7,
            )
        };
        for (x, col) in [
            (-w, Color::srgb(0.0, 0.0, 0.0)),
            (0.0, c),
            (w, Color::srgb(0.0, 0.0, 0.0)),
        ] {
            m.vertex(
                Vec3::new(x, t * 0.32, 0.0),
                Vec3::Z,
                Some(Vec2::new(x + 0.5, t)),
                Some(col),
            );
        }
    }
    for j in 0..rows {
        let (a, b) = (j * 3, (j + 1) * 3);
        for k in 0..2 {
            m.idx
                .extend([a + k, a + k + 1, b + k, b + k, a + k + 1, b + k + 1]);
        }
    }
    m
}

fn hexc(c: u32) -> Color {
    Color::srgb(
        ((c >> 16) & 255) as f32 / 255.0,
        ((c >> 8) & 255) as f32 / 255.0,
        (c & 255) as f32 / 255.0,
    )
}

fn lin(c: Color, k: f32) -> Vec3 {
    let a = c.to_linear_array();
    Vec3::new(a[0], a[1], a[2]) * k
}

fn add_mat(ctx: &mut Ctx, c: Color, k: f32) -> MaterialId {
    ctx.material3d(&Pbr {
        base: dadtainment_sdk::shade(c, k),
        unlit: true,
        alpha: Alpha::Add,
        fog: false,
        double_sided: true,
        ..Pbr::default()
    })
}

/// In the gym (x from its middle, y up, z from the centre spot).
fn gym(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(GYM_X + x, y, z)
}

/// Where the round is at `t` s of `total`: the spot (SPOT_ANGLE) and
/// whether the hoop is moving. The warm-up at the middle; then 20 s
/// stretches round the arc (the wings, then the far wings), the last before
/// the finale with the hoop sliding; the finale at the middle.
fn stretch_at(t: f32, total: f32) -> (usize, bool) {
    let middle = (total - WARM_UP - FINALE).max(0.0);
    if t < WARM_UP || t >= WARM_UP + middle {
        return (0, false);
    }
    let n = (middle / STRETCH).round().max(1.0) as usize;
    let k = (((t - WARM_UP) / (middle / n as f32)) as usize).min(n - 1);
    if k == n - 1 {
        return (0, true);
    }
    const ORDER: [usize; 4] = [1, 2, 3, 4];
    (ORDER[k % ORDER.len()], false)
}

/// The rim's middle (the hoop at the middle of its track).
fn rim() -> Vec3 {
    gym(0.0, RIM_H, HOOP_Z)
}

/// The spot `k` on the arc (the floor point between the players).
fn spot_point(angle: f32) -> Vec3 {
    gym(DIST * angle.sin(), 0.0, HOOP_Z + DIST * angle.cos())
}

/// The camera behind the spot at `angle`, the hoop in the upper third, the
/// players at the bottom (each in the middle of their half).
pub fn camera(angle: f32) -> Camera3 {
    let spot = spot_point(angle);
    let back = (spot - gym(0.0, 0.0, HOOP_Z)).normalize();
    let pos = spot + back * 3.4 + Vec3::Y * 2.3;
    let target = (spot + Vec3::Y * 1.0).lerp(rim(), 0.42);
    Camera3 {
        fov_y_deg: 46.0,
        ..Camera3::looking_at(pos, target)
    }
}

/// Where seat `s` stands at the spot at `angle` (`duo`: two players, a
/// side each).
fn stand_point(angle: f32, s: usize, duo: bool) -> Vec3 {
    let spot = spot_point(angle);
    let back = (spot - gym(0.0, 0.0, HOOP_Z)).normalize();
    let right = Vec3::Y.cross(back);
    if duo {
        spot + right * if s == 0 { -SPACING } else { SPACING }
    } else {
        spot
    }
}

/// Facing the hoop from `at` (the avatar's body faces -Z unturned).
fn facing(at: Vec3) -> Quat {
    let d = gym(0.0, 0.0, HOOP_Z) - at;
    Quat::from_rotation_y((-d.x).atan2(-d.z))
}

impl Hoops {
    pub fn new(ctx: &mut Ctx, world: &mut World) -> Hoops {
        let k = world.kit;
        let w = Color::WHITE;
        let cyan = hexc(0x22e6ff);
        let pink = hexc(0xff2fd0);
        // ---- materials (day, Glow Night)
        let paint = world.themed(
            ctx,
            Pbr {
                base: hexc(0x2f7a4a),
                roughness: 0.55,
                reflectance: 0.4,
                ..Pbr::default()
            },
            Pbr {
                base: hexc(0x1a1240),
                emissive: lin(hexc(0x5a3dc0), 0.5),
                roughness: 0.3,
                ..Pbr::default()
            },
        );
        let board_day = Pbr {
            base: hexc(0xfdf6e6),
            emissive: lin(hexc(0xffe6b8), 0.55),
            roughness: 0.25,
            reflectance: 0.6,
            ..Pbr::default()
        };
        let board_night = Pbr {
            base: hexc(0x120a2a),
            emissive: lin(hexc(0x2a1a60), 0.6),
            roughness: 0.2,
            ..Pbr::default()
        };
        let board_mat = world.themed(ctx, board_day, board_night);
        // (The board dims to a deep blue while the net glows, so the light
        // reads even with the lights on.)
        let board_fire = ctx.material3d(&Pbr {
            base: hexc(0x1a2448),
            emissive: lin(hexc(0x3a5aff), 0.3),
            roughness: 0.35,
            ..Pbr::default()
        });
        let target = world.themed(
            ctx,
            Pbr {
                base: hexc(0xd23a1e),
                roughness: 0.4,
                ..Pbr::default()
            },
            Pbr {
                base: cyan,
                emissive: lin(cyan, 4.0),
                unlit: true,
                ..Pbr::default()
            },
        );
        let pad = world.themed(
            ctx,
            Pbr {
                base: hexc(0x1f4f8a),
                roughness: 0.5,
                ..Pbr::default()
            },
            Pbr {
                base: hexc(0x0a0820),
                emissive: lin(cyan, 1.6),
                ..Pbr::default()
            },
        );
        let rim_mat = world.themed(
            ctx,
            Pbr {
                base: hexc(0xe0501a),
                roughness: 0.3,
                metallic: 0.7,
                ..Pbr::default()
            },
            Pbr {
                base: hexc(0xffd34a),
                emissive: lin(hexc(0xffb020), 4.0),
                unlit: true,
                ..Pbr::default()
            },
        );
        let net_mat = world.themed(
            ctx,
            Pbr {
                base: hexc(0xf6f2ea),
                roughness: 0.8,
                double_sided: true,
                ..Pbr::default()
            },
            Pbr {
                base: pink,
                emissive: lin(pink, 2.4),
                double_sided: true,
                ..Pbr::default()
            },
        );
        // The Glow Net: the net shining gold.
        let net_fire = ctx.material3d(&Pbr {
            base: hexc(0xfff0b0),
            emissive: lin(hexc(0xffd860), 6.0),
            unlit: true,
            double_sided: true,
            ..Pbr::default()
        });
        let ball_mat = world.themed(
            ctx,
            Pbr {
                base: Color::WHITE,
                emissive: lin(hexc(0xff7a30), 0.12),
                roughness: 0.65,
                reflectance: 0.35,
                ..Pbr::default()
            },
            Pbr {
                base: Color::WHITE,
                emissive: lin(hexc(0xff8a30), 1.6),
                roughness: 0.5,
                ..Pbr::default()
            },
        );
        let lamp_on = world.themed(
            ctx,
            Pbr::glow(hexc(0xffc040), 5.0),
            Pbr::glow(hexc(0xffd34a), 7.0),
        );
        let lamp_off = world.themed(
            ctx,
            Pbr {
                base: hexc(0x4a3020),
                roughness: 0.4,
                ..Pbr::default()
            },
            Pbr {
                base: hexc(0x2a1a50),
                emissive: lin(hexc(0x5a3dc0), 0.4),
                ..Pbr::default()
            },
        );

        // ---- the room
        let mut floor = Mesh3::new();
        let depth = FRONT_WALL - BACK_WALL;
        floor.extend(
            &slab(
                Vec3::new(ROOM_HALF * 2.0, 0.04, depth),
                Vec2::new(1.0, 0.6),
                w,
            ),
            &Tf3::at_v(gym(0.0, -0.02, BACK_WALL + depth * 0.5)),
        );
        // The painted key, and the arc every spot stands on (the one
        // distance), in chalk.
        let mut key = Mesh3::new();
        let key_len = 3.0;
        key.extend(
            &slab(Vec3::new(3.6, 0.004, key_len), Vec2::ONE, w),
            &Tf3::at_v(gym(0.0, 0.002, BACK_WALL + key_len * 0.5)),
        );
        let mut lines = Mesh3::new();
        for s in [-1.0f32, 1.0] {
            lines.extend(
                &slab(Vec3::new(0.05, 0.004, key_len), Vec2::ONE, w),
                &Tf3::at_v(gym(s * 1.8, 0.004, BACK_WALL + key_len * 0.5)),
            );
        }
        lines.extend(
            &slab(Vec3::new(3.65, 0.004, 0.05), Vec2::ONE, w),
            &Tf3::at_v(gym(0.0, 0.004, BACK_WALL + key_len)),
        );
        let segs = 40;
        for i in 0..segs {
            let a0 = -1.2 + 2.4 * i as f32 / segs as f32;
            let a1 = -1.2 + 2.4 * (i + 1) as f32 / segs as f32;
            let (p, q) = (
                spot_point(a0) + Vec3::Y * 0.004,
                spot_point(a1) + Vec3::Y * 0.004,
            );
            let mid = (p + q) * 0.5;
            let rot = Quat::from_rotation_y(-(q.z - p.z).atan2(q.x - p.x));
            lines.extend(
                &slab(Vec3::new(p.distance(q) + 0.01, 0.004, 0.05), Vec2::ONE, w),
                &Tf3 {
                    pos: mid,
                    rot,
                    scale: Vec3::ONE,
                },
            );
        }
        let mut walls = Mesh3::new();
        walls.extend(
            &slab(
                Vec3::new(ROOM_HALF * 2.0, CEILING, 0.2),
                Vec2::new(0.5, 0.5),
                w,
            ),
            &Tf3::at_v(gym(0.0, CEILING * 0.5, BACK_WALL - 0.1)),
        );
        walls.extend(
            &slab(
                Vec3::new(ROOM_HALF * 2.0, CEILING, 0.2),
                Vec2::new(0.5, 0.5),
                w,
            ),
            &Tf3::at_v(gym(0.0, CEILING * 0.5, FRONT_WALL)),
        );
        for s in [-1.0f32, 1.0] {
            walls.extend(
                &slab(Vec3::new(0.2, CEILING, depth), Vec2::new(0.5, 0.5), w),
                &Tf3::at_v(gym(s * ROOM_HALF, CEILING * 0.5, BACK_WALL + depth * 0.5)),
            );
        }
        let mut ceil = Mesh3::new();
        ceil.extend(
            &slab(Vec3::new(ROOM_HALF * 2.0, 0.2, depth), Vec2::ONE, w),
            &Tf3::at_v(gym(0.0, CEILING, BACK_WALL + depth * 0.5)),
        );
        // The starburst band along the back wall, over the board.
        let mut band = Mesh3::new();
        band.extend(
            &slab(
                Vec3::new(ROOM_HALF * 2.0, 0.66, 0.04),
                Vec2::new(0.25, 0.66),
                w,
            ),
            &Tf3::at_v(gym(0.0, 4.08, BACK_WALL + 0.03)),
        );
        let mut stars = Mesh3::new();
        for i in 0..8 {
            let x = (i as f32 - 3.5) * 1.22;
            if x.abs() < 0.8 {
                continue;
            }
            stars.extend(
                &mesh::starburst(0.24, 8, w),
                &Tf3::at_v(gym(x, 4.08, BACK_WALL + 0.06)),
            );
        }
        // Pendant lamps (over the sides, clear of the shots).
        let mut shades = Mesh3::new();
        let mut bulbs = Mesh3::new();
        let bulb = tint(Mesh3::sphere(0.1, 12, 8), w);
        for (x, zz) in [(-2.8f32, -1.6f32), (2.8, -1.6), (-2.8, 2.2), (2.8, 2.2)] {
            let y = 3.55;
            shades.extend(
                &mesh::lamp_shade(0.32, 0.3, CEILING - y - 0.3),
                &Tf3::at_v(gym(x, y, zz)),
            );
            bulbs.extend(&bulb, &Tf3::at_v(gym(x, y + 0.02, zz)));
        }
        // A red vinyl settee on the left, a ball rack on the right.
        let mut vinyl = Mesh3::new();
        vinyl.extend(
            &block(Vec3::new(0.8, 0.45, 2.8), Vec2::ONE, w),
            &Tf3::at_v(gym(-ROOM_HALF + 0.5, 0.0, 0.2)),
        );
        vinyl.extend(
            &block(Vec3::new(0.2, 0.8, 2.8), Vec2::ONE, w),
            &Tf3::at_v(gym(-ROOM_HALF + 0.12, 0.0, 0.2)),
        );
        let mut wood = Mesh3::new();
        wood.extend(
            &block(Vec3::new(0.6, 0.75, 1.8), Vec2::ONE, w),
            &Tf3::at_v(gym(ROOM_HALF - 0.4, 0.0, -0.2)),
        );
        // The hoop: the board, its target square and padded edge, the wall
        // arm, the rim on its bracket.
        let board_bottom = RIM_H - 0.15;
        let mut board = Mesh3::new();
        board.extend(
            &slab(Vec3::new(1.8, 1.05, 0.04), Vec2::ONE, w),
            &Tf3::at_v(gym(0.0, board_bottom + 0.525, BOARD_Z)),
        );
        let mut tgt = Mesh3::new();
        let front = BOARD_Z + 0.022;
        let (tw, th) = (0.59, 0.45);
        let ty = RIM_H + 0.02;
        for (cx, cy, sx, sy) in [
            (0.0, ty, tw, 0.05),
            (0.0, ty + th, tw, 0.05),
            (-tw * 0.5, ty + th * 0.5, 0.05, th),
            (tw * 0.5, ty + th * 0.5, 0.05, th),
        ] {
            tgt.extend(
                &slab(Vec3::new(sx, sy, 0.006), Vec2::ONE, w),
                &Tf3::at_v(gym(cx, cy, front)),
            );
        }
        let mut pads = Mesh3::new();
        for (cx, cy, sx, sy) in [
            (0.0, board_bottom, 1.86, 0.07),
            (0.0, board_bottom + 1.05, 1.86, 0.05),
            (-0.93, board_bottom + 0.525, 0.05, 1.1),
            (0.93, board_bottom + 0.525, 0.05, 1.1),
        ] {
            pads.extend(
                &slab(Vec3::new(sx, sy, 0.07), Vec2::ONE, w),
                &Tf3::at_v(gym(cx, cy, BOARD_Z)),
            );
        }
        let mut steel = Mesh3::new();
        for x in [-0.5f32, 0.5] {
            steel.extend(
                &slab(Vec3::new(0.06, 0.06, BOARD_Z - BACK_WALL), Vec2::ONE, w),
                &Tf3::at_v(gym(x, board_bottom + 0.4, (BOARD_Z + BACK_WALL) * 0.5)),
            );
        }
        let mut rim_m = torus(RIM_R, 0.014, 32, 6, w);
        // The bracket from the rim's back to the board (the board is
        // HOOP_Z - BOARD_Z behind the rim's middle).
        let gap = HOOP_Z - BOARD_Z;
        rim_m.extend(
            &slab(Vec3::new(0.16, 0.03, gap - RIM_R), Vec2::ONE, w),
            &Tf3::at(0.0, -0.01, -(RIM_R + gap) * 0.5),
        );
        rim_m.extend(
            &slab(Vec3::new(0.24, 0.16, 0.02), Vec2::ONE, w),
            &Tf3::at(0.0, -0.06, BOARD_Z - HOOP_Z + 0.03),
        );
        for i in 0..12 {
            let a = i as f32 / 12.0 * std::f32::consts::TAU;
            rim_m.extend(
                &tint(Mesh3::sphere(0.012, 5, 3), w),
                &Tf3::at(a.cos() * RIM_R, -0.018, a.sin() * RIM_R),
            );
        }
        let put = |ctx: &mut Ctx, m: &Mesh3, mat: MaterialId| {
            if !m.idx.is_empty() {
                let id = ctx.mesh3d(m);
                ctx.spawn3d(Some(id), Some(mat), None, Tf3::IDENTITY);
            }
        };
        put(ctx, &floor, k.boards);
        put(ctx, &key, paint);
        put(ctx, &lines, k.chalk);
        put(ctx, &walls, k.walls);
        put(ctx, &ceil, k.ceiling);
        put(ctx, &band, k.band);
        put(ctx, &stars, k.star);
        put(ctx, &shades, k.shade);
        // (The bulbs are their own node: they dim while the net glows.)
        let bulbs_mesh = ctx.mesh3d(&bulbs);
        let bulbs_node = ctx.spawn3d(Some(bulbs_mesh), Some(k.bulb), None, Tf3::IDENTITY);
        let bulbs_dim = ctx.material3d(&Pbr {
            base: hexc(0x4a3a2a),
            emissive: lin(hexc(0xffb860), 0.4),
            unlit: true,
            ..Pbr::default()
        });
        put(ctx, &vinyl, k.vinyl);
        put(ctx, &wood, k.dark_wood);
        // The hoop's parts hang from one group: it slides on its track in
        // the round's moving-hoop stretch (the children keep their gym
        // positions; the group moves them across).
        let hoop = ctx.spawn3d(None, None, None, Tf3::IDENTITY);
        let on_hoop = |ctx: &mut Ctx, m: &Mesh3, mat: MaterialId, tf: Tf3| {
            let id = ctx.mesh3d(m);
            ctx.spawn3d(Some(id), Some(mat), Some(hoop), tf)
        };
        on_hoop(ctx, &tgt, target, Tf3::IDENTITY);
        on_hoop(ctx, &pads, pad, Tf3::IDENTITY);
        on_hoop(ctx, &steel, k.steel, Tf3::IDENTITY);
        let board_node = on_hoop(ctx, &board, board_mat, Tf3::IDENTITY);
        on_hoop(ctx, &rim_m, rim_mat, Tf3::at_v(rim()));
        let net = on_hoop(
            ctx,
            &net_mesh(w),
            net_mat,
            Tf3::at_v(rim() + Vec3::Y * -0.015),
        );
        // The rack's balls.
        let bm = ctx.mesh3d(&ball_mesh());
        for i in 0..3 {
            ctx.spawn3d(
                Some(bm),
                Some(ball_mat),
                None,
                Tf3::at_v(gym(ROOM_HALF - 0.4, 0.75 + BALL_R, -0.75 + i as f32 * 0.5)),
            );
        }
        // The night's planet on the back wall (only with the lights down).
        let (pm, pmat) = k.planet;
        let (rmesh, rmat) = k.planet_ring;
        let at = gym(-2.9, 2.5, BACK_WALL + 0.1);
        let p = ctx.spawn3d(
            Some(pm),
            Some(pmat),
            None,
            Tf3 {
                pos: at,
                rot: Quat::IDENTITY,
                scale: Vec3::new(0.55, 0.55, 0.06),
            },
        );
        world.night_only(ctx, p);
        // (The ring is a flat disc in XZ: tilted towards the room, never
        // squashed edge-on.)
        let r = ctx.spawn3d(
            Some(rmesh),
            Some(rmat),
            None,
            Tf3 {
                pos: at,
                rot: Quat::from_rotation_x(1.2) * Quat::from_rotation_z(0.35),
                scale: Vec3::new(0.62, 1.0, 0.62),
            },
        );
        world.night_only(ctx, r);
        world.set_spots(ctx, Place::Gym, [gym(0.0, 3.4, -1.6), gym(0.0, 3.4, 2.2)]);

        // ---- the streak lamps under the board
        let lamp_mesh = ctx.mesh3d(&tint(Mesh3::sphere(0.055, 12, 8), w));
        let lamps = core::array::from_fn(|i| {
            ctx.spawn3d(
                Some(lamp_mesh),
                Some(lamp_off),
                Some(hoop),
                Tf3::at_v(gym(
                    (i as f32 - 2.0) * 0.36,
                    board_bottom - 0.12,
                    BOARD_Z + 0.06,
                )),
            )
        });

        // ---- the Glow Net: ribbons of light round the rim, a halo, rising
        // sparkles, bursts
        let flame_mat = add_mat(ctx, Color::WHITE, 1.8);
        let flame_mesh = ctx.mesh3d(&flame_mesh());
        let flames: Vec<Node> = (0..FLAMES)
            .map(|_| {
                let n = ctx.spawn3d(Some(flame_mesh), Some(flame_mat), Some(hoop), Tf3::IDENTITY);
                ctx.set_visible(n, false);
                n
            })
            .collect();
        let halo_mesh = ctx.mesh3d(&mesh::ring(RIM_R + 0.02, RIM_R + 0.4, 32, hexc(0xffd860)));
        let halo_mat = add_mat(ctx, Color::WHITE, 1.2);
        let halo = ctx.spawn3d(
            Some(halo_mesh),
            Some(halo_mat),
            Some(hoop),
            Tf3::at_v(rim()),
        );
        ctx.set_visible(halo, false);
        let ember_mesh = ctx.mesh3d(&tint(Mesh3::sphere(0.018, 6, 4), Color::WHITE));
        let ember_mat = add_mat(ctx, hexc(0xfff0a0), 3.0);
        let embers: Vec<Node> = (0..EMBERS)
            .map(|_| {
                let n = ctx.spawn3d(Some(ember_mesh), Some(ember_mat), Some(hoop), Tf3::IDENTITY);
                ctx.set_visible(n, false);
                n
            })
            .collect();
        let spark_mat = add_mat(ctx, hexc(0xffd060), 4.0);
        let sparks = (0..SPARKS)
            .map(|_| {
                let n = ctx.spawn3d(Some(ember_mesh), Some(spark_mat), None, Tf3::IDENTITY);
                ctx.set_visible(n, false);
                (n, Vec3::ZERO, Vec3::ZERO, 0.0)
            })
            .collect();

        // ---- the balls, their shadows and trails; the floor rings
        let shadow_mesh = ctx.mesh3d(&mesh::disc(1.0, 20, Color::srgb(0.35, 0.33, 0.3), w));
        let dot_mesh = ctx.mesh3d(&tint(Mesh3::sphere(0.024, 8, 6), w));
        let mats = world.mats;
        let balls = (0..BALLS)
            .map(|_| {
                let node = ctx.spawn3d(Some(bm), Some(ball_mat), None, Tf3::IDENTITY);
                let shadow = ctx.spawn3d(Some(shadow_mesh), Some(mats.shadow), None, Tf3::IDENTITY);
                let dots = core::array::from_fn(|_| {
                    ctx.spawn3d(Some(dot_mesh), Some(mats.glows[0]), None, Tf3::IDENTITY)
                });
                for n in dots.iter().chain([&node, &shadow]) {
                    ctx.set_visible(*n, false);
                }
                Ball {
                    node,
                    shadow,
                    dots,
                    owner: 0,
                    flight: Flight::Gone,
                    pos: Vec3::ZERO,
                    spin: Quat::IDENTITY,
                    after: 0.0,
                    dots_on: false,
                    way: Then::Done,
                }
            })
            .collect();
        let ring_mesh = ctx.mesh3d(&mesh::ring(0.32, 0.52, 40, Color::WHITE));
        let seats = [0usize, 1].map(|s| {
            let ring = ctx.spawn3d(Some(ring_mesh), Some(mats.glows[s]), None, Tf3::IDENTITY);
            ctx.set_visible(ring, false);
            let cue = Label(
                ctx.spawn_text(
                    "",
                    38.0,
                    player_light(s),
                    5.0,
                    None,
                    Tf::at(0.0, -400.0, z::HUD),
                ),
                String::new(),
            );
            Seat {
                shooter: Shooter::default(),
                ball: None,
                reload: 0.0,
                at: stand_point(0.0, s, true),
                placed: None,
                ring,
                cue,
                shots: 0,
                idle: 0.0,
                bot_t: 0.0,
                bot_wait: 1.0 + s as f32 * 0.9,
                bot_right: s == 0,
                bot_hands: [0, 1].map(|_| ctx.spawn_empty(None, Tf::IDENTITY)),
                here: false,
                note: 0.0,
                hold_at: None,
                turning: dadtainment_sdk::Turning::new(),
                aim: 0.0,
            }
        });

        // ---- on screen: the shared count in its pill, the clock, the chips
        let mut pill = Shape::new();
        pill.rounded_rect(
            Vec2::ZERO,
            Vec2::new(420.0, 92.0),
            46.0,
            gold(),
            dadtainment_sdk::shade(gold(), 0.8),
        );
        pill.rounded_rect(
            Vec2::ZERO,
            Vec2::new(408.0, 80.0),
            40.0,
            rgba(0, 0, 0, 0.72),
            rgba(0, 0, 0, 0.72),
        );
        let pill_mesh = ctx.mesh(&pill, false);
        let pill = ctx.spawn_mesh(pill_mesh, None, Tf::at(0.0, 470.0, z::HUD));
        let count = ctx.spawn_text(
            "BASKETS 0",
            46.0,
            gold(),
            5.0,
            Some(pill),
            Tf::at(0.0, 2.0, 0.5),
        );
        let clock_label = ctx.spawn_text("", 30.0, cream(), 4.0, None, Tf::at(0.0, 400.0, z::HUD));
        let chips = [0usize, 1].map(|side| {
            let mut chip = Shape::new();
            chip.rounded_rect(
                Vec2::ZERO,
                Vec2::new(210.0, 64.0),
                32.0,
                rgba(0, 0, 0, 0.6),
                rgba(0, 0, 0, 0.6),
            );
            chip.circle(Vec2::new(-71.0, 0.0), 18.0, PLAYER_COLORS[side]);
            let chip = ctx.mesh(&chip, false);
            let n = ctx.spawn_mesh(chip, None, Tf::at(0.0, -490.0, z::HUD));
            ctx.spawn_text(
                player_name(side),
                34.0,
                Color::WHITE,
                3.0,
                Some(n),
                Tf::at(20.0, 0.0, 0.5),
            );
            n
        });
        let mut h = Hoops {
            state: State::Parked,
            clock: 0.0,
            total: 120.0,
            played: 0.0,
            baskets: 0,
            streak: 0,
            best_streak: 0,
            fire: false,
            fired_once: false,
            spot: 0,
            cam_angle: 0.0,
            seats,
            balls,
            net,
            net_kick: 10.0,
            lamps,
            lamp_on,
            lamp_off,
            net_mat,
            net_fire,
            board: board_node,
            board_mat,
            board_fire,
            bulbs: bulbs_node,
            bulbs_mat: k.bulb,
            bulbs_dim,
            flames,
            halo,
            embers,
            sparks,
            fire_k: 0.0,
            last_basket: None,
            hoop,
            hoop_x: 0.0,
            moving: false,
            moving_t: 0.0,
            lit: 0,
            fire_left: 0.0,
            fanfared: false,
            shown_secs: u32::MAX,
            streak_fires: 0,
            cheered_at: -100.0,
            on: false,
            pill,
            count,
            clock_label,
            chips,
            screen: Vec::new(),
            bobs: Vec::new(),
            pops: Pops::default(),
            cheering: [false; 2],
            seed: 0x7a3c_91e5,
            glows: mats.glows,
        };
        h.show(ctx, false);
        h
    }

    fn rand(&mut self) -> f32 {
        crate::rand(&mut self.seed)
    }

    /// The HUD and the moving parts on (playing) or off (parked).
    fn show(&mut self, ctx: &mut Ctx, on: bool) {
        self.on = on;
        for n in [self.pill, self.clock_label] {
            ctx.set_visible(n, on);
        }
        for s in 0..2 {
            ctx.set_visible(self.chips[s], false);
            ctx.set_visible(self.seats[s].ring, false);
            self.seats[s].cue.set(ctx, "");
        }
        if !on {
            for b in &mut self.balls {
                b.flight = Flight::Gone;
                ctx.set_visible(b.node, false);
                ctx.set_visible(b.shadow, false);
                for &d in &b.dots {
                    ctx.set_visible(d, false);
                }
                b.dots_on = false;
            }
            for s in &mut self.seats {
                s.ball = None;
            }
            self.set_fire(ctx, false);
            self.set_lamps(ctx, 0);
        }
    }

    /// From the Play Card (after the core's count-in): a round of
    /// `minutes`.
    pub fn start(&mut self, ctx: &mut Ctx, world: &mut World, minutes: u32) {
        self.total = minutes.clamp(1, 5) as f32 * 60.0;
        world.go(ctx, Place::Gym);
        self.go(ctx, State::Play);
    }

    fn go(&mut self, ctx: &mut Ctx, next: State) {
        for n in self.screen.drain(..) {
            ctx.despawn(n);
        }
        self.bobs.clear();
        self.state = next;
        self.clock = 0.0;
        match next {
            State::Parked => {
                self.pops.clear(ctx);
                self.uncheer(ctx);
                self.show(ctx, false);
                ctx.seat_limit(0);
            }
            State::Play => {
                self.pops.clear(ctx);
                self.uncheer(ctx);
                self.show(ctx, true);
                ctx.seat_limit(2);
                ctx.seats(op::SEATS_ROUND);
                ctx.avatar_fade(false);
                ctx.avatar_view(true);
                self.played = 0.0;
                self.baskets = 0;
                self.streak = 0;
                self.best_streak = 0;
                self.fired_once = false;
                self.last_basket = None;
                self.spot = 0;
                self.cam_angle = 0.0;
                self.hoop_x = 0.0;
                self.moving = false;
                self.moving_t = 0.0;
                ctx.set_transform3d(self.hoop, Tf3::IDENTITY);
                self.lit = 0;
                self.fire_left = 0.0;
                self.fanfared = false;
                self.shown_secs = u32::MAX;
                self.streak_fires = 0;
                self.cheered_at = -100.0;
                self.pops.spoke = None;
                self.set_fire(ctx, false);
                self.set_lamps(ctx, 0);
                ctx.set_text(self.count, "BASKETS 0");
                let duo = self.duo(ctx);
                for s in 0..2 {
                    let seat = &mut self.seats[s];
                    seat.shooter.reset();
                    seat.shots = 0;
                    seat.idle = 0.0;
                    seat.reload = 0.0;
                    seat.ball = None;
                    seat.at = stand_point(0.0, s, duo);
                    seat.placed = None;
                    seat.bot_t = 0.0;
                    seat.here = ctx.player(s).is_some();
                    seat.note = 0.0;
                    seat.hold_at = None;
                    // Their facing-the-TV turn, as the round starts: the
                    // rim's middle.
                    seat.turning.reset();
                    seat.aim = 0.0;
                    if let Some(b) = ctx.player(s) {
                        seat.turning.calibrate(&b);
                    }
                }
                ctx.log(&format!(
                    "hoops: a {:.0} s round, {}",
                    self.total,
                    if duo { "two players" } else { "one player" }
                ));
            }
            State::Ending => {}
            State::Results => self.enter_results(ctx),
        }
    }

    /// Two players at the hoop (else one, in the middle).
    fn duo(&self, ctx: &Ctx) -> bool {
        ctx.player(0).is_some() && ctx.player(1).is_some()
    }

    fn uncheer(&mut self, ctx: &mut Ctx) {
        for s in 0..2 {
            if std::mem::take(&mut self.cheering[s]) {
                ctx.avatar3d_pose(Some(s), None);
            }
        }
    }

    pub fn finished_for(&self) -> Option<f32> {
        (self.state == State::Results).then_some(self.clock)
    }

    /// KEEP PLAYING: the cheer goes while the core counts in again.
    pub fn put_away(&mut self, ctx: &mut Ctx) {
        for n in self.screen.drain(..) {
            ctx.despawn(n);
        }
        self.bobs.clear();
        self.pops.clear(ctx);
        self.uncheer(ctx);
    }

    pub fn park(&mut self, ctx: &mut Ctx) {
        if self.state != State::Parked {
            self.go(ctx, State::Parked);
        }
    }

    // ---- the Glow Net and the lamps -------------------------------------------

    fn set_lamps(&mut self, ctx: &mut Ctx, lit: u32) {
        for (i, &n) in self.lamps.iter().enumerate() {
            ctx.set_mesh3d(
                n,
                None,
                Some(if (i as u32) < lit {
                    self.lamp_on
                } else {
                    self.lamp_off
                }),
            );
        }
    }

    fn set_fire(&mut self, ctx: &mut Ctx, on: bool) {
        if self.fire == on {
            return;
        }
        self.fire = on;
        ctx.set_mesh3d(
            self.net,
            None,
            Some(if on { self.net_fire } else { self.net_mat }),
        );
        ctx.set_mesh3d(
            self.board,
            None,
            Some(if on { self.board_fire } else { self.board_mat }),
        );
        // The room's pendant lamps dim while the net glows (back up after).
        ctx.set_mesh3d(
            self.bulbs,
            None,
            Some(if on { self.bulbs_dim } else { self.bulbs_mat }),
        );
        if !on {
            self.fire_k = 0.0;
            for &n in self
                .flames
                .iter()
                .chain(self.embers.iter())
                .chain([&self.halo])
            {
                ctx.set_visible(n, false);
            }
        }
    }

    /// The light ribbons shimmer, the halo breathes, the sparkles rise;
    /// each basket's burst flies.
    fn draw_fire(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt();
        let t = ctx.time();
        if self.fire {
            self.fire_k = (self.fire_k + dt * 2.0).min(1.0);
            let k = self.fire_k;
            for (i, &n) in self.flames.iter().enumerate() {
                let a = i as f32 / FLAMES as f32 * std::f32::consts::TAU;
                let flick =
                    0.75 + 0.25 * (t * 11.0 + i as f32 * 1.9).sin() * (t * 7.3 + i as f32).cos();
                let p =
                    rim() + Vec3::new(a.cos() * (RIM_R + 0.01), -0.01, a.sin() * (RIM_R + 0.01));
                // Each card faces out from the rim's middle.
                let rot = Quat::from_rotation_y(-a + std::f32::consts::FRAC_PI_2);
                ctx.set_visible(n, true);
                let big = if self.finale() { 2.2 } else { 1.7 };
                ctx.set_transform3d(
                    n,
                    Tf3 {
                        pos: p,
                        rot,
                        scale: Vec3::new(big, big * flick * k, big),
                    },
                );
            }
            ctx.set_visible(self.halo, true);
            let s = (1.0 + 0.08 * (t * 3.0).sin()) * k;
            ctx.set_transform3d(
                self.halo,
                Tf3 {
                    pos: rim() + Vec3::Y * 0.005,
                    rot: Quat::IDENTITY,
                    scale: Vec3::new(s, 1.0, s),
                },
            );
            for (i, &n) in self.embers.iter().enumerate() {
                let phase = (t * 0.6 + i as f32 * 0.137).fract();
                let a = i as f32 * 2.4 + t * 0.5;
                let r = RIM_R * (0.6 + 0.6 * phase);
                ctx.set_visible(n, true);
                ctx.set_transform3d(
                    n,
                    Tf3 {
                        pos: rim() + Vec3::new(a.cos() * r, phase * 0.9, a.sin() * r),
                        rot: Quat::IDENTITY,
                        scale: Vec3::splat((1.0 - phase) * k),
                    },
                );
            }
        }
        for sp in &mut self.sparks {
            if sp.3 > 0.0 {
                sp.3 -= dt;
                sp.2.y -= 6.0 * dt;
                sp.1 += sp.2 * dt;
                if sp.3 <= 0.0 {
                    ctx.set_visible(sp.0, false);
                } else {
                    ctx.set_transform3d(
                        sp.0,
                        Tf3 {
                            pos: sp.1,
                            rot: Quat::IDENTITY,
                            scale: Vec3::splat((sp.3 / 0.7).min(1.0) * 1.4),
                        },
                    );
                }
            }
        }
    }

    fn burst(&mut self, ctx: &mut Ctx) {
        for i in 0..SPARKS {
            let a = i as f32 / SPARKS as f32 * std::f32::consts::TAU + self.rand();
            let up = 1.2 + 1.6 * self.rand();
            let v = Vec3::new(a.cos() * 1.6, up, a.sin() * 1.6);
            let n = self.sparks[i].0;
            ctx.set_visible(n, true);
            let at = self.rim_w();
            self.sparks[i] = (n, at, v, 0.5 + 0.3 * self.rand());
        }
    }

    // ---- per frame ----------------------------------------------------------------

    pub fn update(&mut self, ctx: &mut Ctx) {
        if self.state == State::Parked {
            return;
        }
        let dt = ctx.dt();
        self.clock += dt;
        for b in &self.bobs {
            b.update(ctx);
        }
        self.pops.update(ctx);
        let duo = self.duo(ctx);
        // Who's here: someone new gets their ball and a welcome.
        for s in 0..2 {
            let here = ctx.player(s).is_some();
            if here && !self.seats[s].here && self.state == State::Play {
                self.seats[s].shooter.reset();
                ctx.sound("core:join", 0.5);
                let x = self.half_x(ctx, s);
                self.pops.say(
                    ctx,
                    &format!("Welcome, {}!", player_name(s)),
                    player_light(s),
                    62.0,
                    Vec2::new(x, 60.0),
                    1.8,
                );
            }
            if !here && self.seats[s].here {
                // Gone: their ball goes back to the rack.
                if let Some(b) = self.seats[s].ball.take() {
                    self.balls[b].flight = Flight::Gone;
                }
            }
            self.seats[s].here = here;
        }
        match self.state {
            State::Play => {
                self.played += dt;
                self.arc(ctx);
                for s in 0..2 {
                    self.seat_step(ctx, s);
                }
                if self.played >= self.total {
                    ctx.log(&format!(
                        "hoops: time: {} baskets, best streak {}",
                        self.baskets, self.best_streak
                    ));
                    for s in 0..2 {
                        self.seats[s].cue.set(ctx, "");
                        if let Some(b) = self.seats[s].ball.take() {
                            self.balls[b].flight = Flight::Gone;
                        }
                    }
                    self.go(ctx, State::Ending);
                }
            }
            State::Ending => {
                let flying = self
                    .balls
                    .iter()
                    .any(|b| matches!(b.flight, Flight::Arc { .. }));
                if !flying && self.clock > 1.2 || self.clock > 3.0 {
                    self.go(ctx, State::Results);
                }
            }
            _ => {}
        }
        self.fly(ctx);
        self.draw(ctx, duo);
        self.draw_fire(ctx);
    }

    /// The round's arc: the spot moves round between the warm-up and the
    /// finale; the clock under the count.
    fn arc(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt();
        let t = self.played;
        let (want, moving) = stretch_at(t, self.total);
        if want != self.spot || moving != self.moving {
            self.spot = want;
            let finale = self.finale();
            ctx.sound("core:go", 0.3);
            let line = if moving && !self.moving {
                "The hoop is on the move! Turn to follow it!"
            } else {
                "New spot!"
            };
            self.moving = moving;
            ctx.log(&format!(
                "hoops: spot {want}{} at {t:.0} s",
                if moving { ", the hoop moving" } else { "" }
            ));
            // The finale: the big Glow Net shines to the end (its own call).
            if finale {
                self.light_fire(ctx, self.total, true);
            } else {
                self.pops
                    .say(ctx, line, cream(), 54.0, Vec2::new(0.0, 90.0), 2.2);
            }
        }
        // The moving hoop glides on its track (and back to the middle after).
        if self.moving {
            self.moving_t += dt;
        }
        let want_x = if self.moving {
            SLIDE * (self.moving_t / SLIDE_SECS * std::f32::consts::TAU).sin()
        } else {
            0.0
        };
        self.hoop_x += (want_x - self.hoop_x) * (1.0 - (-3.0 * dt).exp());
        ctx.set_transform3d(self.hoop, Tf3::at(self.hoop_x, 0.0, 0.0));
        // The Glow Net shines its time, then the lamps start again.
        if self.fire && !self.finale() {
            self.fire_left -= dt;
            if self.fire_left <= 0.0 {
                self.set_fire(ctx, false);
                self.lit = 0;
                self.set_lamps(ctx, 0);
            }
        }
        let left = (self.total - t).max(0.0).ceil() as u32;
        if left != self.shown_secs {
            self.shown_secs = left;
            ctx.set_text(self.clock_label, &format!("{}:{:02}", left / 60, left % 60));
        }
    }

    /// The Glow Net lights for `secs` (the first time with a fanfare).
    fn light_fire(&mut self, ctx: &mut Ctx, secs: f32, finale: bool) {
        self.fire_left = secs;
        self.lit = LAMPS;
        self.set_lamps(ctx, LAMPS);
        if self.fire && !finale {
            return;
        }
        self.set_fire(ctx, true);
        self.fired_once = true;
        if !std::mem::replace(&mut self.fanfared, true) || finale {
            ctx.sound("core:fanfare", 0.5);
            // (The finale has its own line: never the same one twice.)
            let line = if finale {
                "Last thirty seconds! The glow net is on!"
            } else {
                "Glow net! Every basket counts double!"
            };
            self.pops.speak(ctx, line, dadtainment_sdk::Voice::Bright);
        } else {
            ctx.sound("core:combo", 0.45);
        }
        ctx.sound("core:cheer", 0.35);
        let call = if finale {
            "Last 30 seconds: GLOW NET!\nEvery basket counts double!"
        } else {
            "GLOW NET!\nEvery basket counts double!"
        };
        self.pops
            .say(ctx, call, gold(), 70.0, Vec2::new(0.0, 80.0), 3.0);
        ctx.log(&format!("hoops: glow net at {:.0} s", self.played));
    }

    /// The rim's middle in the gym, where the hoop has slid to.
    fn rim_w(&self) -> Vec3 {
        rim() + Vec3::X * self.hoop_x
    }

    /// Where the hoop will be across `dt` s from now (on its track).
    fn hoop_x_at(&self, dt: f32) -> f32 {
        if self.moving {
            SLIDE * ((self.moving_t + dt) / SLIDE_SECS * std::f32::consts::TAU).sin()
        } else {
            self.hoop_x * (-3.0 * dt).exp()
        }
    }

    /// The finale (the last 30 s at the centre).
    fn finale(&self) -> bool {
        self.played >= self.total - FINALE
    }

    /// Where a seat's calls go across the screen.
    fn half_x(&self, ctx: &Ctx, s: usize) -> f32 {
        if self.duo(ctx) {
            if s == 0 { -480.0 } else { 480.0 }
        } else {
            -520.0
        }
    }

    fn seat_step(&mut self, ctx: &mut Ctx, s: usize) {
        let dt = ctx.dt();
        let body = ctx.player(s);
        let auto = ctx.autoplay();
        if body.is_none() && !(auto && s == 0 && ctx.player(1).is_none()) {
            self.seats[s].cue.set(ctx, "");
            return;
        }
        // A new ball to the hands after each shot.
        if self.seats[s].ball.is_none() {
            self.seats[s].reload -= dt;
            if self.seats[s].reload <= 0.0 {
                if let Some(i) = self.free_ball() {
                    self.balls[i].flight = Flight::Held;
                    self.balls[i].owner = s;
                    self.seats[s].ball = Some(i);
                    ctx.sound("core:pop2", 0.25);
                }
            }
        }
        let ready = self.seats[s].ball.is_some();
        // Autoplay: the bot's hands are led through the shot (read like
        // anyone's).
        let arms = body.as_ref().and_then(arms::read);
        if auto {
            if let Some(a) = &arms {
                self.bot_hands(ctx, s, a, ready);
            }
        }
        let mut shot = self.seats[s].shooter.update(arms.as_ref(), dt, ready);
        if shot.is_none() && ready && ctx.key_enter() && s == 0 {
            shot = Some(Shot {
                hand: Some(1),
                quality: 0.9,
                speed: 3.0,
            });
        }
        // Where they aim: their body's turn (their own facing-the-TV
        // neutral, a dead zone: facing the TV is the rim's middle); turned
        // to their right aims right. (Autoplay's bots turn with the hoop.)
        let lead = self.hoop_x_at(1.0);
        // (The finale: the balls come quicker.)
        let reload = if self.finale() { RELOAD * 0.65 } else { RELOAD };
        let seat = &mut self.seats[s];
        if let Some(b) = &body {
            // (Read up to the push, then held: the raised arms and a tipped
            // head don't move the aim as the ball goes.)
            let turn = seat.turning.update(b, dt);
            if !matches!(seat.shooter.form, Form::Push(..)) {
                seat.aim = turn * AIM_SPAN;
            }
        }
        if auto {
            seat.aim = lead;
        }
        seat.idle += dt;
        if let Some(sh) = shot {
            seat.idle = 0.0;
            seat.shots += 1;
            let i = seat.ball.take().unwrap_or(0);
            seat.reload = reload;
            self.shoot(ctx, s, i, sh);
        }
        // The cue: how to shoot, until they've shot a couple (and again
        // after a long still spell).
        let seat = &mut self.seats[s];
        // A push with the guide hand dropped: a quiet reminder (no sound).
        if std::mem::take(&mut seat.shooter.rejected) {
            seat.note = 3.0;
        }
        seat.note -= dt;
        let cue = if seat.note > 0.0 && seat.ball.is_some() {
            "Keep the other hand up!"
        } else if seat.ball.is_none() {
            ""
        } else if seat.shots < 2 || seat.idle > 12.0 {
            if seat.shooter.form == Form::Set {
                "Now push one hand up!"
            } else {
                "Ball up with both hands..."
            }
        } else {
            ""
        };
        seat.cue.set(ctx, cue);
    }

    /// A ball not in play (or the one longest bouncing about).
    fn free_ball(&self) -> Option<usize> {
        if let Some(i) = self.balls.iter().position(|b| b.flight == Flight::Gone) {
            return Some(i);
        }
        self.balls
            .iter()
            .enumerate()
            .filter(|(_, b)| matches!(b.flight, Flight::Free { .. }))
            .max_by(|a, b| a.1.after.total_cmp(&b.1.after))
            .map(|(i, _)| i)
    }

    /// The bot's hands through a shot: hold, set, a little dip, the push
    /// with the guide hand up, the follow-through, down.
    fn bot_hands(&mut self, ctx: &mut Ctx, s: usize, a: &Arms, ready: bool) {
        let dt = ctx.dt();
        let r = self.rand();
        let seat = &mut self.seats[s];
        if !ready && seat.bot_t <= 0.0 {
            return;
        }
        seat.bot_wait -= dt;
        if seat.bot_wait > 0.0 {
            return;
        }
        seat.bot_t += dt;
        let sg = if seat.bot_right { 1.0 } else { -1.0 };
        let hold = (Vec2::new(0.22 * sg, -0.6), Vec2::new(-0.22 * sg, -0.6));
        let keys = [
            (0.0, hold.0, hold.1),
            (0.5, Vec2::new(0.12 * sg, 0.5), Vec2::new(-0.16 * sg, 0.55)),
            (0.85, Vec2::new(0.12 * sg, 0.42), Vec2::new(-0.16 * sg, 0.5)),
            (1.1, Vec2::new(0.14 * sg, 1.1), Vec2::new(-0.16 * sg, 0.6)),
            (1.5, Vec2::new(0.13 * sg, 0.5), Vec2::new(-0.16 * sg, 0.6)),
            (1.9, hold.0, hold.1),
        ];
        let t = seat.bot_t;
        if t > 2.0 {
            seat.bot_t = 0.0;
            seat.bot_wait = 0.8 + 1.6 * r;
            seat.bot_right = r < 0.7;
            return;
        }
        let i = keys.iter().rposition(|k| k.0 <= t).unwrap_or(0);
        let (ka, kb) = (keys[i], keys[(i + 1).min(keys.len() - 1)]);
        let u = if kb.0 > ka.0 {
            ((t - ka.0) / (kb.0 - ka.0)).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let e = u * u * (3.0 - 2.0 * u);
        let shoot = a.to_world(ka.1.lerp(kb.1, e));
        let guide = a.to_world(ka.2.lerp(kb.2, e));
        // (Index 1 reaches with the right hand.)
        let (left, right) = if seat.bot_right {
            (guide, shoot)
        } else {
            (shoot, guide)
        };
        for (k, p) in [left, right].into_iter().enumerate() {
            ctx.set_transform(seat.bot_hands[k], Tf::at_v(p, 0.0));
            ctx.bot_reach(seat.bot_hands[k], k == 1, ctx.time() + 0.06);
        }
    }

    /// A shot: the ball leaves the hand on its arc, in through the rim
    /// (most of the time) or off it.
    fn shoot(&mut self, ctx: &mut Ctx, s: usize, i: usize, sh: Shot) {
        let from = self.balls[i].pos;
        let apex = RIM_H + 0.6 + 0.12 * (sh.speed / 3.0).clamp(0.0, 1.5);
        // Where it lands is the body's: the aim (their turn) against where
        // the hoop is as the ball gets there (it may be sliding on its
        // track: they turn to follow it). On the middle: a swish; a little
        // off: in off the rim or the board; well off: it rolls away. A loose
        // push (the guide hand wandering, the push drifting) lands a little
        // off its aim.
        let (_, flight) = launch(from, rim(), apex);
        let hoop_then = self.hoop_x_at(flight);
        let loose = if sh.quality >= CLEAN {
            0.0
        } else {
            0.1 + 0.2 * self.rand() * (1.0 - sh.quality)
        };
        let aim = self.seats[s].aim;
        let err = (aim - hoop_then).abs() + loose;
        let make = err < IN_WITHIN;
        let then = if !make || err < SWISH_WITHIN {
            Then::Done
        } else if self.rand() < 0.55 {
            Then::RimIn
        } else {
            Then::BoardIn
        };
        let side = if aim >= hoop_then { 1.0 } else { -1.0 };
        let (mut vel, mut dur) = (Vec3::ZERO, flight);
        for _ in 0..2 {
            let rim_then = rim() + Vec3::X * self.hoop_x_at(dur);
            let to = match then {
                _ if !make => {
                    // Off the rim on the side they aimed past.
                    let a = std::f32::consts::FRAC_PI_2 - side * (0.6 + 0.5 * self.rand());
                    rim_then + Vec3::new(a.cos() * RIM_R * 0.95, 0.03, a.sin() * RIM_R * 0.95)
                }
                Then::Done => {
                    rim_then
                        + Vec3::new((self.rand() - 0.5) * 0.06, 0.0, (self.rand() - 0.5) * 0.06)
                }
                Then::RimIn => rim_then + Vec3::new((self.rand() - 0.5) * 0.2, 0.03, RIM_R * 0.9),
                Then::BoardIn => {
                    rim_then
                        + Vec3::new(
                            (self.rand() - 0.5) * 0.3,
                            0.38,
                            -(HOOP_Z - BOARD_Z) + BALL_R + 0.03,
                        )
                }
            };
            (vel, dur) = launch(from, to, apex);
        }
        let b = &mut self.balls[i];
        b.flight = Flight::Arc {
            t: 0.0,
            from,
            vel,
            dur,
            make,
            then,
        };
        b.owner = s;
        b.after = 0.0;
        b.dots_on = true;
        b.way = then;
        for &d in &b.dots {
            ctx.set_mesh3d(d, None, Some(self.glows[s]));
            ctx.set_visible(d, false);
        }
        ctx.sound("toss.wav", 0.4);
        ctx.log(&format!(
            "hoops: P{} shoots ({}, quality {:.2}, {:.1} TL/s): {}",
            s + 1,
            match sh.hand {
                Some(h) =>
                    if h == 0 {
                        "left label"
                    } else {
                        "right label"
                    },
                None => "both hands",
            },
            sh.quality,
            sh.speed,
            if !make {
                "off the rim"
            } else if then == Then::Done {
                "swish"
            } else {
                "in off the rim or board"
            }
        ));
    }

    /// The balls in the air and on the floor.
    fn fly(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt().min(0.05);
        let mut scored: Vec<(usize, Then)> = Vec::new();
        let mut off = false;
        let hoop_x = self.hoop_x;
        for b in &mut self.balls {
            match b.flight {
                Flight::Arc {
                    t,
                    from,
                    vel,
                    dur,
                    make,
                    then,
                } => {
                    let t = t + dt;
                    if t >= dur && then != Then::Done {
                        // Off the rim (or the board) and in: a little hop to
                        // the rim's middle.
                        let at = arc_at(from, vel, dur);
                        b.pos = at;
                        ctx.sound(
                            if then == Then::RimIn {
                                "rim.wav"
                            } else {
                                "knock.wav"
                            },
                            0.3,
                        );
                        let rim_now = rim() + Vec3::X * hoop_x;
                        let (v2, d2) = launch(at, rim_now, at.y.max(rim_now.y) + 0.12);
                        b.flight = Flight::Arc {
                            t: 0.0,
                            from: at,
                            vel: v2,
                            dur: d2,
                            make: true,
                            then: Then::Done,
                        };
                    } else if t >= dur {
                        let at = arc_at(from, vel, dur);
                        b.pos = at;
                        b.after = 0.0;
                        if make {
                            // Through the net: down and a little towards the
                            // shooter.
                            b.flight = Flight::Free {
                                vel: Vec3::new(0.0, -2.0, 0.6),
                                net: 0.3,
                            };
                            scored.push((b.owner, b.way));
                        } else {
                            let c = rim() + Vec3::X * hoop_x;
                            let out = Vec3::new(at.x - c.x, 0.0, at.z - c.z).normalize_or(Vec3::Z);
                            b.flight = Flight::Free {
                                vel: out * 1.7 + Vec3::new(0.0, 1.4, 0.5),
                                net: 0.0,
                            };
                            ctx.sound("rim.wav", 0.2);
                            off = true;
                        }
                    } else {
                        b.flight = Flight::Arc {
                            t,
                            from,
                            vel,
                            dur,
                            make,
                            then,
                        };
                        b.pos = arc_at(from, vel, t);
                        b.spin = Quat::from_rotation_x(-t * 9.0);
                    }
                }
                Flight::Free { mut vel, mut net } => {
                    b.after += dt;
                    if net > 0.0 {
                        net -= dt;
                        vel *= 1.0 - 3.0 * dt;
                    }
                    vel.y -= G * dt;
                    b.pos += vel * dt;
                    if b.pos.y < BALL_R {
                        b.pos.y = BALL_R;
                        if vel.y < -0.9 {
                            ctx.sound("dribble.wav", (0.12 * -vel.y).min(0.45));
                        }
                        vel.y = -vel.y * 0.62;
                        vel.x *= 0.88;
                        vel.z *= 0.88;
                    }
                    // The board, the walls.
                    let local = b.pos - gym(0.0, 0.0, 0.0);
                    if local.z < BOARD_Z + 0.03 + BALL_R
                        && (local.x - hoop_x).abs() < 0.95
                        && (RIM_H - 0.2..RIM_H + 1.0).contains(&local.y)
                        && vel.z < 0.0
                    {
                        vel.z = -vel.z * 0.6;
                    }
                    if local.z < BACK_WALL + BALL_R && vel.z < 0.0 {
                        vel.z = -vel.z * 0.6;
                    }
                    if local.x.abs() > ROOM_HALF - 0.1 - BALL_R && vel.x * local.x > 0.0 {
                        vel.x = -vel.x * 0.6;
                    }
                    b.spin = b.spin * Quat::from_rotation_x(-vel.z * dt / BALL_R);
                    b.flight = Flight::Free { vel, net };
                    if b.after > 3.2 {
                        b.flight = Flight::Gone;
                    }
                }
                Flight::Held | Flight::Gone => {}
            }
        }
        if !scored.is_empty() {
            ctx.sound("swish.wav", 0.55);
        }
        for (s, way) in scored {
            self.basket(ctx, s, way);
        }
        if off {
            self.quiet_reset(ctx);
        }
    }

    /// A basket: the net kicks, the count goes up (double in the Glow Net), the
    /// streak lamps fill; a cheer by colour.
    fn basket(&mut self, ctx: &mut Ctx, s: usize, way: Then) {
        let worth = if self.fire { 2 } else { 1 };
        self.baskets += worth;
        self.streak += 1;
        self.best_streak = self.best_streak.max(self.streak);
        self.net_kick = 0.0;
        ctx.set_text(self.count, &format!("BASKETS {}", self.baskets));
        ctx.sound("core:golden", 0.45);
        let now = ctx.time();
        let x = self.half_x(ctx, s);
        let swish = way == Then::Done;
        let double = self
            .last_basket
            .is_some_and(|(t, o, _)| o != s && now - t < 1.0);
        let both_swish = swish && self.last_basket.is_some_and(|(_, _, w)| w);
        self.last_basket = Some((now, s, swish));
        // Every basket lights a lamp; all five light the Glow Net (once
        // before the finale: the finale's is the big one).
        // (After it they stay dark until the finale lights them all.)
        if !self.fire && self.streak_fires == 0 {
            self.lit = (self.lit + 1).min(LAMPS);
            self.set_lamps(ctx, self.lit);
        }
        // (Calls sit under the rim, never over the hoop.)
        if !self.fire && self.streak_fires == 0 && self.lit >= LAMPS {
            self.streak_fires += 1;
            self.light_fire(ctx, FIRE_SECS, false);
        } else if double {
            ctx.sound("core:combo", 0.45);
            self.pops.say(
                ctx,
                if both_swish {
                    "Double swish!"
                } else {
                    "Two in!"
                },
                gold(),
                66.0,
                Vec2::new(0.0, 60.0),
                1.6,
            );
        } else {
            // The words match the shot: a swish only for a clean drop.
            let line = match way {
                Then::RimIn => "Off the rim and in!".to_string(),
                Then::BoardIn => "Off the board and in!".to_string(),
                Then::Done if self.fire => ["Glowing!", "Shining bright!", "Sparkly swish!"]
                    [self.baskets as usize % 3]
                    .to_string(),
                Then::Done => match (self.baskets as usize + s) % 3 {
                    0 => "Swish!".to_string(),
                    1 => format!("Swish! Nice shot, {}!", player_name(s)),
                    _ => "Nothing but net!".to_string(),
                },
            };
            self.pops
                .say(ctx, &line, player_light(s), 58.0, Vec2::new(x, 60.0), 1.4);
            if self.baskets <= 2 && swish {
                self.pops
                    .speak(ctx, "Swish! Nice shot!", dadtainment_sdk::Voice::Bright);
            }
        }
        if self.fire {
            self.burst(ctx);
            // (The crowd, at most every few seconds.)
            if now - self.cheered_at > 4.0 {
                self.cheered_at = now;
                ctx.sound("core:cheer", 0.25);
            }
        }
    }

    /// One that didn't drop: only the best-run count starts again (no
    /// word, no sound; the lamps and the Glow Net stay as they are).
    fn quiet_reset(&mut self, _ctx: &mut Ctx) {
        self.streak = 0;
    }

    /// Everything in 3D: the camera gliding behind the spot, each player at
    /// their place, the balls (in hands, flying, bouncing), their trails,
    /// the net's kick, the rings at their feet; the chips.
    fn draw(&mut self, ctx: &mut Ctx, duo: bool) {
        let dt = ctx.dt();
        let k = 1.0 - (-2.2 * dt).exp();
        let want = SPOT_ANGLE[self.spot];
        self.cam_angle += (want - self.cam_angle) * k;
        let angle = self.cam_angle;
        ctx.camera3d(&camera(angle));
        let playing = matches!(self.state, State::Play | State::Ending | State::Results);
        for s in 0..2 {
            let here = ctx.player(s).is_some();
            let target = stand_point(angle, s, duo);
            let seat = &mut self.seats[s];
            seat.at = seat.at.lerp(target, 1.0 - (-4.0 * dt).exp());
            let at = seat.at;
            if here && playing {
                if seat.placed.is_none_or(|q| q.distance(at) > 0.004) {
                    ctx.avatar3d_place(s, at, facing(at), 1.0, 0.0);
                    seat.placed = Some(at);
                }
                ctx.set_visible(seat.ring, self.state == State::Play);
                ctx.set_transform3d(seat.ring, Tf3::at_v(at + Vec3::Y * 0.006));
            } else {
                ctx.set_visible(seat.ring, false);
            }
            let chip_x = if duo {
                if s == 0 { -815.0 } else { 815.0 }
            } else {
                -815.0
            };
            ctx.set_visible(self.chips[s], here && self.on);
            ctx.set_transform(self.chips[s], Tf::at(chip_x, -490.0, z::HUD));
            let cue_x = if duo {
                if s == 0 { -480.0 } else { 480.0 }
            } else {
                0.0
            };
            ctx.set_transform(seat.cue.0, Tf::at(cue_x, -330.0, z::HUD));
        }
        // The held balls: between the avatar's hands, a little in front.
        for s in 0..2 {
            let Some(i) = self.seats[s].ball else {
                continue;
            };
            let at = self.seats[s].at;
            let fwd = facing(at) * -Vec3::Z;
            let hands = [false, true].map(|r| ctx.avatar_hand(s, r));
            // Between the hands while they're close; towards the higher hand
            // as they part (a soft blend, never a snap).
            let p = match hands {
                [Some(l), Some(r)] => {
                    let mid = (l + r) * 0.5 + fwd * 0.1;
                    let high = if l.y > r.y { l } else { r } + fwd * 0.08;
                    let k = ((l.distance(r) - 0.45) / 0.2).clamp(0.0, 1.0);
                    mid.lerp(high, k)
                }
                [Some(h), None] | [None, Some(h)] => h + fwd * 0.08,
                _ => at + Vec3::Y * 1.1 + fwd * 0.25,
            };
            let seat = &mut self.seats[s];
            let held = match seat.hold_at {
                Some(q) if q.distance(p) < 0.6 => q.lerp(p, 1.0 - (-25.0 * dt).exp()),
                _ => p,
            };
            seat.hold_at = Some(held);
            self.balls[i].pos = held;
        }
        for s in 0..2 {
            if self.seats[s].ball.is_none() {
                self.seats[s].hold_at = None;
            }
        }
        // The aim, shown in the set: the start of the arc in their colour
        // towards where they're turned (follow the hoop when it moves).
        for s in 0..2 {
            let Some(i) = self.seats[s].ball else {
                continue;
            };
            let aiming = self.seats[s].shooter.form != Form::Hold && self.state == State::Play;
            let from = self.balls[i].pos;
            let to = rim() + Vec3::X * self.seats[s].aim;
            let (v, dur) = launch(from, to, RIM_H + 0.7);
            let glow = self.glows[s];
            let b = &mut self.balls[i];
            for (j, &d) in b.dots.iter().enumerate() {
                let on = aiming && j < 8;
                ctx.set_visible(d, on);
                if on {
                    ctx.set_mesh3d(d, None, Some(glow));
                    ctx.set_transform3d(
                        d,
                        Tf3::at_v(arc_at(from, v, dur * (j as f32 + 1.0) / 14.0)),
                    );
                }
            }
        }
        for b in &mut self.balls {
            let visible = b.flight != Flight::Gone && playing;
            ctx.set_visible(b.node, visible);
            ctx.set_visible(b.shadow, visible);
            if visible {
                let fade = if b.after > 2.6 {
                    ((3.2 - b.after) / 0.6).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                ctx.set_transform3d(
                    b.node,
                    Tf3 {
                        pos: b.pos,
                        rot: b.spin,
                        scale: Vec3::splat(fade.max(0.01)),
                    },
                );
                // The shadow fades out as the ball rises (only a ball near
                // the floor has one).
                let h = (b.pos.y - BALL_R).max(0.0);
                let r = (BALL_R * 1.1 + h * 0.05) * fade * (1.0 - h / 1.2).clamp(0.0, 1.0);
                ctx.set_transform3d(
                    b.shadow,
                    Tf3 {
                        pos: Vec3::new(b.pos.x, 0.005, b.pos.z),
                        rot: Quat::IDENTITY,
                        scale: Vec3::new(r, 1.0, r),
                    },
                );
            }
            // The dotted trail in the shooter's colour: the arc so far, then
            // a moment after.
            match b.flight {
                // (A hop off the rim or the board keeps the shot's trail.)
                Flight::Arc {
                    t, from, vel, dur, ..
                } if dur > 0.45 => {
                    for (j, &d) in b.dots.iter().enumerate() {
                        let tj = dur * (j as f32 + 0.5) / DOTS as f32;
                        let on = tj < t - 0.04;
                        ctx.set_visible(d, on);
                        if on {
                            ctx.set_transform3d(d, Tf3::at_v(arc_at(from, vel, tj)));
                        }
                    }
                }
                _ if b.dots_on && b.after > 0.5 => {
                    b.dots_on = false;
                    for &d in &b.dots {
                        ctx.set_visible(d, false);
                    }
                }
                _ => {}
            }
        }
        // The net kicks as a ball drops through.
        self.net_kick += dt;
        let kick = if self.net_kick < 0.45 {
            (self.net_kick / 0.45 * std::f32::consts::PI).sin()
        } else {
            0.0
        };
        let sway = 0.06 * kick * (self.net_kick * 30.0).sin();
        ctx.set_transform3d(
            self.net,
            Tf3 {
                pos: rim() + Vec3::Y * -0.015,
                rot: Quat::from_rotation_x(sway),
                scale: Vec3::new(1.0 - 0.12 * kick, 1.0 + 0.3 * kick, 1.0 - 0.12 * kick),
            },
        );
    }

    fn enter_results(&mut self, ctx: &mut Ctx) {
        ctx.avatar_fade(true);
        ctx.sound("core:fanfare", 0.5);
        ctx.sound("core:cheer", 0.45);
        for s in 0..2 {
            self.seats[s].cue.set(ctx, "");
            ctx.set_visible(self.seats[s].ring, false);
        }
        let here: Vec<usize> = (0..2).filter(|&s| ctx.player(s).is_some()).collect();
        if ctx.avatar_pose_available() {
            if let Some(pose) = dadtainment_sdk::poses::named("cheer") {
                for &s in &here {
                    ctx.avatar3d_pose(Some(s), Some(&pose));
                    self.cheering[s] = true;
                }
            }
        }
        let n = self.baskets;
        let title = match (n, here.len()) {
            (0, _) => "Great shooting!".to_string(),
            (1, _) => "1 basket!".to_string(),
            (n, 2) => format!("{n} baskets together!"),
            (n, _) => format!("{n} baskets!"),
        };
        let node = ctx.spawn_text(&title, 110.0, gold(), 9.0, None, Tf::at(0.0, 280.0, z::HUD));
        self.screen.push(node);
        self.bobs.push(Bob {
            node,
            base: Vec2::new(0.0, 280.0),
            z: z::HUD,
            phase: 0.0,
        });
        let names = match here.as_slice() {
            [a, b] => format!("{} and {}", player_name(*a), player_name(*b)),
            [a] => player_name(*a).to_string(),
            _ => String::new(),
        };
        let line = if names.is_empty() {
            String::new()
        } else if self.fired_once {
            format!("{names}, glowing bright!")
        } else {
            format!("Great shooting, {names}!")
        };
        if !line.is_empty() {
            let l = ctx.spawn_text(&line, 54.0, cream(), 5.0, None, Tf::at(0.0, 175.0, z::HUD));
            self.screen.push(l);
        }
        if self.best_streak >= 3 {
            let l = ctx.spawn_text(
                &format!("Best run: {} in a row!", self.best_streak),
                34.0,
                cream(),
                4.0,
                None,
                Tf::at(0.0, 115.0, z::HUD),
            );
            self.screen.push(l);
        }
        self.pops.spoke = None;
        self.pops.speak(
            ctx,
            "What a game! Great shooting!",
            dadtainment_sdk::Voice::Guide,
        );
        ctx.log(&format!(
            "hoops: results: {} baskets, best streak {}, glow net {}",
            self.baskets, self.best_streak, self.fired_once
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{Noise, TORSO, body, person};

    /// A shot's frames: a person at x 0 with their hands placed each frame
    /// (TL from the shoulders), read at 30 fps.
    fn run(frames: &[([f32; 2], [f32; 2])], noise: bool) -> Vec<Shot> {
        let mut r = Shooter::default();
        let mut n = Noise(7);
        let mut out = Vec::new();
        for &(l, rr) in frames {
            // Shoulders are one torso over the hips (screen y 0).
            let at = |p: [f32; 2]| Some(Vec2::new(p[0] * TORSO, TORSO + p[1] * TORSO));
            let j = person(
                0.0,
                0.0,
                [at(l), at(rr)],
                if noise { Some(&mut n) } else { None },
            );
            let a = arms::read(&body(j));
            if let Some(s) = r.update(a.as_ref(), 1.0 / 30.0, true) {
                out.push(s);
            }
        }
        out
    }

    /// Hold, set, then the push: `push` moves the shooting (right) hand
    /// from the set up over the head; `guide` is where the other hand is
    /// during the push.
    fn shot_frames(guide_during: [f32; 2], two: bool) -> Vec<([f32; 2], [f32; 2])> {
        let mut f = Vec::new();
        for _ in 0..15 {
            f.push(([-0.25, -0.6], [0.25, -0.6]));
        }
        for i in 0..10 {
            let k = i as f32 / 9.0;
            f.push((
                [-0.25 + 0.1 * k, -0.6 + 0.85 * k],
                [0.25 - 0.13 * k, -0.6 + 0.95 * k],
            ));
        }
        for _ in 0..8 {
            f.push(([-0.15, 0.25], [0.12, 0.35]));
        }
        for i in 0..8 {
            let k = (i + 1) as f32 / 8.0;
            let shoot = [0.12, 0.35 + 0.75 * k];
            let guide = if two {
                [-0.15, 0.25 + 0.7 * k]
            } else {
                [
                    -0.15 + (guide_during[0] + 0.15) * k,
                    0.25 + (guide_during[1] - 0.25) * k,
                ]
            };
            f.push((guide, shoot));
        }
        for _ in 0..10 {
            f.push(([-0.15, 0.25], [0.12, 0.4]));
        }
        f
    }

    #[test]
    fn a_push_with_the_guide_hand_up_is_a_shot() {
        for noise in [false, true] {
            let shots = run(&shot_frames([-0.15, 0.25], false), noise);
            assert_eq!(shots.len(), 1, "noise {noise}");
            assert_eq!(shots[0].hand, Some(1));
            assert!(shots[0].quality > 0.6, "{:?}", shots[0]);
        }
    }

    #[test]
    fn both_hands_pushing_together_is_a_shot() {
        let shots = run(&shot_frames([0.0, 0.0], true), false);
        assert_eq!(shots.len(), 1);
    }

    /// The guide hand dropped as the other arm goes up (the salute-like
    /// pose): no shot.
    #[test]
    fn a_push_with_the_guide_hand_dropped_is_not_a_shot() {
        let shots = run(&shot_frames([-0.3, -0.9], false), false);
        assert!(shots.is_empty(), "{shots:?}");
    }

    /// One arm raised alone, the other by the side: never a shot.
    #[test]
    fn one_arm_raised_alone_is_never_a_shot() {
        let mut f = Vec::new();
        for i in 0..40 {
            let k = (i as f32 / 20.0).min(1.0);
            f.push(([-0.25, -0.95], [0.15, -0.6 + 1.7 * k]));
        }
        assert!(run(&f, false).is_empty());
    }

    /// A small child's shot: both hands from the chest, pushed up together
    /// over the head.
    #[test]
    fn a_two_handed_push_from_the_chest_is_a_shot() {
        let mut f = Vec::new();
        for _ in 0..20 {
            f.push(([-0.12, -0.45], [0.12, -0.45]));
        }
        for i in 0..6 {
            let k = (i + 1) as f32 / 6.0;
            f.push(([-0.12, -0.45 + 1.3 * k], [0.12, -0.45 + 1.3 * k]));
        }
        for _ in 0..10 {
            f.push(([-0.12, 0.85], [0.12, 0.85]));
        }
        let shots = run(&f, false);
        assert_eq!(shots.len(), 1, "{shots:?}");
        assert_eq!(shots[0].hand, None);
    }

    /// The round builds: the middle, the wings (then the far wings), the
    /// moving hoop, the finale at the middle.
    #[test]
    fn the_round_moves_round_the_arc_then_the_hoop_moves() {
        assert_eq!(stretch_at(10.0, 120.0), (0, false));
        assert_eq!(stretch_at(40.0, 120.0), (1, false));
        assert_eq!(stretch_at(60.0, 120.0), (2, false));
        assert_eq!(stretch_at(80.0, 120.0), (0, true));
        assert_eq!(stretch_at(100.0, 120.0), (0, false));
        let spots: Vec<(usize, bool)> = (0..18)
            .map(|k| stretch_at(k as f32 * 10.0 + 5.0, 180.0))
            .collect();
        assert!(
            spots.contains(&(3, false))
                && spots.contains(&(4, false))
                && spots.contains(&(0, true)),
            "{spots:?}"
        );
    }

    #[test]
    fn the_launch_reaches_the_rim() {
        let from = gym(0.3, 1.9, 0.0);
        let (v, dur) = launch(from, rim(), RIM_H + 0.9);
        assert!(arc_at(from, v, dur).distance(rim()) < 1e-3);
        assert!(dur > 0.6 && dur < 2.0, "{dur}");
    }

    #[test]
    fn every_spot_is_the_same_distance() {
        for a in SPOT_ANGLE {
            let d = spot_point(a).distance(gym(0.0, 0.0, HOOP_Z));
            assert!((d - DIST).abs() < 1e-4);
        }
    }

    /// The camera sees the rim (upper part) and both players (lower part,
    /// each in their half).
    #[test]
    fn the_camera_frames_the_hoop_and_both_players() {
        let field = Vec2::new(1920.0, 1080.0);
        for a in SPOT_ANGLE {
            let c = camera(a);
            let r = c.project(rim(), field).unwrap();
            assert!(r.y > 100.0 && r.x.abs() < 400.0, "rim at {r}");
            for s in 0..2 {
                let p = c
                    .project(stand_point(a, s, true) + Vec3::Y * 1.0, field)
                    .unwrap();
                assert!(p.y < -100.0, "player {s} at {p}");
                assert!((p.x.abs() - 480.0).abs() < 220.0, "player {s} at {p}");
            }
        }
    }
}
