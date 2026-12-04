//! Mini Golf: the lounge's putting room, for one or two players on twin
//! fairways (each at their own pace; every ball in the cup is a shared
//! star). The look: the retro lounge by day, Glow Night on the lights
//! chip; twin fairways; the player must always see the cup they're putting
//! at.
//!
//! **The putt** (`Putter`): hands together, low in front, as if holding a
//! putter; a swing back and through (a face-on pendulum: the hands' middle
//! leaves its rest and comes back through it). Its length and speed are the
//! putt's power; the aim is the line to the cup (or off the rail where a
//! bumper is in the way), shown as dots in the player's colour. The power
//! is damped round what the hole needs, so a wild swing is still a
//! sensible putt. Four putts and the fifth "rolls home" with a cheer: no
//! strokes, no par, no scorecard.
//!
//! **What you see:** each player's avatar beside its ball, side-on like a
//! real putter (both on the outer side of their fairway: Red on the ball's
//! left, Blue mirrored on its right); the camera raised behind the ball,
//! on the ball-to-cup line, so the cup, its flag and a soft beacon of light
//! in the player's colour are in view at address and through the putt.
//! After the putt the view leans in after the ball (only a little near the
//! windmill), and comes back for the next. Two players: a split view, each
//! centred in their half; one player: one view, full screen.
//!
//! **The holes** (3: 1, 4, 6; 6: all): straight and gentle; a bank off the
//! rail round a bumper; over a hump; the windmill between the fairways,
//! its sails sweeping over them; through the jukebox arch; the
//! loop-the-loop into a funnel cup (the view swings round as the ball rides
//! the loop). Each hole is a room of its own along the putting room
//! (`HOLE_GAP` apart); the view cuts to the next.
//!
//! Fairway frame: `u` across (+ towards the room's middle: the inner side
//! for both fairways, Blue's mirrored), `d` along from the tee towards the
//! cup, `y` up.

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{Alpha, Camera3, MaterialId, Mesh3, Pbr, Quat, Tf3, Vec3};
use dadtainment_sdk::ui::{Bob, PLAYER_COLORS, cream, gold, player_light, player_name, z};
use dadtainment_sdk::{Color, Ctx, Node, Shape, Tf, Vec2, mix};

use crate::Pops;
use crate::arms::{self, Arms};
use crate::mesh::{self, block, slab, tint};
use crate::paint::rgba;
use crate::world::{Place, World};

/// The putting room's middle (far off to the side of the other rooms).
pub const GOLF_X: f32 = 120.0;
/// Each fairway's middle from the room's middle.
const LANE_X: f32 = 1.05;
/// The holes' rooms, one after another along -Z.
const HOLE_GAP: f32 = 14.0;
const ROOM_HALF: f32 = 3.2;
const CEILING: f32 = 3.8;
/// The ball (drawn and played a little big, so it reads on a TV).
const BALL_R: f32 = 0.055;
/// The cup (friendly: wider than a real one) and the loop's funnel cup.
const CUP_R: f32 = 0.08;
const FUNNEL_R: f32 = 0.15;
/// Rolling: the felt slows the ball this much (m/s²).
const FRICTION: f32 = 1.05;
/// A ball this slow over the cup drops (faster: it lips over); a dead
/// centre one a little faster.
const DROP_V: f32 = 1.7;
const RAIL_BOUNCE: f32 = 0.78;
/// The loop: its radius, how far it carries the ball across, the speed it
/// needs at the entry.
const LOOP_R: f32 = 0.42;
const LOOP_SHIFT: f32 = 0.2;
const LOOP_V: f32 = 2.2;
/// The fifth putt rolls home.
const HELP_AFTER: u32 = 4;
/// Between holes: both home, a moment to cheer (s).
const HOLE_CHEER: f32 = 2.6;
const DOTS: usize = 18;
const SPARKS: usize = 14;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Feature {
    Plain,
    Windmill,
    Tunnel,
    Loop,
}

/// A hole (in Red's fairway frame; Blue's is the mirror).
struct HoleDef {
    name: &'static str,
    len: f32,
    hw: f32,
    tee: Vec2,
    cup: Vec2,
    /// Bumpers: u from, u to, d from, d to.
    blocks: &'static [[f32; 4]],
    /// A hump: d from, d to, height.
    hump: Option<(f32, f32, f32)>,
    feature: Feature,
    /// Where the feature stands along the hole.
    at: f32,
}

const HOLES: [HoleDef; 6] = [
    HoleDef {
        name: "Straight and gentle",
        len: 5.4,
        hw: 0.5,
        tee: Vec2::new(0.0, 0.55),
        cup: Vec2::new(0.0, 4.7),
        blocks: &[],
        hump: None,
        feature: Feature::Plain,
        at: 0.0,
    },
    HoleDef {
        name: "Off the rail",
        len: 6.0,
        hw: 0.55,
        tee: Vec2::new(0.0, 0.55),
        cup: Vec2::new(0.0, 5.2),
        blocks: &[[-0.3, 0.3, 2.65, 2.95]],
        hump: None,
        feature: Feature::Plain,
        at: 0.0,
    },
    HoleDef {
        name: "Over the hump",
        len: 6.0,
        hw: 0.5,
        tee: Vec2::new(0.0, 0.55),
        cup: Vec2::new(0.1, 5.2),
        blocks: &[],
        hump: Some((2.2, 3.6, 0.18)),
        feature: Feature::Plain,
        at: 0.0,
    },
    // (Two gateposts in front of the windmill: putt through the gate.)
    HoleDef {
        name: "The windmill gate",
        len: 6.4,
        hw: 0.5,
        tee: Vec2::new(0.0, 0.55),
        cup: Vec2::new(0.0, 5.6),
        blocks: &[[-0.5, -0.17, 3.85, 4.1], [0.17, 0.5, 3.85, 4.1]],
        hump: None,
        feature: Feature::Windmill,
        at: 4.3,
    },
    HoleDef {
        name: "Between the jukeboxes",
        len: 6.0,
        hw: 0.5,
        tee: Vec2::new(0.0, 0.55),
        cup: Vec2::new(-0.1, 5.2),
        blocks: &[],
        hump: None,
        feature: Feature::Tunnel,
        at: 3.0,
    },
    HoleDef {
        name: "The big loop",
        len: 7.0,
        hw: 0.55,
        tee: Vec2::new(0.0, 0.55),
        cup: Vec2::new(0.1, 6.1),
        blocks: &[],
        hump: None,
        feature: Feature::Loop,
        at: 3.0,
    },
];

/// The holes a round plays: 3 (straight, windmill, loop) or all 6.
fn round(holes: usize) -> Vec<usize> {
    if holes >= 6 {
        (0..6).collect()
    } else {
        vec![0, 3, 5]
    }
}

impl HoleDef {
    fn cup_r(&self) -> f32 {
        if self.feature == Feature::Loop {
            FUNNEL_R
        } else {
            CUP_R
        }
    }

    /// The felt's height at `d` (the hump).
    fn height(&self, d: f32) -> f32 {
        match self.hump {
            Some((a, b, h)) if d > a && d < b => {
                h * 0.5 * (1.0 - ((d - a) / (b - a) * std::f32::consts::TAU).cos())
            }
            _ => 0.0,
        }
    }

    fn slope(&self, d: f32) -> f32 {
        match self.hump {
            Some((a, b, h)) if d > a && d < b => {
                h * 0.5 * std::f32::consts::TAU / (b - a)
                    * ((d - a) / (b - a) * std::f32::consts::TAU).sin()
            }
            _ => 0.0,
        }
    }

    /// The path from `p` to `q` keeps clear of the bumpers.
    fn clear(&self, p: Vec2, q: Vec2) -> bool {
        let n = (p.distance(q) / 0.04).ceil().max(1.0) as usize;
        (0..=n).all(|i| {
            let x = p.lerp(q, i as f32 / n as f32);
            self.blocks.iter().all(|b| {
                let c = Vec2::new(x.x.clamp(b[0], b[1]), x.y.clamp(b[2], b[3]));
                c.distance(x) > BALL_R + 0.02
            })
        })
    }

    /// The line to putt along from `ball`: straight at the cup, or off a
    /// rail when a bumper's in the way. Its points (ball, maybe the bank,
    /// the cup) and length.
    fn line(&self, ball: Vec2) -> (Vec<Vec2>, f32) {
        if self.clear(ball, self.cup) {
            return (vec![ball, self.cup], ball.distance(self.cup));
        }
        for rail in [self.hw - BALL_R, -(self.hw - BALL_R)] {
            let mirror = Vec2::new(2.0 * rail - self.cup.x, self.cup.y);
            let k = (rail - ball.x) / (mirror.x - ball.x);
            if !(0.0..=1.0).contains(&k) {
                continue;
            }
            let bank = ball.lerp(mirror, k);
            if self.clear(ball, bank) && self.clear(bank, self.cup) {
                return (
                    vec![ball, bank, self.cup],
                    ball.distance(bank) + bank.distance(self.cup),
                );
            }
        }
        (vec![ball, self.cup], ball.distance(self.cup))
    }

    /// The speed a putt along `line` needs to just reach the cup (with the
    /// loop's entry speed, if the loop is on the way).
    fn need(&self, ball: Vec2, len: f32) -> f32 {
        let mut v = (2.0 * FRICTION * len).sqrt() + 0.35;
        if self.feature == Feature::Loop && ball.y < self.at {
            let to_loop = self.at - ball.y;
            v = v.max((LOOP_V * LOOP_V * 1.15 + 2.0 * FRICTION * to_loop).sqrt());
        }
        if let Some((a, _, h)) = self.hump {
            if ball.y < a {
                v = v.max((2.0 * 9.8 * 5.0 / 7.0 * h + 2.0 * FRICTION * (a - ball.y) + 0.6).sqrt());
            }
        }
        v
    }
}

// ---- the putt -----------------------------------------------------------------

/// Hands this close together (TL) and this low (under the shoulders) are
/// holding the putter.
const TOGETHER: f32 = 0.75;
const LOW: f32 = -0.25;
/// A backswing: the hands' middle this far from its rest (TL); the stroke
/// back through the rest at least this fast (TL/s).
const BACK_MIN: f32 = 0.18;
/// The backswing is held this long before a stroke counts (s): a
/// re-grip isn't a putt.
const BACK_SECS: f32 = 0.15;
/// A putt's speed for its power (0..1), as a share of what the hole
/// needs: a small swing stops short, a big one runs on (the cup and the
/// back rail forgive it).
fn putt_speed(need: f32, power: f32) -> f32 {
    need * (0.6 + 0.8 * power)
}
/// The aim turns with the body this far each way (radians, at a full
/// turn), drawn back to the line when they face the TV.
const AIM_TURN: f32 = 0.21;
const THROUGH_V: f32 = 0.45;

/// One player's putt reader.
#[derive(Clone, Debug, Default)]
pub struct Putter {
    rest: Option<Vec2>,
    prev: Option<Vec2>,
    vel: Vec2,
    /// The backswing's furthest point from the rest (and its direction).
    back: Vec2,
    pub holding: bool,
    gone: f32,
    /// How long the backswing has been under way (s), and since its top.
    back_for: f32,
    from_top: f32,
    /// A backswing that ended without a stroke, and why (for the log).
    pub dropped: Option<&'static str>,
    /// How long the hands have been still at address (s).
    still: f32,
}

impl Putter {
    pub fn reset(&mut self) {
        *self = Putter::default();
    }

    /// How far back the swing is now (0..1): the power line.
    pub fn backswing(&self) -> f32 {
        (self.back.length() / 0.55).min(1.0)
    }

    /// One frame: Some(power 0..1) the moment the swing comes through.
    pub fn update(&mut self, arms: Option<&Arms>, dt: f32, ready: bool) -> Option<f32> {
        let hands = arms.and_then(|a| a.both());
        // (Mid-swing the hands may part a little more: a fast swing blurs
        // them on the camera.)
        let together = if self.back.length() >= BACK_MIN {
            TOGETHER * 1.4
        } else {
            TOGETHER
        };
        let Some(h) =
            hands.filter(|h| h[0].distance(h[1]) < together && (h[0].y + h[1].y) * 0.5 < LOW)
        else {
            self.gone += dt;
            if self.gone > 0.4 {
                if self.back.length() >= BACK_MIN {
                    self.dropped = Some("hands parted or out of view mid-swing");
                }
                self.holding = false;
                self.rest = None;
                self.prev = None;
                self.back = Vec2::ZERO;
                self.still = 0.0;
            }
            return None;
        };
        self.gone = 0.0;
        self.holding = true;
        let mid = (h[0] + h[1]) * 0.5;
        if let Some(p) = self.prev {
            let v = (mid - p) / dt.max(1e-3);
            self.vel += (v - self.vel) * (1.0 - (-dt / 0.05).exp());
        }
        self.prev = Some(mid);
        let Some(rest) = self.rest else {
            self.rest = Some(mid);
            return None;
        };
        let off = mid - rest;
        if self.back.length() < BACK_MIN {
            // At address: the rest follows a still hand (a sway doesn't
            // putt); a backswing starts once it moves off, sideways (the
            // pendulum's way: hands settling or sinking aren't a swing),
            // and only once the hands have been still at address a moment.
            if self.vel.length() < 0.3 {
                self.still += dt;
            }
            if off.length() >= BACK_MIN && off.x.abs() > off.y.abs() && self.still >= 0.3 && ready {
                self.back = off;
                self.back_for = 0.0;
                self.from_top = 0.0;
            } else if self.vel.length() < 0.2 || off.y.abs() > off.x.abs() {
                self.rest = Some(rest.lerp(mid, 1.0 - (-dt * 4.0).exp()));
            }
            return None;
        }
        // In the backswing: further back, or coming through.
        self.back_for += dt;
        // Held at the top a long while (no stroke): start again.
        if self.from_top == 0.0 && self.back_for > 2.5 {
            self.dropped = Some("held at the top");
            self.back = Vec2::ZERO;
            self.rest = Some(mid);
            self.still = 0.0;
            return None;
        }
        let dir = self.back.normalize_or_zero();
        let along = off.dot(dir);
        if along > self.back.length() {
            self.back = dir * along;
            self.from_top = 0.0;
        } else if along > 0.85 * self.back.length() {
            // Still at the top (a pause there is fine).
            self.from_top = 0.0;
        } else {
            self.from_top += dt;
        }
        // Coming through: most of the way back to the rest, moving well
        // (a child's swing needn't pass the rest cleanly to count). Read
        // both ways: the hands' speed now, or how fast they've come back
        // from the top of the swing (steady under a smoothed, lagging
        // camera).
        let through = -self.vel.dot(dir);
        let back = self.back.length();
        let average = (back - along) / self.from_top.max(1e-3);
        let came_back = along < 0.55 * back && self.from_top < 1.0;
        if came_back
            && (through > THROUGH_V || average > THROUGH_V * 0.8)
            && self.back_for >= BACK_SECS
        {
            let speed = through.max(average);
            let power = (0.55 * self.backswing() + 0.45 * (speed / 2.6).min(1.0)).clamp(0.05, 1.0);
            self.back = Vec2::ZERO;
            self.rest = Some(mid);
            self.still = 0.0;
            return ready.then_some(power);
        }
        // Brought back to rest slowly (no stroke): start again.
        if along < 0.55 * back && self.from_top >= 1.0 {
            self.dropped = Some("brought back slowly");
            self.back = Vec2::ZERO;
            self.rest = Some(mid);
            self.still = 0.0;
        }
        None
    }
}

// ---- the ball ---------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
enum Roll {
    /// At rest, waiting for a putt.
    Address,
    Rolling,
    /// Round the loop: how far (0..1) and its speed in; or partway up and
    /// back (`up`: how high it gets, 0..1 of the way round).
    Ride {
        s: f32,
        v: f32,
        entry: f32,
    },
    Back {
        s: f32,
        up: f32,
        v: f32,
        entry: f32,
    },
    /// Dropping into the cup (s).
    Drop(f32),
    Home,
}

#[derive(Default)]
struct StepEvents {
    rail: bool,
    cup: bool,
    stopped: bool,
    loop_in: Option<f32>,
}

/// One step of a rolling ball on `hole` (fairway frame). `home`: the
/// helping roll (the cup takes it whatever its speed).
fn roll_step(hole: &HoleDef, pos: &mut Vec2, vel: &mut Vec2, dt: f32, home: bool) -> StepEvents {
    let mut ev = StepEvents::default();
    let speed = vel.length();
    // The felt, the hump.
    let slow = FRICTION * dt;
    if speed <= slow {
        *vel = Vec2::ZERO;
    } else {
        *vel -= *vel / speed * slow;
    }
    vel.y -= 9.8 * 5.0 / 7.0 * hole.slope(pos.y) * dt;
    // The cup draws a slow ball in (the friendly funnel).
    let to_cup = hole.cup - *pos;
    let near = to_cup.length();
    let pull = if home { 0.6 } else { 0.3 };
    if near < pull && near > 1e-3 && (home || vel.length() < 1.3) {
        *vel += to_cup / near * (if home { 2.5 } else { 1.0 }) * dt;
    }
    let before = *pos;
    *pos += *vel * dt;
    // The loop.
    if hole.feature == Feature::Loop && before.y < hole.at && pos.y >= hole.at && vel.y > 0.0 {
        ev.loop_in = Some(vel.length());
        pos.y = hole.at;
        return ev;
    }
    // Rails.
    let lim = hole.hw - BALL_R;
    if pos.x > lim && vel.x > 0.0 || pos.x < -lim && vel.x < 0.0 {
        pos.x = pos.x.clamp(-lim, lim);
        vel.x = -vel.x * RAIL_BOUNCE;
        ev.rail = vel.length() > 0.3;
    }
    if pos.y > hole.len - BALL_R && vel.y > 0.0 || pos.y < BALL_R && vel.y < 0.0 {
        pos.y = pos.y.clamp(BALL_R, hole.len - BALL_R);
        vel.y = -vel.y * RAIL_BOUNCE;
        ev.rail = vel.length() > 0.3;
    }
    for b in hole.blocks {
        let c = Vec2::new(pos.x.clamp(b[0], b[1]), pos.y.clamp(b[2], b[3]));
        let d = *pos - c;
        let dist = d.length();
        if dist < BALL_R {
            let n = if dist > 1e-4 {
                d / dist
            } else if vel.y > 0.0 {
                -Vec2::Y
            } else {
                Vec2::Y
            };
            *pos = c + n * BALL_R;
            let vn = vel.dot(n);
            if vn < 0.0 {
                *vel -= n * vn * (1.0 + RAIL_BOUNCE);
                ev.rail = true;
            }
        }
    }
    // The cup.
    let r = hole.cup_r();
    let d = pos.distance(hole.cup);
    let v = vel.length();
    if (home && d < r + 0.05) || (d < r * 0.95 && v < DROP_V) || (d < r * 0.5 && v < DROP_V * 1.5) {
        ev.cup = true;
        return ev;
    }
    if vel.length() < 0.04 && hole.slope(pos.y).abs() < 0.02 {
        *vel = Vec2::ZERO;
        ev.stopped = true;
    }
    ev
}

/// A point on the loop (fairway frame and height), `s` of the way round.
fn loop_at(hole: &HoleDef, entry: f32, s: f32) -> (Vec2, f32) {
    let th = s * std::f32::consts::TAU;
    let u = entry + LOOP_SHIFT * s;
    (
        Vec2::new(u, hole.at + LOOP_R * th.sin()),
        LOOP_R * (1.0 - th.cos()),
    )
}

// ---- the room -----------------------------------------------------------------------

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

fn hole_z(k: usize) -> f32 {
    -(k as f32) * HOLE_GAP
}

/// A point on `side`'s fairway of hole `k` (u across, inner +; d along).
fn at(side: usize, k: usize, u: f32, d: f32, y: f32) -> Vec3 {
    let (cx, m) = if side == 0 {
        (-LANE_X, 1.0)
    } else {
        (LANE_X, -1.0)
    };
    Vec3::new(GOLF_X + cx + m * u, y, hole_z(k) - d)
}

/// A direction in `side`'s fairway frame, in the world.
fn dir_w(side: usize, v: Vec2) -> Vec3 {
    let m = if side == 0 { 1.0 } else { -1.0 };
    Vec3::new(m * v.x, 0.0, -v.y)
}

/// In the room of hole `k` (x from its middle, z from its tee line).
fn room(k: usize, x: f32, y: f32, zz: f32) -> Vec3 {
    Vec3::new(GOLF_X + x, y, hole_z(k) + zz)
}

/// `aim` (fairway frame) turned by `a` radians towards +u.
fn turned(aim: Vec2, a: f32) -> Vec2 {
    let (s, c) = a.sin_cos();
    Vec2::new(aim.x * c + aim.y * s, aim.y * c - aim.x * s)
}

/// The view at address: how high over the ball and how far behind it (m),
/// for a half or the full screen.
fn cam_offsets(split: bool) -> (f32, f32) {
    if split { (1.9, 2.5) } else { (1.8, 2.7) }
}

/// A thin rod from `a` to `b`.
fn rod(a: Vec3, b: Vec3, r: f32, c: Color) -> Mesh3 {
    let d = b - a;
    let len = d.length().max(1e-4);
    let mut m = Mesh3::new();
    m.extend(
        &tint(Mesh3::cylinder(r, len, 6), c),
        &Tf3 {
            pos: a,
            rot: Quat::from_rotation_arc(Vec3::Y, d / len),
            scale: Vec3::ONE,
        },
    );
    m
}

/// A flat torus (a cup's brass lip).
fn lip(big: f32, r: f32, c: Color) -> Mesh3 {
    let mut m = Mesh3::new();
    let (seg, side) = (28u32, 5u32);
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

/// The loop's ribbon (fairway frame of hole `k`, `side`): the track the
/// ball rides, `w` wide, and its two edges (brass).
fn loop_ribbon(hole: &HoleDef, side: usize, k: usize) -> (Mesh3, Mesh3) {
    let mut track = Mesh3::new();
    let mut edges = Mesh3::new();
    let n = 48;
    let w = 0.2;
    let c = Color::WHITE;
    for i in 0..=n {
        let s = i as f32 / n as f32;
        let (p, h) = loop_at(hole, -LOOP_SHIFT * 0.5, s);
        let th = s * std::f32::consts::TAU;
        // The track's inward normal (towards the loop's middle).
        let inward = Vec3::new(0.0, th.cos(), 0.0) + dir_w(side, Vec2::new(0.0, -th.sin()));
        for e in [-0.5f32, 0.5] {
            let q = at(side, k, p.x + e * w, p.y, h - 0.0);
            track.vertex(
                q,
                inward.normalize_or(Vec3::Y),
                Some(Vec2::new(e + 0.5, s)),
                Some(c),
            );
        }
    }
    for i in 0..n {
        let a = (i * 2) as u32;
        track.idx.extend([a, a + 2, a + 1, a + 1, a + 2, a + 3]);
        track.idx.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
    }
    for e in [-0.5f32, 0.5] {
        for i in 0..n {
            let (p0, h0) = loop_at(hole, -LOOP_SHIFT * 0.5, i as f32 / n as f32);
            let (p1, h1) = loop_at(hole, -LOOP_SHIFT * 0.5, (i + 1) as f32 / n as f32);
            edges.extend(
                &rod(
                    at(side, k, p0.x + e * w, p0.y, h0),
                    at(side, k, p1.x + e * w, p1.y, h1),
                    0.016,
                    c,
                ),
                &Tf3::IDENTITY,
            );
        }
    }
    // Its two supports and their feet.
    for e in [-1.0f32, 1.0] {
        let top = at(side, k, 0.0, hole.at, LOOP_R);
        edges.extend(
            &rod(at(side, k, e * 0.42, hole.at, 0.0), top, 0.014, c),
            &Tf3::IDENTITY,
        );
    }
    (track, edges)
}

/// The windmill: a brick base with its tunnel arch, an octagonal planked
/// tower, a railed gallery, a lit window and a domed cap; its sails are
/// their own node (they turn). Built at the origin, facing +Z.
struct WindmillMeshes {
    brick: Mesh3,
    tower: Mesh3,
    trim: Mesh3,
    cap: Mesh3,
    window: Mesh3,
    dark: Mesh3,
    sails: Mesh3,
}

fn windmill() -> WindmillMeshes {
    let w = Color::WHITE;
    let mut brick = Mesh3::new();
    brick.extend(
        &block(Vec3::new(0.9, 0.5, 0.9), Vec2::new(4.0, 4.0), w),
        &Tf3::IDENTITY,
    );
    let mut dark = Mesh3::new();
    dark.extend(
        &slab(Vec3::new(0.34, 0.32, 0.02), Vec2::ONE, w),
        &Tf3::at(0.0, 0.16, 0.452),
    );
    dark.extend(
        &slab(Vec3::new(0.34, 0.32, 0.02), Vec2::ONE, w),
        &Tf3::at(0.0, 0.16, -0.452),
    );
    let tower = mesh::lathe(
        &[
            (0.42, 0.5),
            (0.4, 0.8),
            (0.36, 1.3),
            (0.32, 1.75),
            (0.3, 1.85),
        ],
        8,
        |_| w,
    );
    let mut trim = Mesh3::new();
    trim.extend(&lip(0.46, 0.025, w), &Tf3::at(0.0, 1.35, 0.0));
    for i in 0..12 {
        let a = i as f32 / 12.0 * std::f32::consts::TAU;
        trim.extend(
            &rod(
                Vec3::new(a.cos() * 0.46, 1.2, a.sin() * 0.46),
                Vec3::new(a.cos() * 0.46, 1.35, a.sin() * 0.46),
                0.012,
                w,
            ),
            &Tf3::IDENTITY,
        );
    }
    trim.extend(
        &tint(Mesh3::cylinder(0.47, 0.04, 16), w),
        &Tf3::at(0.0, 1.17, 0.0),
    );
    let cap = mesh::lathe(
        &[
            (0.36, 1.85),
            (0.35, 1.95),
            (0.28, 2.1),
            (0.16, 2.22),
            (0.04, 2.28),
            (0.0, 2.3),
        ],
        16,
        |_| w,
    );
    let mut window = Mesh3::new();
    window.extend(
        &slab(Vec3::new(0.14, 0.2, 0.02), Vec2::ONE, w),
        &Tf3::at(0.0, 1.0, 0.39),
    );
    // Four latticed sails round the hub (the hub at the origin, in the
    // XY plane).
    let mut sails = Mesh3::new();
    sails.extend(
        &tint(Mesh3::cylinder(0.07, 0.1, 12), w),
        &Tf3::at(0.0, 0.0, -0.05).rotated(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
    );
    for k in 0..4 {
        let rot = Quat::from_rotation_z(k as f32 * std::f32::consts::FRAC_PI_2);
        let mut s = Mesh3::new();
        s.extend(
            &slab(Vec3::new(0.05, 1.3, 0.03), Vec2::ONE, w),
            &Tf3::at(0.0, 0.7, 0.0),
        );
        for e in [0.08f32, 0.3] {
            s.extend(
                &slab(Vec3::new(0.02, 1.0, 0.02), Vec2::ONE, w),
                &Tf3::at(e, 0.85, 0.0),
            );
        }
        for i in 0..7 {
            s.extend(
                &slab(Vec3::new(0.3, 0.025, 0.02), Vec2::ONE, w),
                &Tf3::at(0.17, 0.38 + i as f32 * 0.16, 0.0),
            );
        }
        sails.extend(
            &s,
            &Tf3 {
                pos: Vec3::ZERO,
                rot,
                scale: Vec3::ONE,
            },
        );
    }
    WindmillMeshes {
        brick,
        tower,
        trim,
        cap,
        window,
        dark,
        sails,
    }
}

// ---- the game --------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    Parked,
    Play,
    /// Everyone's ball home: a moment, then the next hole.
    HoleDone,
    Results,
}

struct Label(Node, String);

impl Label {
    fn set(&mut self, ctx: &mut Ctx, s: &str) {
        if self.1 != s {
            ctx.set_text(self.0, s);
            self.1 = s.to_string();
        }
    }
}

/// One golfer and their ball.
struct Golfer {
    on: bool,
    putter: Putter,
    /// Their body's turn (the aim turns with it), and this putt's events
    /// (off a rail, round the loop) for the cheer.
    turning: dadtainment_sdk::Turning,
    aim_turn: f32,
    railed: bool,
    looped: bool,
    pos: Vec2,
    vel: Vec2,
    y: f32,
    roll: Roll,
    putts: u32,
    home: bool,
    /// A moment after the ball stops before the next putt (s).
    settle: f32,
    /// The line being shown (and the camera's line: ball to cup).
    line: Vec<Vec2>,
    /// The camera (smoothed), the stance (gliding), the last placement.
    cam_pos: Vec3,
    cam_look: Vec3,
    cam_set: bool,
    /// The view as the putt was struck (it leans in from there).
    from_cam: Vec3,
    from_look: Vec3,
    stand: Vec3,
    placed: Option<(Vec3, Quat)>,
    // Nodes.
    ball: Node,
    shadow: Node,
    dots: [Node; DOTS],
    power: Node,
    beacon: Node,
    beacon_k: f32,
    shaft: Node,
    head: Node,
    cue: Label,
    bot_t: f32,
    bot_wait: f32,
    bot_hands: [Node; 2],
    idle: f32,
    spin: Quat,
}

pub struct Golf {
    state: State,
    clock: f32,
    holes: Vec<usize>,
    /// Which of the round's holes (an index into `holes`).
    k: usize,
    stars: u32,
    golfers: [Golfer; 2],
    sails: Node,
    sparks: Vec<(Node, Vec3, Vec3, f32)>,
    // ---- on screen
    on: bool,
    pill: Node,
    count: Node,
    hole_label: Node,
    divider: Node,
    chips: [Node; 2],
    screen: Vec<Node>,
    bobs: Vec<Bob>,
    pops: Pops,
    cheering: [bool; 2],
    seed: u32,
    split: bool,
    said_cup: bool,
    flags: [Node; 2],
}

impl Golf {
    pub fn new(ctx: &mut Ctx, world: &mut World) -> Golf {
        let kit = world.kit;
        let w = Color::WHITE;
        let cyan = hexc(0x22e6ff);
        let pink = hexc(0xff2fd0);
        let brass = world.themed(
            ctx,
            Pbr {
                base: hexc(0xd9a441),
                roughness: 0.25,
                metallic: 0.9,
                ..Pbr::default()
            },
            Pbr {
                base: hexc(0xffd34a),
                emissive: lin(hexc(0xffc030), 3.0),
                unlit: true,
                ..Pbr::default()
            },
        );
        let rails = world.themed(
            ctx,
            Pbr {
                base: hexc(0x7a4424),
                roughness: 0.35,
                reflectance: 0.6,
                ..Pbr::default()
            },
            Pbr {
                base: hexc(0x0c0820),
                emissive: lin(cyan, 2.2),
                ..Pbr::default()
            },
        );
        let tee_mat = world.themed(
            ctx,
            Pbr {
                base: hexc(0x1d5a36),
                roughness: 0.9,
                ..Pbr::default()
            },
            Pbr {
                base: hexc(0x10082a),
                emissive: lin(pink, 0.6),
                ..Pbr::default()
            },
        );
        let hole_mat = ctx.material3d(&Pbr {
            base: hexc(0x050403),
            roughness: 1.0,
            unlit: true,
            ..Pbr::default()
        });
        let brick = world.themed(
            ctx,
            Pbr {
                base: hexc(0x9a4a32),
                roughness: 0.8,
                ..Pbr::default()
            },
            Pbr {
                base: hexc(0x1a0c30),
                emissive: lin(hexc(0x7a3dff), 0.5),
                ..Pbr::default()
            },
        );
        let tower = world.themed(
            ctx,
            Pbr {
                base: hexc(0x1f8a86),
                roughness: 0.5,
                ..Pbr::default()
            },
            Pbr {
                base: hexc(0x0a1430),
                emissive: lin(cyan, 0.9),
                ..Pbr::default()
            },
        );
        let cap_mat = world.themed(
            ctx,
            Pbr {
                base: hexc(0xd8682a),
                roughness: 0.4,
                metallic: 0.2,
                ..Pbr::default()
            },
            Pbr {
                base: hexc(0x2a0a30),
                emissive: lin(pink, 1.6),
                ..Pbr::default()
            },
        );
        let sail_mat = world.themed(
            ctx,
            Pbr {
                base: hexc(0xe8d4a8),
                roughness: 0.7,
                ..Pbr::default()
            },
            Pbr {
                base: hexc(0xf0e8ff),
                emissive: lin(hexc(0xe0d0ff), 1.4),
                ..Pbr::default()
            },
        );
        let window_mat = world.themed(
            ctx,
            Pbr::glow(hexc(0xffc870), 3.0),
            Pbr::glow(hexc(0xffd34a), 5.0),
        );
        let track_mat = world.themed(
            ctx,
            Pbr {
                base: hexc(0x2a8a5a),
                roughness: 0.5,
                double_sided: true,
                ..Pbr::default()
            },
            Pbr {
                base: pink.with_alpha(0.7),
                emissive: lin(pink, 1.8),
                alpha: Alpha::Blend,
                double_sided: true,
                ..Pbr::default()
            },
        );
        let juke = world.themed(
            ctx,
            Pbr {
                base: hexc(0xb02a2a),
                roughness: 0.3,
                metallic: 0.3,
                ..Pbr::default()
            },
            Pbr {
                base: hexc(0x2a0a30),
                emissive: lin(pink, 1.4),
                ..Pbr::default()
            },
        );
        let juke_glow = world.themed(ctx, Pbr::glow(hexc(0xffb347), 2.5), Pbr::glow(cyan, 4.0));
        let ball_mat = world.themed(
            ctx,
            Pbr {
                base: hexc(0xfbf8f0),
                emissive: Vec3::splat(0.12),
                roughness: 0.3,
                reflectance: 0.6,
                ..Pbr::default()
            },
            Pbr {
                base: Color::WHITE,
                emissive: Vec3::splat(2.0),
                roughness: 0.3,
                ..Pbr::default()
            },
        );
        let mats = world.mats;

        // ---- every hole's room, merged by material
        let mut felt = Mesh3::new();
        let mut tees = Mesh3::new();
        let mut rail_m = Mesh3::new();
        let mut brass_m = Mesh3::new();
        let mut holes_m = Mesh3::new();
        let mut floor = Mesh3::new();
        let mut walls = Mesh3::new();
        let mut ceil = Mesh3::new();
        let mut band = Mesh3::new();
        let mut stars = Mesh3::new();
        let mut shades = Mesh3::new();
        let mut bulbs = Mesh3::new();
        let mut chrome = Mesh3::new();
        let mut flags = [Mesh3::new(), Mesh3::new()];
        let mut bricks = Mesh3::new();
        let mut towers = Mesh3::new();
        let mut caps = Mesh3::new();
        let mut windows = Mesh3::new();
        let mut darks = Mesh3::new();
        let mut tracks = Mesh3::new();
        let mut jukes = Mesh3::new();
        let mut juke_glows = Mesh3::new();
        let mut sails_at = Vec3::ZERO;
        let bulb = tint(Mesh3::sphere(0.1, 12, 8), w);
        for (k, h) in HOLES.iter().enumerate() {
            let front = 4.0;
            let back = -(h.len + 1.4);
            let depth = front - back;
            let mid = (front + back) * 0.5;
            floor.extend(
                &slab(Vec3::new(ROOM_HALF * 2.0, 0.02, depth), Vec2::splat(0.7), w),
                &Tf3::at_v(room(k, 0.0, -0.01, mid)),
            );
            for s in [-1.0f32, 1.0] {
                walls.extend(
                    &slab(Vec3::new(0.2, CEILING, depth), Vec2::splat(0.5), w),
                    &Tf3::at_v(room(k, s * ROOM_HALF, CEILING * 0.5, mid)),
                );
            }
            walls.extend(
                &slab(
                    Vec3::new(ROOM_HALF * 2.0, CEILING, 0.2),
                    Vec2::splat(0.5),
                    w,
                ),
                &Tf3::at_v(room(k, 0.0, CEILING * 0.5, back)),
            );
            walls.extend(
                &slab(
                    Vec3::new(ROOM_HALF * 2.0, CEILING, 0.2),
                    Vec2::splat(0.5),
                    w,
                ),
                &Tf3::at_v(room(k, 0.0, CEILING * 0.5, front)),
            );
            ceil.extend(
                &slab(Vec3::new(ROOM_HALF * 2.0, 0.2, depth), Vec2::ONE, w),
                &Tf3::at_v(room(k, 0.0, CEILING, mid)),
            );
            band.extend(
                &slab(
                    Vec3::new(ROOM_HALF * 2.0, 0.6, 0.04),
                    Vec2::new(0.25, 0.66),
                    w,
                ),
                &Tf3::at_v(room(k, 0.0, 2.95, back + 0.13)),
            );
            for i in 0..6 {
                stars.extend(
                    &mesh::starburst(0.2, 8, w),
                    &Tf3::at_v(room(k, (i as f32 - 2.5) * 1.05, 2.95, back + 0.16)),
                );
            }
            for zz in [-1.6f32, -(h.len * 0.8)] {
                for x in [-LANE_X, LANE_X] {
                    let y = 3.0;
                    shades.extend(
                        &mesh::lamp_shade(0.28, 0.26, CEILING - y - 0.26),
                        &Tf3::at_v(room(k, x, y, zz)),
                    );
                    bulbs.extend(&bulb, &Tf3::at_v(room(k, x, y + 0.02, zz)));
                }
            }
            for side in 0..2 {
                // The felt and its tee mat; the hump.
                felt.extend(
                    &slab(Vec3::new(h.hw * 2.0, 0.04, h.len), Vec2::ONE, w),
                    &Tf3::at_v(at(side, k, 0.0, h.len * 0.5, -0.02)),
                );
                tees.extend(
                    &slab(Vec3::new(0.5, 0.006, 0.42), Vec2::ONE, w),
                    &Tf3::at_v(at(side, k, h.tee.x, h.tee.y, 0.003)),
                );
                if let Some((a, b, _)) = h.hump {
                    let n = 16;
                    for i in 0..n {
                        let (d0, d1) = (
                            a + (b - a) * i as f32 / n as f32,
                            a + (b - a) * (i + 1) as f32 / n as f32,
                        );
                        let (y0, y1) = (h.height(d0), h.height(d1));
                        let mid = (d0 + d1) * 0.5;
                        let rot = Quat::from_rotation_x(((y1 - y0) / (d1 - d0)).atan());
                        let mut piece = Mesh3::new();
                        piece.extend(
                            &slab(Vec3::new(h.hw * 2.0, 0.02, d1 - d0 + 0.01), Vec2::ONE, w),
                            &Tf3::IDENTITY,
                        );
                        let p = at(side, k, 0.0, mid, (y0 + y1) * 0.5 - 0.01);
                        felt.extend(
                            &piece,
                            &Tf3 {
                                pos: p,
                                rot,
                                scale: Vec3::ONE,
                            },
                        );
                    }
                }
                // The rails, with brass caps at the corners.
                let r_h = 0.09;
                for e in [-1.0f32, 1.0] {
                    rail_m.extend(
                        &block(Vec3::new(0.07, r_h, h.len + 0.14), Vec2::ONE, w),
                        &Tf3::at_v(at(side, k, e * (h.hw + 0.035), h.len * 0.5, 0.0)),
                    );
                }
                for d in [-0.035, h.len + 0.035] {
                    rail_m.extend(
                        &block(Vec3::new(h.hw * 2.0 + 0.14, r_h, 0.07), Vec2::ONE, w),
                        &Tf3::at_v(at(side, k, 0.0, d, 0.0)),
                    );
                }
                for (u, d) in [(-1.0f32, 0.0f32), (1.0, 0.0), (-1.0, 1.0), (1.0, 1.0)] {
                    brass_m.extend(
                        &tint(Mesh3::cylinder(0.05, r_h + 0.015, 12), w),
                        &Tf3::at_v(at(side, k, u * (h.hw + 0.035), d * h.len, 0.0)),
                    );
                }
                for b in h.blocks {
                    rail_m.extend(
                        &block(Vec3::new(b[1] - b[0], 0.1, b[3] - b[2]), Vec2::ONE, w),
                        &Tf3::at_v(at(side, k, (b[0] + b[1]) * 0.5, (b[2] + b[3]) * 0.5, 0.0)),
                    );
                    for u in [b[0], b[1]] {
                        brass_m.extend(
                            &tint(Mesh3::cylinder(0.04, 0.115, 10), w),
                            &Tf3::at_v(at(side, k, u, (b[2] + b[3]) * 0.5, 0.0)),
                        );
                    }
                }
                // The cup (a funnel on the loop hole), its lip and its flag.
                let cr = h.cup_r();
                holes_m.extend(
                    &mesh::disc(cr, 24, w, w),
                    &Tf3::at_v(at(side, k, h.cup.x, h.cup.y, 0.004)),
                );
                brass_m.extend(
                    &lip(cr + 0.008, 0.01, w),
                    &Tf3::at_v(at(side, k, h.cup.x, h.cup.y, 0.006)),
                );
                if h.feature == Feature::Loop {
                    let funnel = mesh::lathe(
                        &[(cr + 0.01, 0.0), (cr + 0.2, 0.05), (cr + 0.24, 0.06)],
                        24,
                        |_| w,
                    );
                    brass_m.extend(&funnel, &Tf3::at_v(at(side, k, h.cup.x, h.cup.y, 0.0)));
                }
                let pole = at(side, k, h.cup.x, h.cup.y + cr + 0.03, 0.0);
                chrome.extend(&tint(Mesh3::cylinder(0.01, 0.8, 6), w), &Tf3::at_v(pole));
                let mut flag = Mesh3::new();
                let fx = if side == 0 { 1.0 } else { -1.0 };
                let a = flag.vertex(
                    pole + Vec3::new(0.0, 0.8, 0.0),
                    Vec3::Z,
                    Some(Vec2::ZERO),
                    Some(w),
                );
                let b = flag.vertex(
                    pole + Vec3::new(0.0, 0.62, 0.0),
                    Vec3::Z,
                    Some(Vec2::ZERO),
                    Some(w),
                );
                let c = flag.vertex(
                    pole + Vec3::new(fx * 0.26, 0.71, 0.0),
                    Vec3::Z,
                    Some(Vec2::ZERO),
                    Some(w),
                );
                flag.tri(a, b, c);
                flag.tri(a, c, b);
                flags[side].extend(&flag, &Tf3::IDENTITY);
                if h.feature == Feature::Loop {
                    let (t, e) = loop_ribbon(h, side, k);
                    tracks.extend(&t, &Tf3::IDENTITY);
                    brass_m.extend(&e, &Tf3::IDENTITY);
                }
                if h.feature == Feature::Tunnel {
                    // Two jukeboxes either side of the fairway (the ball
                    // putts between them): tall cabinets with round glowing
                    // tops, bubble tubes up their faces and a chrome grille;
                    // a string of lights high between them (well above the
                    // line to the cup: it never hides it).
                    for e in [-1.0f32, 1.0] {
                        let cx = e * (h.hw + 0.22);
                        jukes.extend(
                            &block(Vec3::new(0.34, 0.85, 0.36), Vec2::ONE, w),
                            &Tf3::at_v(at(side, k, cx, h.at, 0.0)),
                        );
                        let n = 10;
                        for i in 0..n {
                            let a0 = std::f32::consts::PI * i as f32 / n as f32;
                            let a1 = std::f32::consts::PI * (i + 1) as f32 / n as f32;
                            let (p0, p1) = (
                                at(
                                    side,
                                    k,
                                    cx + a0.cos() * 0.17,
                                    h.at - 0.19,
                                    0.85 + a0.sin() * 0.17,
                                ),
                                at(
                                    side,
                                    k,
                                    cx + a1.cos() * 0.17,
                                    h.at - 0.19,
                                    0.85 + a1.sin() * 0.17,
                                ),
                            );
                            juke_glows.extend(&rod(p0, p1, 0.03, w), &Tf3::IDENTITY);
                        }
                        jukes.extend(
                            &tint(Mesh3::cylinder(0.17, 0.36, 16), w),
                            &Tf3::at_v(at(side, k, cx, h.at + 0.18, 0.85))
                                .rotated(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
                        );
                        for u in [-0.11f32, 0.11] {
                            juke_glows.extend(
                                &rod(
                                    at(side, k, cx + u, h.at - 0.19, 0.08),
                                    at(side, k, cx + u, h.at - 0.19, 0.8),
                                    0.022,
                                    w,
                                ),
                                &Tf3::IDENTITY,
                            );
                        }
                        chrome.extend(
                            &slab(Vec3::new(0.14, 0.22, 0.02), Vec2::ONE, w),
                            &Tf3::at_v(at(side, k, cx, h.at - 0.185, 0.3)),
                        );
                    }
                    let n = 12;
                    for i in 0..n {
                        let (u0, u1) = (
                            -(h.hw + 0.22) + (h.hw + 0.22) * 2.0 * i as f32 / n as f32,
                            -(h.hw + 0.22) + (h.hw + 0.22) * 2.0 * (i + 1) as f32 / n as f32,
                        );
                        let sag = |u: f32| 1.45 - 0.12 * (1.0 - (u / (h.hw + 0.22)).powi(2));
                        juke_glows.extend(
                            &rod(
                                at(side, k, u0, h.at, sag(u0)),
                                at(side, k, u1, h.at, sag(u1)),
                                0.012,
                                w,
                            ),
                            &Tf3::IDENTITY,
                        );
                    }
                    for e in [-1.0f32, 1.0] {
                        chrome.extend(
                            &rod(
                                at(side, k, e * (h.hw + 0.22), h.at, 1.02),
                                at(side, k, e * (h.hw + 0.22), h.at, 1.45),
                                0.012,
                                w,
                            ),
                            &Tf3::IDENTITY,
                        );
                    }
                }
            }
            if h.feature == Feature::Windmill {
                let wm = windmill();
                let base = room(k, 0.0, 0.0, -h.at);
                let tf = Tf3::at_v(base);
                bricks.extend(&wm.brick, &tf);
                towers.extend(&wm.tower, &tf);
                brass_m.extend(&wm.trim, &tf);
                caps.extend(&wm.cap, &tf);
                windows.extend(&wm.window, &tf);
                darks.extend(&wm.dark, &tf);
                sails_at = base + Vec3::new(0.0, 1.6, 0.42);
            }
        }
        let put = |ctx: &mut Ctx, m: &Mesh3, mat: MaterialId| {
            if !m.idx.is_empty() {
                let id = ctx.mesh3d(m);
                ctx.spawn3d(Some(id), Some(mat), None, Tf3::IDENTITY);
            }
        };
        put(ctx, &floor, kit.carpet);
        put(ctx, &walls, kit.walls);
        put(ctx, &ceil, kit.ceiling);
        put(ctx, &band, kit.band);
        put(ctx, &stars, kit.star);
        put(ctx, &shades, kit.shade);
        put(ctx, &bulbs, kit.bulb);
        put(ctx, &felt, kit.felt);
        put(ctx, &tees, tee_mat);
        put(ctx, &rail_m, rails);
        put(ctx, &brass_m, brass);
        put(ctx, &holes_m, hole_mat);
        put(ctx, &chrome, kit.chrome);
        // Each fairway's flags (hidden while nobody plays it).
        let flag_nodes = [0usize, 1].map(|s| {
            let id = ctx.mesh3d(&flags[s]);
            ctx.spawn3d(Some(id), Some(mats.rubber[s]), None, Tf3::IDENTITY)
        });
        put(ctx, &bricks, brick);
        put(ctx, &towers, tower);
        put(ctx, &caps, cap_mat);
        put(ctx, &windows, window_mat);
        put(ctx, &darks, hole_mat);
        put(ctx, &tracks, track_mat);
        put(ctx, &jukes, juke);
        put(ctx, &juke_glows, juke_glow);
        let sails_mesh = ctx.mesh3d(&windmill().sails);
        let sails = ctx.spawn3d(Some(sails_mesh), Some(sail_mat), None, Tf3::at_v(sails_at));
        // The night's planet over the windmill hole's back wall.
        let (pm, pmat) = kit.planet;
        let p = ctx.spawn3d(
            Some(pm),
            Some(pmat),
            None,
            Tf3 {
                pos: room(3, -2.0, 2.2, -(HOLES[3].len + 1.25)),
                rot: Quat::IDENTITY,
                scale: Vec3::new(0.45, 0.45, 0.05),
            },
        );
        world.night_only(ctx, p);

        // ---- each golfer's moving parts
        let ball_mesh = ctx.mesh3d(&tint(Mesh3::sphere(BALL_R, 18, 12), w));
        let shadow_mesh = ctx.mesh3d(&mesh::disc(1.0, 20, Color::srgb(0.35, 0.33, 0.3), w));
        let dot_mesh = ctx.mesh3d(&tint(Mesh3::sphere(0.018, 8, 6), w));
        let power_mesh = ctx.mesh3d(&mesh::streak(0.07, 1.0, w));
        let mut beam = tint(Mesh3::cylinder(0.11, 1.8, 16), w);
        for (i, p) in beam.pos.clone().iter().enumerate() {
            let k = (1.0 - p[1] / 1.8).clamp(0.0, 1.0).powf(1.5);
            beam.col[i] = [k, k, k, 1.0];
        }
        let beam_mesh = ctx.mesh3d(&beam);
        let shaft_mesh = ctx.mesh3d(&tint(Mesh3::cylinder(0.011, 1.0, 6), w));
        let head_mesh = ctx.mesh3d(&slab(Vec3::new(0.05, 0.045, 0.14), Vec2::ONE, w));
        let golfers = [0usize, 1].map(|s| {
            let ball = ctx.spawn3d(Some(ball_mesh), Some(ball_mat), None, Tf3::IDENTITY);
            let shadow = ctx.spawn3d(Some(shadow_mesh), Some(mats.shadow), None, Tf3::IDENTITY);
            let dots = core::array::from_fn(|_| {
                ctx.spawn3d(Some(dot_mesh), Some(mats.glows[s]), None, Tf3::IDENTITY)
            });
            let power = ctx.spawn3d(Some(power_mesh), Some(mats.glows[s]), None, Tf3::IDENTITY);
            let beacon_mat = add_mat(ctx, mix(PLAYER_COLORS[s], Color::WHITE, 0.2), 0.55);
            let beacon = ctx.spawn3d(Some(beam_mesh), Some(beacon_mat), None, Tf3::IDENTITY);
            let shaft = ctx.spawn3d(Some(shaft_mesh), Some(kit.chrome), None, Tf3::IDENTITY);
            let head = ctx.spawn3d(Some(head_mesh), Some(brass), None, Tf3::IDENTITY);
            for n in dots
                .iter()
                .chain([&ball, &shadow, &power, &beacon, &shaft, &head])
            {
                ctx.set_visible(*n, false);
            }
            let cue = Label(
                ctx.spawn_text(
                    "",
                    38.0,
                    player_light(s),
                    5.0,
                    None,
                    Tf::at(0.0, -330.0, z::HUD),
                ),
                String::new(),
            );
            Golfer {
                on: false,
                putter: Putter::default(),
                turning: dadtainment_sdk::Turning::new(),
                aim_turn: 0.0,
                railed: false,
                looped: false,
                pos: Vec2::ZERO,
                vel: Vec2::ZERO,
                y: 0.0,
                roll: Roll::Address,
                putts: 0,
                home: false,
                settle: 0.0,
                line: Vec::new(),
                cam_pos: Vec3::ZERO,
                cam_look: Vec3::ZERO,
                cam_set: false,
                from_cam: Vec3::ZERO,
                from_look: Vec3::ZERO,
                stand: Vec3::ZERO,
                placed: None,
                ball,
                shadow,
                dots,
                power,
                beacon,
                beacon_k: 0.0,
                shaft,
                head,
                cue,
                bot_t: 0.0,
                bot_wait: 1.5 + s as f32,
                bot_hands: [0, 1].map(|_| ctx.spawn_empty(None, Tf::IDENTITY)),
                idle: 0.0,
                spin: Quat::IDENTITY,
            }
        });
        let spark_mesh = ctx.mesh3d(&tint(Mesh3::sphere(0.02, 6, 4), w));
        let spark_mat = add_mat(ctx, hexc(0xffd060), 4.0);
        let sparks = (0..SPARKS)
            .map(|_| {
                let n = ctx.spawn3d(Some(spark_mesh), Some(spark_mat), None, Tf3::IDENTITY);
                ctx.set_visible(n, false);
                (n, Vec3::ZERO, Vec3::ZERO, 0.0)
            })
            .collect();

        // ---- on screen
        let mut pill = Shape::new();
        pill.rounded_rect(
            Vec2::ZERO,
            Vec2::new(340.0, 92.0),
            46.0,
            gold(),
            dadtainment_sdk::shade(gold(), 0.8),
        );
        pill.rounded_rect(
            Vec2::ZERO,
            Vec2::new(328.0, 80.0),
            40.0,
            rgba(0, 0, 0, 0.72),
            rgba(0, 0, 0, 0.72),
        );
        let pill_mesh = ctx.mesh(&pill, false);
        let pill = ctx.spawn_mesh(pill_mesh, None, Tf::at(0.0, 470.0, z::HUD));
        let count = ctx.spawn_text(
            "STARS 0",
            46.0,
            gold(),
            5.0,
            Some(pill),
            Tf::at(0.0, 2.0, 0.5),
        );
        let hole_label = ctx.spawn_text("", 32.0, cream(), 4.0, None, Tf::at(0.0, 400.0, z::HUD));
        let fy = ctx.field().y;
        let mut line = Shape::new();
        line.rounded_rect(
            Vec2::ZERO,
            Vec2::new(14.0, fy + 40.0),
            0.0,
            Color::srgb(0.1, 0.06, 0.04),
            Color::srgb(0.1, 0.06, 0.04),
        );
        line.rounded_rect(
            Vec2::ZERO,
            Vec2::new(4.0, fy + 40.0),
            0.0,
            Color::srgb(1.0, 0.8, 0.35),
            Color::srgb(0.9, 0.6, 0.2),
        );
        let line = ctx.mesh(&line, false);
        let divider = ctx.spawn_mesh(line, None, Tf::at(0.0, 0.0, z::HUD - 3.0));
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
        let mut g = Golf {
            state: State::Parked,
            clock: 0.0,
            holes: round(3),
            k: 0,
            stars: 0,
            golfers,
            sails,
            sparks,
            on: false,
            pill,
            count,
            hole_label,
            divider,
            chips,
            screen: Vec::new(),
            bobs: Vec::new(),
            pops: Pops::default(),
            cheering: [false; 2],
            seed: 0x3b9a_c5d1,
            split: false,
            said_cup: false,
            flags: flag_nodes,
        };
        g.show(ctx, false);
        g
    }

    fn rand(&mut self) -> f32 {
        crate::rand(&mut self.seed)
    }

    fn hole(&self) -> &'static HoleDef {
        &HOLES[self.holes[self.k.min(self.holes.len() - 1)]]
    }

    fn hole_index(&self) -> usize {
        self.holes[self.k.min(self.holes.len() - 1)]
    }

    pub fn split(&self) -> bool {
        self.on && self.split
    }

    fn show(&mut self, ctx: &mut Ctx, on: bool) {
        self.on = on;
        for n in [self.pill, self.hole_label] {
            ctx.set_visible(n, on);
        }
        ctx.set_visible(self.divider, false);
        for s in 0..2 {
            ctx.set_visible(self.chips[s], false);
            let g = &mut self.golfers[s];
            g.cue.set(ctx, "");
            if !on {
                g.on = false;
                for n in g
                    .dots
                    .iter()
                    .chain([&g.ball, &g.shadow, &g.power, &g.beacon, &g.shaft, &g.head])
                {
                    ctx.set_visible(*n, false);
                }
            }
        }
    }

    /// From the Play Card: a round of `holes` (3 or 6).
    pub fn start(&mut self, ctx: &mut Ctx, world: &mut World, holes: usize) {
        self.holes = round(holes);
        self.k = 0;
        self.stars = 0;
        self.said_cup = false;
        world.go(ctx, Place::Golf);
        self.uncheer(ctx);
        self.show(ctx, true);
        ctx.seat_limit(2);
        ctx.seats(op::SEATS_ROUND);
        ctx.avatar_fade(false);
        ctx.avatar_view(true);
        self.pops.spoke = None;
        self.go(ctx, State::Play);
        self.begin_hole(ctx, world);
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
                ctx.set_text(self.count, &format!("STARS {}", self.stars));
            }
            State::HoleDone => {}
            State::Results => self.enter_results(ctx),
        }
    }

    /// Who's playing: whoever is seated (Red's fairway if nobody is:
    /// autoplay, the keyboard).
    fn sides(ctx: &Ctx) -> [bool; 2] {
        let here = [ctx.player(0).is_some(), ctx.player(1).is_some()];
        if here == [false, false] {
            [true, false]
        } else {
            here
        }
    }

    /// A new hole: every golfer at their tee, the view cut to it.
    fn begin_hole(&mut self, ctx: &mut Ctx, world: &mut World) {
        let k = self.hole_index();
        let h = self.hole();
        let sides = Self::sides(ctx);
        for s in 0..2 {
            self.start_golfer(ctx, s, sides[s]);
        }
        let last = self.k + 1 == self.holes.len();
        let label = if last {
            "Last hole!".to_string()
        } else {
            format!("Hole {} of {}", self.k + 1, self.holes.len())
        };
        ctx.set_text(self.hole_label, &label);
        self.pops
            .say(ctx, h.name, cream(), 64.0, Vec2::new(0.0, 250.0), 2.0);
        world.set_spots(
            ctx,
            Place::Golf,
            [room(k, 0.0, 3.0, -1.5), room(k, 0.0, 3.0, -h.len * 0.8)],
        );
        ctx.log(&format!(
            "golf: hole {} ({}), {}",
            self.k + 1,
            h.name,
            if sides == [true, true] {
                "two golfers"
            } else {
                "one golfer"
            }
        ));
    }

    fn start_golfer(&mut self, ctx: &mut Ctx, s: usize, on: bool) {
        let h = self.hole();
        let k = self.hole_index();
        // (Nobody on a fairway: its flag goes, so a lone golfer's twin
        // doesn't look like a second game.)
        ctx.set_visible(self.flags[s], on);
        let g = &mut self.golfers[s];
        g.on = on;
        g.pos = h.tee;
        g.vel = Vec2::ZERO;
        g.y = 0.0;
        g.roll = Roll::Address;
        g.putts = 0;
        g.home = false;
        g.railed = false;
        g.looped = false;
        g.aim_turn = 0.0;
        // The view opens over the cup, looking back down the hole, and
        // glides to the tee (the hole shown once before the first putt).
        g.settle = 3.5;
        g.cam_set = true;
        g.cam_pos = at(s, k, 0.0, h.cup.y + 1.6, 2.4);
        g.cam_look = at(s, k, 0.0, h.len * 0.35, 0.0);
        g.from_cam = g.cam_pos;
        g.from_look = g.cam_look;
        g.beacon_k = 0.0;
        g.idle = 0.0;
        g.putter.reset();
        g.placed = None;
        g.line = h.line(g.pos).0;
        for n in g
            .dots
            .iter()
            .chain([&g.ball, &g.shadow, &g.power, &g.beacon, &g.shaft, &g.head])
        {
            ctx.set_visible(*n, false);
        }
        if !on {
            g.roll = Roll::Home;
            g.cue.set(ctx, "");
        }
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

    // ---- per frame --------------------------------------------------------------------

    pub fn update(&mut self, ctx: &mut Ctx, world: &mut World) {
        if self.state == State::Parked {
            return;
        }
        let dt = ctx.dt();
        self.clock += dt;
        for b in &self.bobs {
            b.update(ctx);
        }
        self.pops.update(ctx);
        // Someone came: their ball at the tee; someone went: theirs is put
        // away (the other plays on, full screen).
        if matches!(self.state, State::Play | State::HoleDone) {
            let sides = Self::sides(ctx);
            for s in 0..2 {
                if sides[s] && !self.golfers[s].on {
                    ctx.sound("core:join", 0.5);
                    self.start_golfer(ctx, s, true);
                    let x = self.half_x(s, true);
                    self.pops.say(
                        ctx,
                        &format!("Welcome, {}!", player_name(s)),
                        player_light(s),
                        66.0,
                        Vec2::new(x, 230.0),
                        1.8,
                    );
                } else if !sides[s] && self.golfers[s].on && ctx.players_changed() {
                    self.start_golfer(ctx, s, false);
                }
            }
        }
        match self.state {
            State::Play => {
                for s in 0..2 {
                    if self.golfers[s].on {
                        self.golfer_step(ctx, s);
                    }
                }
                let all_home =
                    (0..2).all(|s| !self.golfers[s].on || self.golfers[s].roll == Roll::Home);
                if all_home {
                    self.go(ctx, State::HoleDone);
                    let both = self.golfers.iter().filter(|g| g.on).count() == 2;
                    if both {
                        self.pops
                            .say(ctx, "Both home!", gold(), 84.0, Vec2::new(0.0, 250.0), 1.8);
                    }
                    ctx.sound("core:cheer", 0.35);
                }
            }
            State::HoleDone => {
                if self.clock > HOLE_CHEER {
                    if self.k + 1 >= self.holes.len() {
                        self.go(ctx, State::Results);
                    } else {
                        self.k += 1;
                        self.go(ctx, State::Play);
                        self.begin_hole(ctx, world);
                    }
                }
            }
            _ => {}
        }
        self.draw(ctx);
    }

    /// Where a golfer's calls go across the screen.
    fn half_x(&self, s: usize, split: bool) -> f32 {
        if split {
            if s == 0 { -480.0 } else { 480.0 }
        } else {
            -470.0
        }
    }

    fn golfer_step(&mut self, ctx: &mut Ctx, s: usize) {
        let dt = ctx.dt();
        let h = self.hole();
        let auto = ctx.autoplay();
        let body = ctx.player(s);
        let arms = body.as_ref().and_then(arms::read);
        let ready = self.golfers[s].roll == Roll::Address && self.golfers[s].settle <= 0.0;
        if auto && ready {
            if let Some(a) = &arms {
                self.bot_hands(ctx, s, a);
            }
        }
        let hx = self.half_x(s, self.split);
        let g = &mut self.golfers[s];
        g.settle -= dt;
        g.idle += dt;
        let mut stroke = g.putter.update(arms.as_ref(), dt, ready);
        if let Some(why) = g.putter.dropped.take() {
            ctx.log(&format!("golf: P{} swing not read: {why}", s + 1));
        }
        // The aim turns with the body (their own facing-the-TV neutral; a
        // dead zone, so facing the TV putts along the line). Turned to
        // their right aims to the screen's right: Red's inner side, Blue's
        // outer (mirrored).
        if let Some(b) = &body {
            let turn = g.turning.update(b, dt);
            let m = if s == 0 { 1.0 } else { -1.0 };
            g.aim_turn = turn * AIM_TURN * m;
        }
        if stroke.is_none() && ready && ctx.key_enter() && s == 0 {
            stroke = Some(0.5);
        }
        // Autoplay: a bot whose swing didn't read for a while putts anyway
        // (logged, so a reading problem shows).
        if auto && stroke.is_none() && ready && g.idle > 8.0 {
            ctx.log(&format!("golf: P{} bot's swing not read for 8 s (holding {}, backswing {:.2}): putting for it", s + 1, g.putter.holding, g.putter.backswing()));
            stroke = Some(0.5);
        }
        // Four putts: the fifth rolls home by itself, with a cheer.
        if ready && g.putts >= HELP_AFTER && g.settle < -0.6 {
            stroke = Some(0.5);
            g.home = true;
        }
        match g.roll {
            Roll::Address => {
                if let Some(power) = stroke.filter(|_| ready) {
                    let (line, len) = h.line(g.pos);
                    let need = h.need(g.pos, len);
                    let v = if g.home {
                        need * 1.05
                    } else {
                        putt_speed(need, power)
                    };
                    let aim = (line[1] - line[0]).normalize_or(Vec2::Y);
                    let aim = if g.home { aim } else { turned(aim, g.aim_turn) };
                    g.vel = aim * v;
                    g.railed = false;
                    g.looped = false;
                    g.roll = Roll::Rolling;
                    g.putts += 1;
                    g.idle = 0.0;
                    g.cue.set(ctx, "");
                    ctx.sound("putt.wav", 0.4 + 0.3 * power);
                    ctx.log(&format!(
                        "golf: P{} putt {} (power {:.2}, {:.2} m/s for {:.2} needed){}",
                        s + 1,
                        g.putts,
                        power,
                        v,
                        need,
                        if g.home { ": rolling home" } else { "" }
                    ));
                    g.from_cam = g.cam_pos;
                    g.from_look = g.cam_look;
                    if g.home {
                        self.pops.say(
                            ctx,
                            "Here comes a helping roll!",
                            cream(),
                            52.0,
                            Vec2::new(hx, 200.0),
                            2.0,
                        );
                        self.pops.speak(
                            ctx,
                            "Here comes a helping roll!",
                            dadtainment_sdk::Voice::Bright,
                        );
                    }
                } else {
                    // The dots: the line to the cup, or (turned) straight
                    // the way they're aiming, as far.
                    let (line, _) = h.line(g.pos);
                    g.line = if g.aim_turn.abs() > 0.015 {
                        let first = line[0].distance(line[1]);
                        let aim = turned((line[1] - line[0]).normalize_or(Vec2::Y), g.aim_turn);
                        vec![line[0], line[0] + aim * first]
                    } else {
                        line
                    };
                    let cue = if g.putts == 0 || g.idle > 10.0 {
                        if g.putter.holding {
                            "Swing to the side... and back through!"
                        } else {
                            "Hands together, low!"
                        }
                    } else {
                        ""
                    };
                    g.cue.set(ctx, if ready { cue } else { "" });
                }
            }
            Roll::Rolling => {
                let steps = 4;
                let home = g.home;
                let mut rail = false;
                for _ in 0..steps {
                    let ev =
                        roll_step(h, &mut g.pos, &mut g.vel, dt.min(0.05) / steps as f32, home);
                    rail |= ev.rail;
                    if let Some(v) = ev.loop_in {
                        let entry = g.pos.x;
                        g.roll = if v >= LOOP_V {
                            Roll::Ride { s: 0.0, v, entry }
                        } else {
                            Roll::Back {
                                s: 0.0,
                                up: (v / LOOP_V).powi(2) * 0.4,
                                v,
                                entry,
                            }
                        };
                        ctx.log(&format!("golf: P{} into the loop at {v:.2} m/s", s + 1));
                        if v >= LOOP_V {
                            g.looped = true;
                            self.pops.say(
                                ctx,
                                "Loop-the-loop!",
                                gold(),
                                70.0,
                                Vec2::new(hx, 240.0),
                                1.6,
                            );
                            self.pops
                                .speak(ctx, "Loop the loop!", dadtainment_sdk::Voice::Bright);
                            ctx.sound("core:combo", 0.4);
                        }
                        break;
                    }
                    if ev.cup {
                        g.roll = Roll::Drop(0.0);
                        break;
                    }
                    if ev.stopped {
                        g.roll = Roll::Address;
                        g.settle = 0.5;
                        g.idle = 0.0;
                        g.putter.reset();
                        break;
                    }
                }
                if rail {
                    g.railed = true;
                    ctx.sound("rail.wav", 0.35);
                }
                g.y = h.height(g.pos.y);
                let v = g.vel;
                g.spin = Quat::from_rotation_x(-v.y * dt / BALL_R)
                    * Quat::from_rotation_z(v.x * dt / BALL_R)
                    * g.spin;
                if g.roll == Roll::Drop(0.0) {
                    self.in_cup(ctx, s);
                }
            }
            Roll::Ride { s: k, v, entry } => {
                // Round the loop: quick at the bottom, slow over the top.
                let dur = std::f32::consts::TAU * LOOP_R / (v * 0.75);
                let k = (k + dt / dur).min(1.0);
                let eased = k + 0.08 * (k * std::f32::consts::TAU).sin();
                let (p, y) = loop_at(h, entry, eased);
                g.pos = p;
                g.y = y;
                g.spin = Quat::from_rotation_x(-v * dt / BALL_R) * g.spin;
                if k >= 1.0 {
                    g.pos = Vec2::new(entry + LOOP_SHIFT, h.at + 0.02);
                    g.y = 0.0;
                    g.vel = Vec2::new(0.0, v * 0.8);
                    g.roll = Roll::Rolling;
                } else {
                    g.roll = Roll::Ride { s: k, v, entry };
                }
            }
            Roll::Back { s: k, up, v, entry } => {
                let k = k + dt / 1.1;
                let e = (k * std::f32::consts::PI).sin() * up;
                let (p, y) = loop_at(h, entry, e);
                g.pos = Vec2::new(entry, p.y);
                g.y = y;
                if k >= 1.0 {
                    g.pos = Vec2::new(entry, h.at - 0.02);
                    g.y = 0.0;
                    g.vel = Vec2::new(0.0, -v * 0.5);
                    g.roll = Roll::Rolling;
                    self.pops.say(
                        ctx,
                        "A bigger putt goes round!",
                        cream(),
                        50.0,
                        Vec2::new(hx, 200.0),
                        2.0,
                    );
                } else {
                    g.roll = Roll::Back { s: k, up, v, entry };
                }
            }
            Roll::Drop(t) => {
                let t = t + dt;
                g.roll = if t > 0.35 { Roll::Home } else { Roll::Drop(t) };
                g.y = -t * 0.25;
            }
            Roll::Home => {}
        }
    }

    /// The ball drops: a shared star, a cheer by colour, sparks at the cup.
    fn in_cup(&mut self, ctx: &mut Ctx, s: usize) {
        self.stars += 1;
        ctx.set_text(self.count, &format!("STARS {}", self.stars));
        ctx.sound("cup.wav", 0.6);
        ctx.sound("core:golden", 0.4);
        let g = &self.golfers[s];
        let helped = g.home;
        let putts = g.putts;
        let k = self.hole_index();
        let cup = at(s, k, self.hole().cup.x, self.hole().cup.y, 0.05);
        let x = self.half_x(s, self.split);
        // The cheer follows what the ball did (never how many putts).
        let line = if helped {
            format!("Home it goes! A star for {}!", player_name(s))
        } else if g.looped {
            format!("Round the loop and in! A star for {}!", player_name(s))
        } else if self.hole().feature == Feature::Windmill {
            format!("Through the gate and in! A star for {}!", player_name(s))
        } else if g.railed {
            format!("Off the rail and in! A star for {}!", player_name(s))
        } else {
            format!("In the cup! A star for {}!", player_name(s))
        };
        self.pops.say(
            ctx,
            &line,
            player_light(s),
            if self.split { 46.0 } else { 62.0 },
            Vec2::new(x, 300.0),
            2.0,
        );
        if !self.said_cup {
            self.said_cup = true;
            self.pops
                .speak(ctx, "In the cup! A star!", dadtainment_sdk::Voice::Bright);
        }
        for i in 0..SPARKS {
            let a = i as f32 / SPARKS as f32 * std::f32::consts::TAU + self.rand();
            let v = Vec3::new(a.cos() * 0.8, 1.6 + 1.2 * self.rand(), a.sin() * 0.8);
            let n = self.sparks[i].0;
            ctx.set_visible(n, true);
            self.sparks[i] = (n, cup, v, 0.55 + 0.3 * self.rand());
        }
        // The other still putting: cheer them on.
        let other = 1 - s;
        if self.golfers[other].on && self.golfers[other].roll != Roll::Home {
            self.golfers[s]
                .cue
                .set(ctx, &format!("Cheer on {}!", player_name(other)));
        }
        ctx.log(&format!(
            "golf: P{} in the cup after {} putt(s){}",
            s + 1,
            putts,
            if helped { " (rolled home)" } else { "" }
        ));
    }

    /// The bot's hands: together, low; back, then through.
    fn bot_hands(&mut self, ctx: &mut Ctx, s: usize, a: &Arms) {
        let dt = ctx.dt();
        let r = self.rand();
        let g = &mut self.golfers[s];
        g.bot_wait -= dt;
        let rest = [Vec2::new(-0.07, -0.85), Vec2::new(0.07, -0.85)];
        let mut off = 0.0;
        if g.bot_wait <= 0.0 {
            g.bot_t += dt;
            let t = g.bot_t;
            let back = 0.25 + 0.2 * ((g.putts as f32 * 1.7).sin() * 0.5 + 0.5);
            off = if t < 0.5 {
                0.0
            } else if t < 1.2 {
                let u = (t - 0.5) / 0.7;
                back * u * u * (3.0 - 2.0 * u)
            } else if t < 1.45 {
                let u = (t - 1.2) / 0.25;
                back * (1.0 - u) - 0.25 * u
            } else {
                -0.25
            };
            if t > 2.2 {
                g.bot_t = 0.0;
                g.bot_wait = 1.0 + r;
            }
        }
        for (k, p) in rest.iter().enumerate() {
            let w = a.to_world(*p + Vec2::new(off, 0.0));
            ctx.set_transform(g.bot_hands[k], Tf::at_v(w, 0.0));
            ctx.bot_reach(g.bot_hands[k], k == 1, ctx.time() + 0.06);
        }
    }

    // ---- drawing ----------------------------------------------------------------------

    /// The views (split or full screen), each golfer at their ball, the
    /// balls, aim dots, power lines, beacons, putters; the windmill's
    /// sails, the sparks; the chips and cues.
    fn draw(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt();
        let t = ctx.time();
        let k = self.hole_index();
        let h = self.hole();
        let on: Vec<usize> = (0..2).filter(|&s| self.golfers[s].on).collect();
        let split = on.len() == 2 && ctx.split3d_available();
        if split != self.split {
            self.split = split;
            for s in 0..2 {
                self.golfers[s].cam_set = false;
            }
        }
        // The sails turn.
        let sails_at = room(3, 0.0, 1.6, -(HOLES[3].at) + 0.42);
        ctx.set_transform3d(
            self.sails,
            Tf3 {
                pos: sails_at,
                rot: Quat::from_rotation_z(-t * 0.7),
                scale: Vec3::ONE,
            },
        );
        for s in 0..2 {
            let gon = self.golfers[s].on && self.state != State::Results;
            let g = &mut self.golfers[s];
            let show_ball = gon && g.roll != Roll::Home;
            ctx.set_visible(g.ball, show_ball);
            ctx.set_visible(g.shadow, show_ball && g.y > -0.01);
            if !gon {
                for n in g
                    .dots
                    .iter()
                    .chain([&g.power, &g.beacon, &g.shaft, &g.head])
                {
                    ctx.set_visible(*n, false);
                }
                // The results: each golfer by their own cup, facing the
                // view (the one shot of both, from down the hole).
                // (Placed every frame here: whatever the core does with the
                // seats at the end band, they stay by their cups.)
                if self.state == State::Results && g.on {
                    let p = at(s, k, h.cup.x + 0.4, h.cup.y + 0.3, 0.0);
                    let rot = Quat::from_rotation_y(std::f32::consts::PI);
                    ctx.avatar3d_place(s, p, rot, 1.0, 0.0);
                    g.placed = Some((p, rot));
                }
                continue;
            }
            let ball_w = at(s, k, g.pos.x, g.pos.y, g.y + BALL_R);
            ctx.set_transform3d(
                g.ball,
                Tf3 {
                    pos: ball_w,
                    rot: g.spin,
                    scale: Vec3::ONE,
                },
            );
            let ground = h.height(g.pos.y);
            ctx.set_transform3d(
                g.shadow,
                Tf3 {
                    pos: at(s, k, g.pos.x, g.pos.y, ground + 0.004),
                    rot: Quat::IDENTITY,
                    scale: Vec3::new(BALL_R * 1.2, 1.0, BALL_R * 1.2),
                },
            );
            // The aim dots along the line (drifting towards the cup).
            let address = g.roll == Roll::Address && self.state == State::Play;
            let pts = &g.line;
            let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
            for (j, &d) in g.dots.iter().enumerate() {
                let show = address && pts.len() >= 2 && total > 0.3;
                ctx.set_visible(d, show);
                if !show {
                    continue;
                }
                let mut along =
                    ((j as f32 + (t * 0.8).fract()) / DOTS as f32) * (total - 0.15) + 0.12;
                let mut p = pts[0];
                for w in pts.windows(2) {
                    let l = w[0].distance(w[1]);
                    if along <= l {
                        p = w[0].lerp(w[1], along / l.max(1e-4));
                        break;
                    }
                    along -= l;
                    p = w[1];
                }
                let fade = 1.0 - j as f32 / DOTS as f32 * 0.5;
                ctx.set_transform3d(
                    d,
                    Tf3 {
                        pos: at(s, k, p.x, p.y, h.height(p.y) + 0.012),
                        rot: Quat::IDENTITY,
                        scale: Vec3::splat(fade),
                    },
                );
            }
            // The power line: back from the ball as the swing goes back.
            let back = if address { g.putter.backswing() } else { 0.0 };
            ctx.set_visible(g.power, back > 0.05);
            if back > 0.05 && pts.len() >= 2 {
                let aim = (pts[1] - pts[0]).normalize_or(Vec2::Y);
                let dw = dir_w(s, aim);
                let rot = Quat::from_rotation_y((dw.x).atan2(dw.z));
                ctx.set_transform3d(
                    g.power,
                    Tf3 {
                        pos: at(s, k, g.pos.x, g.pos.y, 0.008) - dw * 0.08,
                        rot,
                        scale: Vec3::new(1.0, 1.0, 0.2 + 0.8 * back),
                    },
                );
            }
            // The cup's beacon in their colour, fading as the ball drops.
            let want = if matches!(g.roll, Roll::Home | Roll::Drop(_)) {
                0.0
            } else {
                1.0
            };
            g.beacon_k += (want - g.beacon_k) * (1.0 - (-3.0 * dt).exp());
            ctx.set_visible(g.beacon, g.beacon_k > 0.02);
            // (Thinner close up: it marks the cup, it never fills the view.)
            let near = (g.pos.distance(h.cup) / 2.0).clamp(0.35, 1.0);
            let pulse =
                (1.0 + 0.06 * (t * 2.4 + s as f32).sin()) * (h.cup_r() / CUP_R).min(1.2) * near;
            ctx.set_transform3d(
                g.beacon,
                Tf3 {
                    pos: at(s, k, h.cup.x, h.cup.y, 0.0),
                    rot: Quat::IDENTITY,
                    scale: Vec3::new(pulse * 0.8, g.beacon_k, pulse * 0.8),
                },
            );
            // Where they stand: beside the ball, side-on, on the outer side
            // (the line's left for Red; Blue's mirrored), facing it. They
            // stay put while it rolls; then step to it.
            let aim = if pts.len() >= 2 {
                (pts[1] - pts[0]).normalize_or(Vec2::Y)
            } else {
                Vec2::Y
            };
            let outer = Vec2::new(-aim.y, aim.x);
            let want_stand = if g.roll == Roll::Address {
                Some(at(
                    s,
                    k,
                    g.pos.x + outer.x * 0.42,
                    g.pos.y + outer.y * 0.42 - 0.04,
                    0.0,
                ))
            } else {
                None
            };
            if let Some(w) = want_stand {
                if g.placed.is_none() {
                    g.stand = w;
                } else {
                    g.stand = g.stand.lerp(w, 1.0 - (-4.0 * dt).exp());
                }
            }
            let face_l = Vec2::new(aim.y, -aim.x);
            let fw = dir_w(s, face_l);
            let rot = Quat::from_rotation_y((-fw.x).atan2(-fw.z));
            let here = ctx.player(s).is_some();
            if here
                && g.placed
                    .is_none_or(|(p, r)| p.distance(g.stand) > 0.004 || r.angle_between(rot) > 0.01)
            {
                ctx.avatar3d_place(s, g.stand, rot, 1.0, 0.0);
                g.placed = Some((g.stand, rot));
            }
            // The putter in their hands: the shaft from between them down to
            // the brass mallet on the felt.
            let hands = [false, true].map(|r| ctx.avatar_hand(s, r));
            let grip = match hands {
                [Some(l), Some(r)] => Some((l + r) * 0.5),
                [Some(p), None] | [None, Some(p)] => Some(p),
                _ => None,
            };
            let show_putter = here && grip.is_some() && self.state == State::Play;
            ctx.set_visible(g.shaft, show_putter);
            ctx.set_visible(g.head, show_putter);
            if let Some(gp) = grip.filter(|_| show_putter) {
                let toward = fw;
                let head = Vec3::new(gp.x, 0.03, gp.z) + toward * 0.2;
                let d = head - gp;
                let len = d.length().max(0.1);
                ctx.set_transform3d(
                    g.shaft,
                    Tf3 {
                        pos: gp,
                        rot: Quat::from_rotation_arc(Vec3::Y, d / len),
                        scale: Vec3::new(1.0, len, 1.0),
                    },
                );
                let along = dir_w(s, aim);
                ctx.set_transform3d(
                    g.head,
                    Tf3 {
                        pos: head,
                        rot: Quat::from_rotation_y(along.x.atan2(along.z)),
                        scale: Vec3::ONE,
                    },
                );
            }
        }
        // The sparks.
        for sp in &mut self.sparks {
            if sp.3 > 0.0 {
                sp.3 -= dt;
                sp.2.y -= 5.0 * dt;
                sp.1 += sp.2 * dt;
                if sp.3 <= 0.0 {
                    ctx.set_visible(sp.0, false);
                } else {
                    ctx.set_transform3d(
                        sp.0,
                        Tf3 {
                            pos: sp.1,
                            rot: Quat::IDENTITY,
                            scale: Vec3::splat((sp.3 / 0.6).min(1.0) * 1.3),
                        },
                    );
                }
            }
        }
        self.cameras(ctx, split);
        // The chips, the cues, the divider.
        ctx.set_visible(
            self.divider,
            split && self.on && self.state != State::Results,
        );
        for s in 0..2 {
            let gon = self.golfers[s].on && self.on;
            ctx.set_visible(self.chips[s], gon);
            let x = if split {
                if s == 0 { -815.0 } else { 815.0 }
            } else {
                -815.0
            };
            ctx.set_transform(self.chips[s], Tf::at(x, -490.0, z::HUD));
            let cx = if split {
                if s == 0 { -480.0 } else { 480.0 }
            } else {
                0.0
            };
            ctx.set_transform(self.golfers[s].cue.0, Tf::at(cx, -330.0, z::HUD));
        }
    }

    /// Each golfer's view: raised behind the ball on the ball-to-cup line
    /// (the cup and its beacon in view); leaning in after a rolling ball;
    /// swung round to the side for the loop.
    fn cameras(&mut self, ctx: &mut Ctx, split: bool) {
        let dt = ctx.dt();
        let k = self.hole_index();
        let h = self.hole();
        // The results: one view of both cups and both golfers (no halves).
        if self.state == State::Results {
            // (Aimed at their chests, so both cheering golfers stand above
            // the end band.)
            let pos = room(k, 0.0, 2.0, -(h.cup.y - 4.4));
            // (Aimed a little high, so their raised hands sit under the
            // title and its line.)
            ctx.camera3d(&Camera3 {
                fov_y_deg: 50.0,
                ..Camera3::looking_at(pos, room(k, 0.0, 1.45, -h.cup.y))
            });
            return;
        }
        let mut cams: [Option<Camera3>; 2] = [None, None];
        for s in 0..2 {
            let g = &mut self.golfers[s];
            if !g.on {
                continue;
            }
            let ball = g.pos;
            let cup = h.cup;
            // The address view: behind the ball on its line to the cup.
            let dir = (cup - ball).normalize_or(Vec2::Y);
            let dir = if dir.y < 0.3 { Vec2::Y } else { dir };
            let dw = dir_w(s, dir);
            let ball_w = at(s, k, ball.x, ball.y, 0.0);
            let cup_w = at(s, k, cup.x, cup.y, 0.0);
            let dist = ball.distance(cup);
            let (rise, back) = cam_offsets(split);
            let (mut pos, mut look) = (
                ball_w - dw * back + Vec3::Y * rise,
                ball_w + (cup_w - ball_w) * 0.62 + Vec3::Y * 0.1,
            );
            if dist < 1.2 {
                look = (ball_w + cup_w) * 0.5;
            }
            // The loop hole: a little to the inner side, so the loop's face
            // and the funnel are both in sight.
            let inner = dir_w(s, Vec2::X);
            if h.feature == Feature::Loop && ball.y < h.at {
                pos += inner * 0.7 + Vec3::Y * 0.2;
            }
            match g.roll {
                Roll::Rolling | Roll::Drop(_) => {
                    // Lean in after the ball (a little near the windmill),
                    // along the line the putt was struck on (no swinging
                    // round as it passes the cup).
                    // (Rising a little as it goes, over the golfer's head:
                    // never through them.)
                    let lean = if h.feature == Feature::Windmill {
                        0.15
                    } else {
                        0.3
                    };
                    let d0 = Vec3::new(
                        g.from_look.x - g.from_cam.x,
                        0.0,
                        g.from_look.z - g.from_cam.z,
                    )
                    .normalize_or(dw);
                    let follow = at(s, k, g.pos.x, g.pos.y, 0.0);
                    let ahead = (follow - g.from_cam).dot(d0).max(0.0);
                    pos = g.from_cam
                        + d0 * (ahead * lean).min(0.7)
                        + Vec3::Y * (ahead * 0.1).min(0.5);
                    // After the loop ride: up and in towards the middle,
                    // following the ball to the funnel (the golfer back by the
                    // tee stays out of the picture, never half in it).
                    if g.looped {
                        pos += dir_w(s, Vec2::X) * 0.8 + Vec3::Y * 0.5;
                    }
                    look = g.from_look.lerp(follow.lerp(cup_w, 0.5), 0.6);
                }
                // Home: back to the view it was struck from, on the cup.
                Roll::Home => {
                    pos = g.from_cam;
                    look = g.from_look.lerp(cup_w, 0.5);
                }
                Roll::Ride { .. } | Roll::Back { .. } => {
                    // Swung round to the loop's inner side.
                    let centre = at(s, k, 0.0, h.at, LOOP_R);
                    // (Back far enough that the golfer by the tee stays in
                    // the picture.)
                    pos = centre + inner * 2.6 + dir_w(s, -Vec2::Y) * 2.0 + Vec3::Y * 0.9;
                    look = centre;
                }
                _ => {}
            }
            if !g.cam_set {
                g.cam_set = true;
                g.cam_pos = pos;
                g.cam_look = look;
            } else {
                let rate = match g.roll {
                    Roll::Ride { .. } | Roll::Back { .. } => 3.0,
                    _ => 2.2,
                };
                let a = 1.0 - (-rate * dt).exp();
                g.cam_pos = g.cam_pos.lerp(pos, a);
                g.cam_look = g.cam_look.lerp(look, a);
            }
            let fov = if split { 56.0 } else { 50.0 };
            cams[s] = Some(Camera3 {
                fov_y_deg: fov,
                ..Camera3::looking_at(g.cam_pos, g.cam_look)
            });
        }
        match (cams[0], cams[1]) {
            (Some(a), Some(b)) if split => ctx.camera3d_split(&a, &b),
            (Some(a), _) => ctx.camera3d(&a),
            (None, Some(b)) => ctx.camera3d(&b),
            (None, None) => ctx.camera3d(&Camera3 {
                fov_y_deg: 50.0,
                ..Camera3::looking_at(room(k, 0.0, 2.0, 2.5), room(k, 0.0, 0.0, -h.len))
            }),
        }
    }

    fn enter_results(&mut self, ctx: &mut Ctx) {
        ctx.avatar_fade(true);
        ctx.sound("core:fanfare", 0.5);
        ctx.sound("core:cheer", 0.45);
        // (The round is over: no "Last hole!" over the cheer.)
        ctx.set_text(self.hole_label, "");
        let here: Vec<usize> = (0..2).filter(|&s| ctx.player(s).is_some()).collect();
        for s in 0..2 {
            self.golfers[s].cue.set(ctx, "");
            let g = &self.golfers[s];
            for n in g.dots.iter().chain([&g.power, &g.shaft, &g.head]) {
                ctx.set_visible(*n, false);
            }
        }
        if ctx.avatar_pose_available() {
            if let Some(pose) = dadtainment_sdk::poses::named("cheer") {
                for &s in &here {
                    ctx.avatar3d_pose(Some(s), Some(&pose));
                    self.cheering[s] = true;
                }
            }
        }
        let n = self.holes.len();
        let title = if here.len() == 2 {
            format!("{n} holes, {} stars together!", self.stars)
        } else {
            format!("{n} holes, {} stars!", self.stars)
        };
        let node = ctx.spawn_text(&title, 90.0, gold(), 9.0, None, Tf::at(0.0, 360.0, z::HUD));
        self.screen.push(node);
        self.bobs.push(Bob {
            node,
            base: Vec2::new(0.0, 360.0),
            z: z::HUD,
            phase: 0.0,
        });
        let line = match here.as_slice() {
            [a, b] => format!("What a round, {} and {}!", player_name(*a), player_name(*b)),
            [a] => format!("What a round, {}!", player_name(*a)),
            _ => "What a round!".to_string(),
        };
        let l = ctx.spawn_text(&line, 50.0, cream(), 5.0, None, Tf::at(0.0, 275.0, z::HUD));
        self.screen.push(l);
        self.pops.spoke = None;
        self.pops.speak(
            ctx,
            "What a round! Great putting!",
            dadtainment_sdk::Voice::Guide,
        );
        ctx.log(&format!(
            "golf: round over: {} holes, {} stars",
            n, self.stars
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{TORSO, body, person};

    #[test]
    fn every_hole_is_whole_and_its_line_is_clear() {
        for h in &HOLES {
            assert!(
                h.cup.y < h.len - 0.2 && h.tee.y > 0.2 && h.cup.x.abs() < h.hw - 0.1,
                "{}",
                h.name
            );
            let (pts, len) = h.line(h.tee);
            assert!(len >= h.tee.distance(h.cup) - 1e-3);
            for w in pts.windows(2) {
                assert!(h.clear(w[0], w[1]), "{}", h.name);
            }
        }
        // The bumper hole banks off a rail.
        assert_eq!(HOLES[1].line(HOLES[1].tee).0.len(), 3);
    }

    /// A putt at middling power drops on every hole, within a few putts;
    /// the helping roll always does.
    #[test]
    fn a_middling_putt_gets_home_on_every_hole() {
        for (i, h) in HOLES.iter().enumerate() {
            // (A weak swing may need the helping roll: the game's fifth putt.)
            for (power, helped, most) in [
                (0.5, false, HELP_AFTER),
                (0.9, false, HELP_AFTER),
                (0.15, true, HELP_AFTER + 1),
                (0.5, true, 1),
            ] {
                let mut pos = h.tee;
                let mut putts = 0;
                let mut dropped = false;
                while putts < most && !dropped {
                    putts += 1;
                    let home = helped && putts == most;
                    let (line, len) = h.line(pos);
                    let need = h.need(pos, len);
                    let v = if home {
                        need * 1.05
                    } else {
                        putt_speed(need, power)
                    };
                    let mut vel = (line[1] - line[0]).normalize() * v;
                    for _ in 0..3000 {
                        let ev = roll_step(h, &mut pos, &mut vel, 1.0 / 120.0, home);
                        if let Some(v) = ev.loop_in {
                            if v >= LOOP_V {
                                pos = Vec2::new(pos.x + LOOP_SHIFT, h.at + 0.02);
                                vel = Vec2::new(0.0, v * 0.8);
                            } else {
                                pos.y = h.at - 0.02;
                                vel = Vec2::new(0.0, -v * 0.5);
                            }
                        }
                        if ev.cup {
                            dropped = true;
                            break;
                        }
                        if ev.stopped {
                            break;
                        }
                    }
                }
                assert!(
                    dropped,
                    "hole {i} ({}) power {power} helped {helped}: not home in {most}",
                    h.name
                );
            }
        }
    }

    /// The putt: hands together low, back and through: a stroke; swaying
    /// alone or hands apart: nothing.
    #[test]
    fn a_pendulum_swing_is_a_putt() {
        let run = |path: &dyn Fn(usize) -> (f32, f32)| {
            let mut p = Putter::default();
            let mut out = Vec::new();
            for i in 0..90 {
                let (x, apart) = path(i);
                let at = |dx: f32| Some(Vec2::new((x + dx) * TORSO, TORSO + -0.85 * TORSO));
                let j = person(0.0, 0.0, [at(-apart), at(apart)], None);
                if let Some(pw) = p.update(arms::read(&body(j)).as_ref(), 1.0 / 30.0, true) {
                    out.push(pw);
                }
            }
            out
        };
        let swing = |i: usize| {
            let t = i as f32 / 30.0;
            let x = if t < 0.6 {
                0.0
            } else if t < 1.2 {
                0.4 * (t - 0.6) / 0.6
            } else if t < 1.45 {
                0.4 - 0.7 * (t - 1.2) / 0.25
            } else {
                -0.3
            };
            (x, 0.06)
        };
        let s = run(&swing);
        assert_eq!(s.len(), 1, "{s:?}");
        assert!(s[0] > 0.3);
        // Hands far apart (not holding a putter): nothing.
        assert!(run(&|i| (swing(i).0, 0.6)).is_empty());
        // Still at address: nothing.
        assert!(run(&|_| (0.0, 0.06)).is_empty());
    }

    /// The same swing seen through a lagging, low-rate camera (a pose every
    /// other frame at 60 fps, the hands trailing their target by a tenth of
    /// a second, as the core's smoothing does): still one putt, each time.
    #[test]
    fn a_swing_reads_through_a_lagging_camera() {
        for back in [0.25f32, 0.35, 0.45] {
            let mut p = Putter::default();
            let mut seen = 0.0f32;
            let mut out = Vec::new();
            let dt = 1.0 / 60.0;
            for i in 0..240 {
                let t = i as f32 * dt;
                let target = if t < 0.8 {
                    0.0
                } else if t < 1.5 {
                    back * ((t - 0.8) / 0.7).min(1.0)
                } else if t < 1.75 {
                    back - (back + 0.25) * ((t - 1.5) / 0.25)
                } else {
                    -0.25
                };
                if i % 2 == 0 {
                    seen += (target - seen) * (1.0 - (-2.0 * dt / 0.1).exp());
                }
                let at = |dx: f32| Some(Vec2::new((seen + dx) * TORSO, TORSO + -0.85 * TORSO));
                let j = person(0.0, 0.0, [at(-0.07), at(0.07)], None);
                if let Some(pw) = p.update(arms::read(&body(j)).as_ref(), dt, true) {
                    out.push(pw);
                }
            }
            assert_eq!(out.len(), 1, "backswing {back}: {out:?}");
        }
    }

    /// Hands arriving at address (sinking into place, settling a little to
    /// one side), then a swing: one putt, never stuck on the settle.
    #[test]
    fn settling_at_address_is_not_a_backswing() {
        let mut p = Putter::default();
        let mut out = Vec::new();
        let dt = 1.0 / 30.0;
        for i in 0..150 {
            let t = i as f32 * dt;
            // 0..0.6 s: the hands come down from the chest; 0.6..1.6 s: a
            // slow settle 0.2 TL across; then the swing.
            let (x, y) = if t < 0.6 {
                (0.0, -0.45 - 0.4 * t / 0.6)
            } else if t < 1.6 {
                (0.2 * (t - 0.6), -0.85)
            } else if t < 2.3 {
                (0.2 + 0.35 * (t - 1.6) / 0.7, -0.85)
            } else if t < 2.55 {
                (0.55 - 0.6 * (t - 2.3) / 0.25, -0.85)
            } else {
                (-0.05, -0.85)
            };
            let at = |dx: f32| Some(Vec2::new((x + dx) * TORSO, TORSO + y * TORSO));
            let j = person(0.0, 0.0, [at(-0.07), at(0.07)], None);
            if let Some(pw) = p.update(arms::read(&body(j)).as_ref(), dt, true) {
                out.push((t, pw));
            }
        }
        assert_eq!(out.len(), 1, "{out:?}");
        assert!(out[0].0 > 2.3, "{out:?}");
    }

    /// At address, every hole's cup is on screen in each player's view
    /// (split and full screen).
    #[test]
    fn the_cup_is_in_view_at_address() {
        for (k, h) in HOLES.iter().enumerate() {
            for s in 0..2 {
                for split in [false, true] {
                    let ball = h.tee;
                    let dir = (h.cup - ball).normalize();
                    let dw = dir_w(s, dir);
                    let ball_w = at(s, k, ball.x, ball.y, 0.0);
                    let cup_w = at(s, k, h.cup.x, h.cup.y, 0.0);
                    let (rise, back) = cam_offsets(split);
                    let mut pos = ball_w - dw * back + Vec3::Y * rise;
                    if h.feature == Feature::Loop {
                        pos += dir_w(s, Vec2::X) * 0.7 + Vec3::Y * 0.2;
                    }
                    let look = ball_w + (cup_w - ball_w) * 0.62 + Vec3::Y * 0.1;
                    let fov = if split { 56.0 } else { 50.0 };
                    let cam = Camera3 {
                        fov_y_deg: fov,
                        ..Camera3::looking_at(pos, look)
                    };
                    let field = if split {
                        Vec2::new(960.0, 1080.0)
                    } else {
                        Vec2::new(1920.0, 1080.0)
                    };
                    for p in [cup_w, cup_w + Vec3::Y * 0.8, ball_w] {
                        let q = cam.project(p, field).unwrap_or(Vec2::splat(1e4));
                        assert!(
                            q.x.abs() < field.x * 0.45 && q.y.abs() < field.y * 0.45,
                            "hole {k} side {s} split {split}: {p} at {q}"
                        );
                    }
                }
            }
        }
    }
}
