//! Table tennis for two, a shared rally, split screen: each player has their own
//! half of the screen (Red left, Blue right, the core's zone line between)
//! showing the table from their own end, from just behind them, the way
//! they'd see it standing there. The two views are the same table turned
//! round: the ball coming at one player is going away in the other's view,
//! and each sees the other at the far end in their colour. Someone playing
//! the computer alone gets their own view across the whole screen (wider,
//! shown bigger, no divider, no second view), the computer at the far end.
//! A seat taken or given up changes the layout that same frame; a point
//! being played then is played again (a let).
//!
//! Each player's paddle is in one hand (grip.rs: the hand that swings
//! first, kept there through the camera's jitter and its swapped wrists,
//! moved only when the other hand is clearly the one playing), on a plane
//! just behind their end of the table: the blade on past the wrist, the
//! handle along the forearm, turning with it, turned over for a backhand
//! when the hand crosses the body.
//!
//! Playing takes a swing. The ball comes back when the blade meets it on
//! screen as it arrives and the paddle is swung at it (at RETURN_SWING
//! torso lengths a second or more, in the moments before contact or just
//! after): a fast swing drives it deep, a sideways one sends it that way.
//! A paddle held still only blocks: the ball pops up gently and drops on
//! the blocker's own side ("Swing to hit it back!"), so a hand held out
//! rigid never keeps a rally going by itself, and someone standing still
//! a while gets a friendly nudge. The ball spins,
//! and the spin is the swing's too: the paddle (the hand and the forearm's
//! turn, over the last tenth of a second) brushing up through the ball
//! gives topspin, chopping down backspin, sweeping across sidespin. In the
//! air the spin bends the ball (Magnus: topspin dips, backspin floats,
//! sidespin curves); off the table topspin kicks on low, backspin checks
//! and sits up; off a paddle that doesn't read it the incoming spin throws
//! the return (a still block of topspin goes high and long, of backspin
//! low), and brushing with it takes that out. A seam and a printed mark
//! turn with the spin so it can be seen.
//!
//! Kids get a hand: the hit radius is generous, every return is aimed over
//! the net onto the other half and partly towards the other player (only a
//! heavy spin blocked without reading it can carry it off), its speed is
//! kept catchable, and the aim allows for the spin's bend, so the ball
//! curves and dips but lands where the swing sent it. So a point usually
//! ends when a ball isn't reached.
//!
//! No versus scoring: a match is 5 or 11 shared rallies, played together
//! (nobody wins a point or the match; `Match` still counts which side the
//! ball ended on, only to change the serve every two rallies, and that is
//! never shown). The board over the table counts this rally's hits
//! ("HITS 6"); under it, "Rally 2 of 5" says which rally of the match this
//! is. The calls are shared and kind ("Nice rally!", "Great rally! 6
//! hits"), and the match ends with one shared cheer ("Great match!") for
//! both players, the longest rally a small detail under it; no winner, no
//! score, never a taunt or a "miss".
//!
//! A side with nobody on it gets a friendly computer player, so one can play
//! alone; DAD_AUTOPLAY bots play both sides and sometimes don't reach a
//! ball, so points end (one bot: the full-screen layout, its avatar's hand
//! sent to its paddle).

use std::ops::{Add, Mul, Sub};

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::ui::{Bob, PLAYER_COLORS, cream, gold, muted, player_light, player_name, z};
use dadtainment_sdk::{Color, Ctx, MeshId, Node, Shape, Tf, Vec2, landmark, mix, shade, star};

use crate::Pops;
use crate::grip::{self, Grip};
use crate::paint::*;
use crate::table3d::{self, Table3d};
use crate::world::{Mats, TABLE_TOP, World};

// ---- the table (metres) ------------------------------------------------------

/// Half the table's length (along, between the ends) and width (across).
const HALF_LEN: f32 = 1.37;
const HALF_W: f32 = 0.7625;
const NET_H: f32 = 0.1525;
/// The floor, below the table's top.
const FLOOR_H: f32 = -0.76;
const BALL_R: f32 = 0.02;
/// Gravity, softened: the ball floats a little so kids can reach it.
const G: f32 = 4.0;
/// Bounce off the table (vertical speed kept).
const BOUNCE: f32 = 0.86;
/// The ball's fastest way across (m/s).
const MAX_V: f32 = 5.0;
/// Past this far beyond an end, the ball's gone.
const OUT_LEN: f32 = HALF_LEN + 1.0;

// ---- spin ----------------------------------------------------------------------

/// The heaviest spin (rad/s, about 25 turns a second).
const SPIN_MAX: f32 = 160.0;
/// The Magnus pull: acceleration = MAGNUS x spin x velocity (so heavy spin
/// at 3 m/s pulls about 2 m/s², half the softened gravity).
const MAGNUS: f32 = 0.004;
/// Spin lost in the air, per second.
const SPIN_DECAY: f32 = 0.2;
/// The ball's rotational inertia (hollow shell: 2/3 m r²). Gripping
/// rubber or felt ends the slip at the contact: KICK of it goes into the
/// ball's path, GRIP into its spin.
const ALPHA: f32 = 2.0 / 3.0;
const KICK: f32 = ALPHA / (1.0 + ALPHA);
const GRIP: f32 = 1.0 - KICK;
/// The table's friction: enough that a plain ball rolls off it (losing
/// 40% of its pace) and a backspin one, still sliding, checks harder.
const TABLE_MU: f32 = 0.4;
/// Topspin skids lower off the table, backspin sits up (bounce x 1 -+ this
/// at the heaviest spin).
const SKID: f32 = 0.07;
/// The paddle's face moves faster than the wrist (the blade past the hand,
/// the wrist's snap).
const SPIN_GAIN: f32 = 1.6;
/// The paddle's blade centre: this far (px at the paddles' plane, the
/// handle's middle) on past the wrist along the forearm, so the handle
/// sits in the hand.
const BLADE_PX: f32 = 66.0;
/// The paddle turns with the forearm, smoothed this quickly (1/s: about
/// 40 ms, light enough not to lag a swing).
const ARM_FOLLOW: f32 = 25.0;
/// The hand crosses this far (px) past the shoulders' middle to turn the
/// paddle to a backhand (or back), so it doesn't flicker on the line.
const BACKHAND_PX: f32 = 18.0;
/// A sideways brush tilts the spin's axis a little (corkscrew), so a
/// curving ball kicks on the same way off the table.
const CORK: f32 = 0.35;
/// The swing is the paddle's average over this long (s), and a person's
/// hit keeps taking the follow-through this long after contact.
const SWING_WINDOW: f32 = 0.1;
const FOLLOW_SECS: f32 = 0.08;
/// A misread spin's throw (m/s) the aim takes up; past it, the return can
/// go long, wide or into the net.
const KICK_FREE: f32 = 0.9;

// ---- playing takes a swing ------------------------------------------------------

/// A return: the paddle's blade moving at the ball at least this fast
/// (torso lengths a second, the player's own) over SWING_LOOK s, before
/// contact or through BLOCK_GRACE s after it. A phone camera's jitter on a
/// still hand reads about 0.5 (a torso is ~190 world units, a wrist jumps
/// 0.02-0.07 of it a frame); a child's easy swing 2.5 or more.
const RETURN_SWING: f32 = 2.0;
const SWING_LOOK: f32 = 0.2;
const BLOCK_GRACE: f32 = 0.15;
/// A block: the ball pops up this long (s) and drops on the blocker's side,
/// with this much of its spin left.
const BLOCK_SECS: f32 = 0.55;
/// A still paddle blocks only a ball this near it on screen (px; or one
/// going past): a paddle merely near the ball's way waits for a swing.
const BLOCK_R: f32 = 70.0;
const BLOCK_SPIN: f32 = 0.15;
/// A serve flung without touching the ball: the paddle hand this fast.
const FLING: f32 = 5.0;
/// Standing still this long (s, in all, while it was theirs to play: their
/// serve, balls coming to them) gets a friendly nudge (at most once in
/// NUDGE_GAP s).
const NUDGE_SECS: f32 = 6.0;
const NUDGE_GAP: f32 = 12.0;

// ---- the views -----------------------------------------------------------------

/// Each view's camera: this far behind its end and this high above the
/// table's top, looking level, `FOCAL` px per metre at 1 m. The horizon
/// sits at `HORIZON` on screen.
const FOCAL: f32 = 918.0;
const CAM_D: f32 = 2.0;
const CAM_H: f32 = 1.2;
const HORIZON: f32 = 300.0;
/// The paddles' plane: this far behind each end.
const HIT_LD: f32 = -0.25;
/// Pixels per metre on the paddles' plane (meshes are drawn at this scale).
const REF: f32 = FOCAL / (HIT_LD + CAM_D);
/// A paddle this near the ball on screen hits it (generous).
const HIT_R: f32 = 130.0;
/// Where the ball can be hit: this far into the table to this far behind it.
const REACH_IN: f32 = 0.5;
const REACH_OUT: f32 = -0.8;

const SERVE_AUTO_SECS: f32 = 4.0;
const POINT_SECS: f32 = 1.9;
/// How often a bot reaches a ball it should.
const BOT_REACH: f32 = 0.84;
/// One person playing the computer: their view fills the screen, the
/// table this much bigger than in a half.
const SOLO_ZOOM: f32 = 1.4;
/// A side counts as someone's (for the layout) this long after they were
/// last seen: past the core's 5 s seat hold, so a moment out of view
/// doesn't change the screen.
const PRESENT_SECS: f32 = 6.0;

/// Along the table towards the other end: +1 from P1's end, -1 from P2's.
fn dir(side: usize) -> f32 {
    if side == 0 { 1.0 } else { -1.0 }
}

/// Whose half `d` (along) is over.
fn side_of(d: f32) -> usize {
    if d < 0.0 { 0 } else { 1 }
}

/// A point in the room: `u` across (P1's right), `d` along (P1's end at
/// -HALF_LEN, P2's at +HALF_LEN), `h` above the table's top.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct P3 {
    u: f32,
    d: f32,
    h: f32,
}

impl Add for P3 {
    type Output = P3;
    fn add(self, o: P3) -> P3 {
        P3 {
            u: self.u + o.u,
            d: self.d + o.d,
            h: self.h + o.h,
        }
    }
}

impl Sub for P3 {
    type Output = P3;
    fn sub(self, o: P3) -> P3 {
        P3 {
            u: self.u - o.u,
            d: self.d - o.d,
            h: self.h - o.h,
        }
    }
}

impl Mul<f32> for P3 {
    type Output = P3;
    fn mul(self, k: f32) -> P3 {
        P3 {
            u: self.u * k,
            d: self.d * k,
            h: self.h * k,
        }
    }
}

impl P3 {
    fn cross(self, o: P3) -> P3 {
        P3 {
            u: self.d * o.h - self.h * o.d,
            d: self.h * o.u - self.u * o.h,
            h: self.u * o.d - self.d * o.u,
        }
    }

    fn dot(self, o: P3) -> f32 {
        self.u * o.u + self.d * o.d + self.h * o.h
    }

    fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
}

/// A direction (a velocity, a spin) between the room and `side`'s frame:
/// the same half-turn both ways.
fn turn(side: usize, v: P3) -> P3 {
    let s = dir(side);
    P3 {
        u: v.u * s,
        d: v.d * s,
        h: v.h,
    }
}

/// `v` turned about `w` by `|w| dt` (Rodrigues).
#[cfg(test)]
fn spun(v: P3, w: P3, dt: f32) -> P3 {
    let n = w.len();
    if n < 1e-6 {
        return v;
    }
    let k = w * (1.0 / n);
    let (sin, cos) = (n * dt).sin_cos();
    v * cos + k.cross(v) * sin + k * (k.dot(v) * (1.0 - cos))
}

// ---- the spinning ball's physics (pure) ------------------------------------------

/// The ball in flight: where, how fast, its spin (rad/s), all in the room.
#[derive(Clone, Copy, Default, Debug)]
struct Flight {
    pos: P3,
    vel: P3,
    spin: P3,
}

impl Flight {
    /// One step `h` s on: gravity, the spin's Magnus pull, the spin's decay.
    fn step(&mut self, h: f32) {
        let a = self.spin.cross(self.vel) * MAGNUS;
        self.vel = self.vel
            + P3 {
                u: a.u,
                d: a.d,
                h: a.h - G,
            } * h;
        self.pos = self.pos + self.vel * h;
        self.spin = self.spin * (1.0 - SPIN_DECAY * h);
    }
}

/// Off the table: the bounce, and the felt gripping the ball's bottom.
/// The slip there (the ball's path plus its spin's surface speed) is
/// rubbed out up to the friction's reach, kicking topspin on, checking
/// backspin, kicking a corkscrew sideways, and the rub turns the spin
/// towards rolling. Topspin skids low, backspin sits up.
fn bounce(v: P3, w: P3) -> (P3, P3) {
    let vn = (-v.h).max(0.0);
    let flat = (v.u * v.u + v.d * v.d).sqrt().max(1e-3);
    // Spin about the path's crosswise axis: + topspin.
    let top = -(w.u * v.d - w.d * v.u) / flat;
    let e = BOUNCE * (1.0 - SKID * (top / SPIN_MAX).clamp(-1.0, 1.0));
    let slip = Vec2::new(v.u - w.d * BALL_R, v.d + w.u * BALL_R);
    let s = slip.length();
    let j = (TABLE_MU * (1.0 + e) * vn).min(KICK * s);
    let dv = if s > 1e-4 { -slip / s * j } else { Vec2::ZERO };
    let w2 = P3 {
        u: w.u + dv.y / (ALPHA * BALL_R),
        d: w.d - dv.x / (ALPHA * BALL_R),
        h: w.h,
    };
    (
        P3 {
            u: v.u + dv.x,
            d: v.d + dv.y,
            h: vn * e,
        },
        w2,
    )
}

/// The paddle meets the ball. `swing` is the paddle across the ball's back
/// (the hitter's screen, px/s: x right, y up); `w` the ball's spin in the
/// hitter's frame (P3 as u across to their right, d towards the net, h
/// up). The rubber grips: the slip between the paddle and the ball's
/// surface goes GRIP into spin (brushing up: topspin; down: backspin;
/// across: sidespin, bending the other way, like a curled kick). Returns
/// the spin it leaves with (same frame) and the throw (m/s, x right, y up)
/// the incoming spin gives a paddle that doesn't read it: a still block of
/// topspin goes up, of backspin down; brushing along with the ball's
/// surface (chopping a topspin, lifting a backspin) takes it out.
fn contact(swing: Vec2, w: P3) -> (P3, Vec2) {
    let pad = swing / REF * SPIN_GAIN;
    let surf = Vec2::new(w.h * BALL_R, -w.u * BALL_R);
    let slip = pad - surf;
    let side = GRIP * slip.x / BALL_R;
    let mut out = P3 {
        u: w.u - GRIP * slip.y / BALL_R,
        d: w.d - CORK * side,
        h: w.h + side,
    };
    let n = out.len();
    if n > SPIN_MAX {
        out = out * (SPIN_MAX / n);
    }
    let read = |p: f32, s: f32| {
        if p * s > 0.0 {
            p.abs().min(s.abs()) * s.signum()
        } else {
            0.0
        }
    };
    let throw = (Vec2::new(read(pad.x, surf.x), read(pad.y, surf.y)) - surf) * KICK;
    (out, throw)
}

/// Topspin (+) or backspin (-), and sidespin (+ bends left), of spin `w`
/// in a frame where the ball goes along +d.
fn top_side(w: P3) -> (f32, f32) {
    (-w.u, w.h)
}

/// The launch from `p` that lands on `target` `t` s later with spin `w`:
/// the plain throw, then flown forward with the spin and its aim moved by
/// the miss until it lands true. Returns it and its height over the net's
/// tape (m).
fn solve(p: P3, target: P3, t: f32, w: P3) -> (P3, f32) {
    let n = (t * 90.0).ceil().max(1.0) as usize;
    let h = t / n as f32;
    let mut aim = target;
    let mut out = (P3::default(), f32::MAX);
    for _ in 0..8 {
        let gap = aim - p;
        let v = P3 {
            u: gap.u / t,
            d: gap.d / t,
            h: (gap.h + 0.5 * G * t * t) / t,
        };
        let mut f = Flight {
            pos: p,
            vel: v,
            spin: w,
        };
        let mut over = f32::MAX;
        for _ in 0..n {
            let prev = f.pos;
            f.step(h);
            if (prev.d < 0.0) != (f.pos.d < 0.0) {
                over = f.pos.h - NET_H - BALL_R;
            }
        }
        out = (v, over);
        let miss = f.pos - target;
        if miss.len() < 0.002 {
            break;
        }
        aim = aim - miss;
    }
    out
}

/// A point in `side`'s own frame: across to their right, along from their
/// end (towards the net), up.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Local {
    lx: f32,
    ld: f32,
    h: f32,
}

fn local(side: usize, p: P3) -> Local {
    let s = dir(side);
    Local {
        lx: p.u * s,
        ld: p.d * s + HALF_LEN,
        h: p.h,
    }
}

fn world(side: usize, l: Local) -> P3 {
    let s = dir(side);
    P3 {
        u: l.lx * s,
        d: (l.ld - HALF_LEN) * s,
        h: l.h,
    }
}

/// Pixels per metre at `ld` from the near end.
fn scale_at(ld: f32) -> f32 {
    FOCAL / (ld + CAM_D).max(0.25)
}

/// A point in a view's frame on screen, from the middle of its half.
fn proj(lx: f32, ld: f32, h: f32) -> Vec2 {
    let k = scale_at(ld);
    Vec2::new(lx * k, HORIZON + (h - CAM_H) * k)
}

/// A point on screen as the point on the paddles' plane that shows there,
/// in a view centred at `cx` and scaled by `zoom`.
fn to_plane(cx: f32, zoom: f32, q: Vec2) -> Local {
    Local {
        lx: (q.x - cx) / (REF * zoom),
        ld: HIT_LD,
        h: CAM_H + (q.y / zoom - HORIZON) / REF,
    }
}

/// The point on the paddles' plane that shows where `l` shows.
fn on_plane(l: Local) -> Local {
    let r = scale_at(l.ld) / REF;
    Local {
        lx: l.lx * r,
        ld: HIT_LD,
        h: CAM_H + (l.h - CAM_H) * r,
    }
}

// ---- scoring -----------------------------------------------------------------

/// A match: `to` shared rallies. (Each side's `points` only keep the serve
/// changing every two rallies; nobody wins. `winner`, `deuce` and
/// `game_point` are from the old versus rules and decide nothing shown.)
#[derive(Clone, Debug, PartialEq)]
pub struct Match {
    pub to: u32,
    pub points: [u32; 2],
    /// Who served first.
    pub first: usize,
}

impl Match {
    pub fn new(to: u32, first: usize) -> Match {
        Match {
            to,
            points: [0, 0],
            first,
        }
    }

    /// Who serves now: two serves each, then (both at game point or past:
    /// deuce) one each.
    pub fn server(&self) -> usize {
        let [a, b] = self.points;
        let d = self.to - 1;
        if a >= d && b >= d {
            let n = a + b - 2 * d;
            (self.first + d as usize + n as usize) % 2
        } else {
            (self.first + ((a + b) / 2) as usize) % 2
        }
    }

    pub fn point(&mut self, side: usize) {
        if self.winner().is_none() {
            self.points[side] += 1;
        }
    }

    pub fn winner(&self) -> Option<usize> {
        (0..2).find(|&s| self.points[s] >= self.to && self.points[s] >= self.points[1 - s] + 2)
    }

    /// Level at game point or past it.
    /// Points (rallies) played so far.
    pub fn played(&self) -> u32 {
        self.points[0] + self.points[1]
    }

    /// The match is over: `to` rallies played (kept together: nobody wins
    /// it; the serve still changes every two).
    pub fn over(&self) -> bool {
        self.played() >= self.to
    }

    #[allow(dead_code)]
    pub fn deuce(&self) -> bool {
        let [a, b] = self.points;
        a == b && a >= self.to - 1
    }

    /// The side one point from the match.
    #[allow(dead_code)]
    pub fn game_point(&self) -> Option<usize> {
        if self.winner().is_some() {
            return None;
        }
        (0..2).find(|&s| {
            let mut m = self.clone();
            m.points[s] += 1;
            m.winner() == Some(s)
        })
    }
}

// ---- art -----------------------------------------------------------------------

/// Two hands meeting in a handshake, in the players' colours.
fn handshake() -> Shape {
    let mut s = Shape::new();
    s.glow(
        Vec2::ZERO,
        Vec2::new(260.0, 160.0),
        rgba(255, 220, 120, 0.5),
        rgba(255, 220, 120, 0.0),
    );
    for (side, c) in [(-1.0f32, PLAYER_COLORS[0]), (1.0, PLAYER_COLORS[1])] {
        let col = mix(c, Color::WHITE, 0.25);
        tube(
            &mut s,
            &[Vec2::new(side * 220.0, -60.0), Vec2::new(side * 40.0, 0.0)],
            6,
            |_| 56.0,
            |_, k| cyl(col, k * side, 0.2),
        );
        s.ellipse(
            Vec2::new(side * 14.0, 4.0),
            Vec2::new(46.0, 34.0),
            shade(col, 1.05),
        );
    }
    for (k, a) in [0.5f32, 1.2, 1.9, 2.6].into_iter().enumerate() {
        star(
            &mut s,
            Vec2::from_angle(a) * (110.0 + 20.0 * k as f32),
            18.0,
            gold(),
        );
    }
    s
}

// ---- the game ------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    /// Off stage (the Play Card is up).
    Parked,
    /// A new match laid out (after the core's count-in: the Play Card): the
    /// first serve on the next frame.
    Begin,
    /// The server holds the ball.
    Serve,
    Rally,
    /// A point's call, before the next serve.
    Point,
    Results,
}

#[derive(Clone, Default)]
struct Hand {
    pos: Option<Vec2>,
    vel: Vec2,
    /// The forearm (elbow to wrist) last seen, on screen.
    arm: Vec2,
    /// The forearm's angle (rad, elbow to wrist), lightly smoothed.
    angle: f32,
    /// The paddle's blade centre on screen, held in this hand.
    head: Option<Vec2>,
    /// The paddle's head on screen lately: (time, where).
    trail: Vec<(f32, Vec2)>,
}

impl Hand {
    /// The paddle's head's swing over the last SWING_WINDOW (px/s): its
    /// path's average, so a frame's jitter or a repeated camera frame
    /// doesn't make it; this frame's if it hasn't been seen that long.
    fn swing(&self) -> Vec2 {
        trail_swing(&self.trail).unwrap_or(self.vel)
    }
}

/// The average velocity over a trail's last SWING_WINDOW.
fn trail_swing(trail: &[(f32, Vec2)]) -> Option<Vec2> {
    let &(t1, p1) = trail.last()?;
    let &(t0, p0) = trail.iter().find(|(t, _)| t1 - t <= SWING_WINDOW + 1e-4)?;
    (t1 - t0 >= 0.03).then(|| (p1 - p0) / (t1 - t0))
}

/// How fast a trail (the paddle's blade on screen) went at `at` (where it
/// met the ball) over its last SWING_LOOK: its run towards there, in torso
/// lengths a second. A blade already sitting on the ball reads nothing.
fn swing_at(trail: &[(f32, Vec2)], at: Vec2, torso: f32) -> f32 {
    let Some(&(t1, p1)) = trail.last() else {
        return 0.0;
    };
    let Some(&(t0, p0)) = trail.iter().find(|(t, _)| t1 - t <= SWING_LOOK + 1e-4) else {
        return 0.0;
    };
    let to = at - p0;
    if t1 - t0 < 0.05 || to.length() < 1.0 {
        return 0.0;
    }
    (p1 - p0).dot(to / to.length()).max(0.0) / (t1 - t0) / torso.max(40.0)
}

/// The angle `a` moved towards `b` by `k` of the way, the short way round.
fn turn_towards(a: f32, b: f32, k: f32) -> f32 {
    let d = (b - a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    a + d * k
}

/// Follows a person's hands on their screen: each wrist, its speed, the
/// forearm and its angle (lightly smoothed), and where the paddle's blade
/// would be in that hand (on past the wrist along the forearm, the last
/// forearm seen if the elbow's lost), with its trail, so the forearm's
/// turn adds to the swing. The hands are their left and right as the grip
/// follows them (grip.rs), whatever the camera's labels say this frame
/// (each with its wrist's elbow).
fn track_hands(p: &mut Paddle, body: &dadtainment_sdk::Body, time: f32, dt: f32, zoom: f32) {
    let labels = p.grip.update(body, time, dt);
    let arms = [
        (landmark::LEFT_WRIST, landmark::LEFT_ELBOW),
        (landmark::RIGHT_WRIST, landmark::RIGHT_ELBOW),
    ];
    for k in 0..2 {
        let (wrist, elbow) = arms[labels[k]];
        let (wrist, elbow) = (body.joint(wrist), body.joint(elbow));
        let h = &mut p.hands[k];
        match (wrist, h.pos) {
            (Some(now), Some(prev)) => {
                h.vel = h.vel * 0.45 + (now - prev) / dt * 0.55;
                h.pos = Some(now);
            }
            (now, _) => {
                h.pos = now;
                h.vel = Vec2::ZERO;
            }
        }
        let Some(w) = h.pos else {
            h.head = None;
            h.trail.clear();
            continue;
        };
        let fresh = h.head.is_none();
        if let Some(e) = elbow {
            h.arm = w - e;
        }
        if h.arm.length() > 1.0 {
            let want = h.arm.y.atan2(h.arm.x);
            h.angle = if fresh {
                want
            } else {
                turn_towards(h.angle, want, (dt * ARM_FOLLOW).min(1.0))
            };
        } else if fresh {
            h.angle = std::f32::consts::FRAC_PI_2;
        }
        let head = w + Vec2::from_angle(h.angle) * BLADE_PX * zoom;
        h.head = Some(head);
        h.trail.push((time, head));
        h.trail.retain(|(t, _)| time - *t <= 0.3);
    }
}

struct Paddle {
    /// On its owner's paddles' plane.
    pos: P3,
    /// The swing, on its owner's screen (px/s).
    vel: Vec2,
    /// Which hand holds it (0 left, 1 right), as the grip keeps it.
    hand: usize,
    hands: [Hand; 2],
    grip: Grip,
    /// How long its player's paddle hand has been still (s), and when they
    /// were last nudged.
    idle: f32,
    nudged: f32,
    /// Where its player stands, across their end (their frame, m).
    body: f32,
    /// A bot (or the computer player) reaches the next ball.
    reach: bool,
    /// Its turn on its owner's screen (rad; 0 is handle down), and turned
    /// over (a backhand: the hand across the body).
    turn: f32,
    flip: bool,
}

impl Paddle {
    fn new(side: usize) -> Paddle {
        Paddle {
            pos: world(
                side,
                Local {
                    lx: 0.2,
                    ld: HIT_LD,
                    h: 0.35,
                },
            ),
            vel: Vec2::ZERO,
            hand: 1,
            hands: [Hand::default(), Hand::default()],
            grip: Grip::default(),
            idle: 0.0,
            nudged: 0.0,
            body: 0.0,
            reach: true,
            turn: 0.0,
            flip: false,
        }
    }

    /// Someone else plays this side now: their hands start afresh.
    fn forget(&mut self) {
        self.grip.reset();
        self.hands = [Hand::default(), Hand::default()];
        self.hand = self.grip.hand;
        self.idle = 0.0;
    }

    /// The paddle is being swung at `at` (on its player's screen, where it
    /// meets the ball), in its player's own measure.
    fn swinging_at(&self, at: Vec2) -> bool {
        swing_at(&self.hands[self.hand].trail, at, self.grip.torso) >= RETURN_SWING
    }
}

#[derive(Clone, Copy)]
struct Ball {
    pos: P3,
    vel: P3,
    /// Its spin (rad/s, about the room's axes).
    spin: P3,
    hitter: Option<usize>,
    bounced: [u8; 2],
}

impl Ball {
    fn new(pos: P3) -> Ball {
        Ball {
            pos,
            vel: P3::default(),
            spin: P3::default(),
            hitter: None,
            bounced: [0; 2],
        }
    }
}

/// A return being struck: kept for the follow-through, which can still
/// put more on it (the same aim, the same luck).
#[derive(Clone, Copy)]
struct Shot {
    side: usize,
    swing: Vec2,
    /// The ball's spin as it met the paddle, in the hitter's frame.
    spin_in: P3,
    luck: [f32; 3],
    /// The follow-through left (s).
    left: f32,
    /// Where it met the ball (the hitter's screen), and whether it was only
    /// a block (a still paddle: a swing in the moments after still makes
    /// it a return).
    at: Vec2,
    blocked: bool,
}

pub struct Pong {
    state: State,
    clock: f32,
    pub to: u32,
    m: Match,
    /// One person against the computer: their side's view fills the
    /// screen (None: split, a half each).
    solo: Option<usize>,
    /// The views' scale on screen (SOLO_ZOOM alone, else 1).
    zoom: f32,
    /// A view's width each way from its middle, before the zoom.
    half: f32,
    /// The table's moving parts in 3D (table3d.rs), and their materials.
    table: Table3d,
    mats: Mats,
    /// The line between the halves (split screen).
    divider: Node,
    /// Each half's camera across (follows its player, smoothed).
    follow_cam: [f32; 2],
    /// Drawn (not parked).
    on: bool,
    /// When someone was last on each side.
    seen: [f32; 2],
    paddles: [Paddle; 2],
    /// Where an autoplay bot's hand goes to hold its paddle, by side.
    grips: [Node; 2],
    ball: Ball,
    shot: Option<Shot>,
    /// The ball in play was only blocked, by this side (a still paddle).
    blocked: Option<usize>,
    /// Who was on each side last frame.
    present: [bool; 2],
    /// When a spin was last called out, and the rally's heaviest spin.
    spin_said: f32,
    rally_spin: f32,

    rally: u32,
    longest: u32,
    serve_wait: f32,
    seed: u32,
    hud: Vec<Node>,
    /// The shared rally count in its pill, the match's rally under it, and
    /// each player's colour chip (the bottom corners).
    rally_label: Node,
    point_label: Node,
    chips: [Node; 2],
    screen: Vec<Node>,
    bobs: Vec<Bob>,
    pops: Pops,
    shake_mesh: MeshId,
}

impl Pong {
    pub fn new(ctx: &mut Ctx, world: &World) -> Pong {
        let half = ctx.field().x / 4.0;
        let grips = [0usize, 1].map(|_| ctx.spawn_empty(None, Tf::at(0.0, -2000.0, 0.0)));
        let paddles = [0usize, 1].map(Paddle::new);
        let table = Table3d::new(ctx, world);
        // The line between the halves.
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
        // The shared rally count: a dark pill with a gold edge, top middle.
        let mut pill = Shape::new();
        pill.rounded_rect(
            Vec2::ZERO,
            Vec2::new(372.0, 92.0),
            46.0,
            gold(),
            shade(gold(), 0.8),
        );
        pill.rounded_rect(
            Vec2::ZERO,
            Vec2::new(360.0, 80.0),
            40.0,
            rgba(0, 0, 0, 0.72),
            rgba(0, 0, 0, 0.72),
        );
        let pill = ctx.mesh(&pill, false);
        let board = ctx.spawn_mesh(pill, None, Tf::at(0.0, 470.0, z::HUD));
        let mut hud = vec![board];
        let rally_label = ctx.spawn_text("", 46.0, gold(), 5.0, Some(board), Tf::at(0.0, 2.0, 0.5));
        let point_label = ctx.spawn_text("", 28.0, cream(), 4.0, None, Tf::at(0.0, 400.0, z::HUD));
        hud.push(point_label);
        // Each player's chip: their colour and name, bottom corner of their
        // half (no number).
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
            let x = if side == 0 {
                -960.0 + 145.0
            } else {
                960.0 - 145.0
            };
            let n = ctx.spawn_mesh(chip, None, Tf::at(x, -490.0, z::HUD));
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
        let shake_mesh = ctx.mesh(&handshake(), false);
        let mut p = Pong {
            state: State::Begin,
            clock: 0.0,
            to: 11,
            m: Match::new(11, 0),
            solo: None,
            zoom: 1.0,
            half,
            table,
            mats: world.mats,
            divider,
            follow_cam: [0.0; 2],
            on: false,
            seen: [-100.0; 2],
            paddles,
            grips,
            ball: Ball::new(P3::default()),
            shot: None,
            blocked: None,
            present: [false; 2],
            spin_said: -100.0,
            rally_spin: 0.0,

            rally: 0,
            longest: 0,
            serve_wait: 0.0,
            seed: 0x51ed_270b,
            hud,
            rally_label,
            point_label,
            chips,
            screen: Vec::new(),
            bobs: Vec::new(),
            pops: Pops::default(),
            shake_mesh,
        };
        p.go(ctx, State::Parked);
        p
    }

    /// Two players, a half each: the room is drawn twice.
    pub fn split(&self) -> bool {
        self.on && self.solo.is_none()
    }

    /// From the Play Card (after the core's count-in): a match to `to`.
    pub fn start(&mut self, ctx: &mut Ctx, to: u32) {
        self.to = to;
        self.go(ctx, State::Begin);
    }

    fn rand(&mut self) -> f32 {
        crate::rand(&mut self.seed)
    }

    /// The middle of `side`'s view on screen: its half, or the middle when
    /// one view fills the screen.
    fn cx(&self, side: usize) -> f32 {
        match (self.solo, side) {
            (Some(_), _) => 0.0,
            (None, 0) => -self.half,
            _ => self.half,
        }
    }

    /// Where `p` shows in `view`, and how big (1 on the paddles' plane in
    /// a half); None behind the camera or out of the view.
    fn screen(&self, view: usize, p: P3) -> Option<(Vec2, f32)> {
        let l = local(view, p);
        if l.ld + CAM_D < 0.5 {
            return None;
        }
        let at = proj(l.lx, l.ld, l.h);
        if at.x.abs() > self.half + 20.0 {
            return None;
        }
        Some((
            at * self.zoom + Vec2::new(self.cx(view), 0.0),
            scale_at(l.ld) / REF * self.zoom,
        ))
    }

    /// Who's here (seen on their side lately).
    fn note_players(&mut self, ctx: &Ctx) {
        for side in 0..2 {
            if ctx.player(side).is_some() {
                self.seen[side] = ctx.time();
            }
        }
    }

    /// Players coming and going, this frame (PLATFORM.md, "Players joining
    /// and leaving"): a seat the core gives up counts as empty at once (no
    /// waiting out PRESENT_SECS); a side with a new player starts its hands
    /// afresh (a moment out of view doesn't). Returns the sides someone
    /// came to.
    fn players(&mut self, ctx: &Ctx) -> [bool; 2] {
        self.note_players(ctx);
        let mut came = [false; 2];
        for side in 0..2 {
            let now = ctx.player(side).is_some();
            if now && !self.present[side] {
                came[side] = true;
                self.paddles[side].forget();
                self.present[side] = true;
            } else if !now && ctx.players_changed() {
                self.seen[side] = -100.0;
                if std::mem::take(&mut self.present[side]) {
                    self.paddles[side].forget();
                }
            }
        }
        came
    }

    /// The layout for who's here: one person against the computer gets
    /// the whole screen; two (or nobody) a half each.
    fn wanted_layout(&self, ctx: &Ctx) -> Option<usize> {
        let here = self.seen.map(|t| ctx.time() - t < PRESENT_SECS);
        match here {
            [true, false] => Some(0),
            [false, true] => Some(1),
            _ => None,
        }
    }

    /// Lays the screen out for who's here (true if it changed).
    fn choose_layout(&mut self, ctx: &mut Ctx) -> bool {
        self.note_players(ctx);
        let solo = self.wanted_layout(ctx);
        if solo == self.solo {
            return false;
        }
        match solo {
            Some(s) => ctx.log(&format!(
                "pingpong: full screen for P{} (against the computer)",
                s + 1
            )),
            None => ctx.log("pingpong: split screen"),
        }
        self.solo = solo;
        let field = ctx.field().x;
        (self.zoom, self.half) = if solo.is_some() {
            (SOLO_ZOOM, field * 0.5 / SOLO_ZOOM)
        } else {
            (1.0, field / 4.0)
        };
        // The hands' screen means somewhere else now.
        for p in &mut self.paddles {
            for h in &mut p.hands {
                h.trail.clear();
            }
        }
        self.show_layout(ctx);
        true
    }

    /// Shows the moving parts and the halves' furniture for the layout.
    fn show_layout(&mut self, ctx: &mut Ctx) {
        let on = self.on;
        self.table.show(ctx, on);
        ctx.set_visible(self.divider, on && self.solo.is_none());
        for side in 0..2 {
            ctx.set_visible(self.chips[side], on && self.solo.is_none_or(|s| s == side));
            let x = if self.solo.is_some() {
                -960.0 + 145.0
            } else if side == 0 {
                -960.0 + 145.0
            } else {
                960.0 - 145.0
            };
            ctx.set_transform(self.chips[side], Tf::at(x, -490.0, z::HUD));
        }
    }

    fn label(&mut self, ctx: &mut Ctx, text: &str, size: f32, color: Color, pos: Vec2) -> Node {
        let n = ctx.spawn_text(text, size, color, 5.0, None, Tf::at_v(pos, z::HUD));
        self.screen.push(n);
        n
    }

    fn show_all(&mut self, ctx: &mut Ctx, on: bool) {
        self.on = on;
        for &n in &self.hud {
            ctx.set_visible(n, on);
        }
        self.show_layout(ctx);
    }

    fn go(&mut self, ctx: &mut Ctx, next: State) {
        for n in self.screen.drain(..) {
            ctx.despawn(n);
        }
        self.bobs.clear();
        self.pops.clear(ctx);
        self.state = next;
        self.clock = 0.0;
        // A game for two: Red and Blue play (the core's seat limit).
        ctx.seat_limit(if next == State::Parked { 0 } else { 2 });
        match next {
            State::Parked => {
                self.show_all(ctx, false);
                for slot in 0..2 {
                    Table3d::release(ctx, slot);
                }
            }
            State::Begin => {
                self.show_all(ctx, true);
                self.choose_layout(ctx);
                ctx.seats(op::SEATS_ROUND);
                ctx.avatar_fade(false);
                // Each player stands at their end, seen from behind.
                ctx.avatar_view(true);
                // A new match: each paddle goes to the hand that swings
                // first.
                for p in &mut self.paddles {
                    p.grip.reopen();
                    p.idle = 0.0;
                }
                let first = if self.rand() < 0.5 { 0 } else { 1 };
                self.m = Match::new(self.to, first);
                self.rally = 0;
                self.longest = 0;
                self.refresh_score(ctx);
                ctx.set_text(self.rally_label, &format!("{} RALLIES", self.to));
                self.hide_ball(ctx);
                // (No count-in of its own: the core's ran on the card, with
                // the start line.)
            }
            State::Serve => {
                // Between points: someone joined or left, a new layout.
                self.choose_layout(ctx);
                self.serve_wait = if ctx.autoplay() || self.bot(ctx, self.m.server()) {
                    0.8 + 0.8 * self.rand()
                } else {
                    SERVE_AUTO_SECS
                };
                self.ball = Ball::new(self.serve_spot());
                self.shot = None;
                self.blocked = None;
                self.rally_spin = 0.0;

                self.rally = 0;
                let s = self.m.server();
                let line = if self.m.played() + 1 == self.to {
                    "Last rally!".to_string()
                } else {
                    String::new()
                };
                if !line.is_empty() {
                    self.say(ctx, &line, gold(), 72.0, Vec2::new(0.0, 250.0), 1.6);
                }
                // Over the server's view (if it's on screen).
                if self.solo.is_none_or(|v| v == s) {
                    let x = self.cx(s);
                    self.label(
                        ctx,
                        "Your serve - swing at the ball!",
                        36.0,
                        player_light(s),
                        Vec2::new(x, 340.0),
                    );
                }
            }
            State::Rally => {}
            State::Point => {}
            State::Results => self.enter_results(ctx),
        }
    }

    /// A call: placed as given split screen; alone, moved to the left side
    /// of the picture (the computer player stands in its middle).
    fn say(&mut self, ctx: &mut Ctx, text: &str, color: Color, size: f32, at: Vec2, life: f32) {
        let at = if self.solo.is_some() {
            Vec2::new(at.x - 470.0, at.y - 60.0)
        } else {
            at
        };
        self.pops.say(ctx, text, color, size, at, life);
    }

    fn hide_ball(&mut self, ctx: &mut Ctx) {
        self.table.ball(ctx, None);
    }

    /// Which rally of the match this is (no points per player: the
    /// rally is shared).
    fn refresh_score(&mut self, ctx: &mut Ctx) {
        let k = (self.m.played() + 1).min(self.to);
        ctx.set_text(self.point_label, &format!("Rally {k} of {}", self.to));
    }

    /// The computer plays this side: autoplay, or nobody's there.
    fn bot(&self, ctx: &Ctx, side: usize) -> bool {
        ctx.autoplay() || ctx.player(side).is_none()
    }

    /// The server tosses the ball up just in front of them.
    fn serve_spot(&self) -> P3 {
        let s = self.m.server();
        world(
            s,
            Local {
                lx: 0.1,
                ld: HIT_LD + 0.12,
                h: 0.45,
            },
        )
    }

    // ---- paddles ---------------------------------------------------------------

    /// Each side's paddle: in its person's hand, turned with their forearm
    /// (`track_hands`), or the computer's.
    fn move_paddles(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt().max(1e-3);
        let ball = self.ball;
        let live = matches!(self.state, State::Rally | State::Serve);
        let theirs: [bool; 2] = std::array::from_fn(|side| match self.state {
            State::Serve => self.m.server() == side,
            State::Rally => ball.hitter == Some(1 - side),
            _ => false,
        });
        let zoom = self.zoom;
        for side in 0..2 {
            let bot = self.bot(ctx, side);
            let cx = self.cx(side);
            let plane = move |q: Vec2| to_plane(cx, zoom, q);
            let lim = self.half / REF - 0.08;
            let body = ctx.player(side);
            // Where they stand, across their end.
            let mid = body.as_ref().and_then(|b| {
                Some((b.joint(landmark::LEFT_SHOULDER)? + b.joint(landmark::RIGHT_SHOULDER)?) * 0.5)
            });
            let stand = mid.map(|m| plane(m).lx.clamp(-lim, lim));
            let p = &mut self.paddles[side];
            let before = local(side, p.pos);
            if let Some(body) = &body {
                track_hands(p, body, ctx.time(), dt, zoom);
            }
            if let Some(x) = stand {
                p.body += (x - p.body) * (dt * 6.0).min(1.0);
            }
            if bot {
                // Home at its end (by its body's right hand, for an autoplay
                // bot standing there); to where the ball will show when it
                // comes.
                let home_lx = stand.map_or(0.2, |x| (x + 0.3).clamp(-lim, lim));
                let home = Local {
                    lx: home_lx,
                    ld: HIT_LD,
                    h: 0.35 + 0.03 * (ctx.time() * 1.7 + side as f32).sin(),
                };
                let coming =
                    live && ball.hitter.is_some_and(|h| h != side) && side_of(ball.pos.d) == side;
                let b = local(side, ball.pos + ball.vel * 0.05);
                // One it won't reach: a lunge that ends low, clear of the ball.
                let target = if coming && !p.reach {
                    Local {
                        lx: -b.lx.signum() * 0.55,
                        ld: HIT_LD,
                        h: -0.2,
                    }
                } else if coming {
                    on_plane(b)
                } else {
                    home
                };
                let step = Vec2::new(target.lx - before.lx, target.h - before.h)
                    .clamp_length_max(5.0 * dt);
                let now = Local {
                    lx: before.lx + step.x,
                    ld: HIT_LD,
                    h: before.h + step.y,
                };
                p.pos = world(side, now);
                p.vel = step * REF / dt;
                if stand.is_none() {
                    p.body += (now.lx * 0.6 - p.body) * (dt * 4.0).min(1.0);
                }
                // An autoplay bot's body holds it in its right hand (the
                // grip below); the computer's tilts with its swing.
                p.hand = 1;
                let held = &p.hands[1];
                if body.is_some() && held.head.is_some() {
                    p.turn = held.angle - std::f32::consts::FRAC_PI_2;
                } else {
                    p.turn = (p.vel.x * -0.00012).clamp(-0.35, 0.35) - 0.2;
                    p.flip = false;
                }
            } else if body.is_some() {
                // The paddle stays in the hand the grip keeps it in (never
                // just whichever is nearer the ball).
                p.hand = p.grip.hand;
                // Standing still while it was theirs to play (their serve,
                // a ball coming to them): how long, in all.
                if p.grip.speed(p.hand) >= grip::SWINGING {
                    p.idle = 0.0;
                } else if theirs[side] {
                    p.idle += dt;
                }
                // The blade where it is in the hand, the handle along the
                // forearm; turned over for a backhand.
                let held = &p.hands[p.hand];
                if let Some(q) = held.head {
                    let l = plane(q);
                    p.pos = world(
                        side,
                        Local {
                            lx: l.lx.clamp(-lim, lim),
                            ld: HIT_LD,
                            h: l.h.clamp(-0.7, 1.8),
                        },
                    );
                    p.turn = held.angle - std::f32::consts::FRAC_PI_2;
                }
                p.vel = held.vel;
            }
            // Turned over for a backhand: the hand across the body.
            if let (Some(w), Some(m)) = (p.hands[p.hand].pos.filter(|_| body.is_some()), mid) {
                let across = (w.x - m.x) * if p.hand == 1 { 1.0 } else { -1.0 };
                if across < -BACKHAND_PX * zoom {
                    p.flip = true;
                } else if across > BACKHAND_PX * zoom {
                    p.flip = false;
                }
            }
        }
        // Autoplay: each bot's hand goes to its paddle's handle, so the
        // paddle is in its avatar's hand.
        if ctx.autoplay() {
            for side in 0..2 {
                let p = &self.paddles[side];
                let grip = self
                    .screen(side, p.pos)
                    .filter(|_| ctx.player(side).is_some() && self.solo.is_none_or(|v| v == side));
                let at = grip.map_or(Vec2::new(0.0, -2000.0), |(at, _)| {
                    at - Vec2::from_angle(p.turn + std::f32::consts::FRAC_PI_2) * BLADE_PX * zoom
                });
                ctx.set_transform(self.grips[side], Tf::at_v(at, 0.0));
                if grip.is_some() {
                    ctx.bot_reach(self.grips[side], true, ctx.time() + 0.1);
                }
            }
        }
    }

    /// `side`'s paddle meets the ball swung with `swing` (their screen).
    /// A person's swing keeps counting through the follow-through.
    fn hit(&mut self, ctx: &mut Ctx, side: usize, swing: Vec2) {
        let o = 1 - side;
        let luck = [self.rand() - 0.5, self.rand() - 0.5, self.rand() - 0.5];
        let left = if self.bot(ctx, side) {
            0.0
        } else {
            FOLLOW_SECS
        };
        let at = self
            .screen(side, self.ball.pos)
            .map_or(Vec2::ZERO, |(at, _)| at);
        // A block turned into a return by the swing after it: the spin it
        // met the paddle with.
        let spin_in = match self.shot {
            Some(s) if s.blocked && s.side == side => s.spin_in,
            _ => turn(side, self.ball.spin),
        };
        let shot = Shot {
            side,
            swing,
            spin_in,
            luck,
            left,
            at,
            blocked: false,
        };
        self.blocked = None;
        self.launch(&shot);
        self.shot = Some(shot);
        self.ball.hitter = Some(side);
        self.ball.bounced = [0; 2];
        self.rally += 1;
        self.longest = self.longest.max(self.rally);
        let reach = self.rand() < BOT_REACH;
        self.paddles[o].reach = reach;
        let loud = (0.35 + swing.length().min(3000.0) / 4000.0).min(0.7);
        ctx.sound("paddle.wav", loud);
        // This rally's hits ("Rally k of N" under the board is the match's
        // count of rallies: a different word, so the two never mix up).
        ctx.set_text(self.rally_label, &format!("HITS {}", self.rally));
        if self.rally == 8 {
            self.pops.speak(
                ctx,
                "What a rally! Keep it going!",
                dadtainment_sdk::Voice::Bright,
            );
        }
        if self.rally > 0 && self.rally % 8 == 0 {
            self.say(
                ctx,
                &format!("{} in a row!", self.rally),
                gold(),
                70.0,
                Vec2::new(0.0, 250.0),
                1.2,
            );
            ctx.sound("core:combo", 0.35);
        }
    }

    /// `side`'s paddle meets the ball held still: a block. The ball pops up
    /// gently and drops on their own side (ending the point, kindly), the
    /// life gone out of it; a swing in the next BLOCK_GRACE still makes it
    /// a return.
    fn block(&mut self, ctx: &mut Ctx, side: usize, at: Vec2) {
        let from = local(side, self.ball.pos);
        let lx = (from.lx * 0.5).clamp(-(HALF_W - 0.15), HALF_W - 0.15);
        let ld = (from.ld + 0.35).clamp(0.25, 0.9);
        let target = world(side, Local { lx, ld, h: BALL_R });
        let spin = self.ball.spin * BLOCK_SPIN;
        let spin_in = turn(side, self.ball.spin);
        let (v, _) = solve(self.ball.pos, target, BLOCK_SECS, spin);
        self.ball.vel = v;
        self.ball.spin = spin;
        self.ball.hitter = Some(side);
        self.ball.bounced = [0; 2];
        self.shot = Some(Shot {
            side,
            swing: Vec2::ZERO,
            spin_in,
            luck: [0.0; 3],
            left: BLOCK_GRACE,
            at,
            blocked: true,
        });
        self.blocked = Some(side);
        ctx.sound("paddle.wav", 0.2);
        ctx.log(&format!("pingpong: P{} blocked it (no swing)", side + 1));
    }

    /// Sends the ball off `shot`'s paddle from where it is now. The swing
    /// sets the spin (`contact`) and the pace; the aim is over the net onto
    /// the other half, where the swing sends it and partly towards the
    /// other player, moved by any throw from spin the swing didn't read;
    /// the launch allows for the spin's bend (`solve`), so the ball curves
    /// and dips in flight and still lands there.
    fn launch(&mut self, shot: &Shot) {
        let (side, swing) = (shot.side, shot.swing);
        let o = 1 - side;
        let p = self.ball.pos;
        let from = local(side, p);
        let (spin, throw) = contact(swing, shot.spin_in);
        let pace = swing.length().min(3000.0);
        let [l0, l1, l2] = shot.luck;
        // Across: where the swing sends it, drawn towards the other player
        // (whose right is our left), thrown by a misread sidespin.
        let push = (swing.x / 2500.0).clamp(-0.5, 0.5);
        let aim = from.lx * 0.4 + push + l0 * 0.16;
        let toward = -self.paddles[o].body;
        let wide = HALF_W - 0.12 + (throw.x.abs() - KICK_FREE).max(0.0) * 0.5;
        let lx = (aim * 0.7 + toward * 0.3 + throw.x * 0.3).clamp(-wide, wide);
        // Along: deeper the faster, and a misread topspin carries it on (a
        // heavy one past the end), a backspin drops it short.
        let long = 0.9 + (throw.y - KICK_FREE).max(0.0) * 0.6;
        let deep = (0.4 + pace / 5000.0 + l1 * 0.1 + throw.y * 0.25).clamp(0.15, long);
        let ld = HALF_LEN + 0.12 + deep * (HALF_LEN - 0.25);
        let target = world(side, Local { lx, ld, h: BALL_R });
        let gap = target - p;
        // Its time over: quicker the faster; a chop is slower; a misread
        // topspin flies higher and longer, a backspin lower and flatter
        // (a heavy one can find the net).
        let chop = (-swing.y / 1500.0).clamp(0.0, 1.0);
        let mut t =
            (1.1 - pace * 0.00011 + chop * 0.1 + throw.y * 0.15 + l2 * 0.06).clamp(0.6, 1.4);
        t = t.max((gap.d * gap.d + gap.u * gap.u).sqrt() / MAX_V);
        let clear = 0.07 + throw.y.min(0.0) * 0.08;
        let w = turn(side, spin);
        let mut v = P3::default();
        for _ in 0..16 {
            let (launch, over) = solve(p, target, t, w);
            v = launch;
            if over > clear {
                break;
            }
            t += 0.05;
        }
        self.ball.vel = v;
        self.ball.spin = w;
    }

    /// A computer player's swing: a drive (topspin), a chop (backspin), a
    /// sweep (sidespin) or a soft block, and now and then it reads the
    /// incoming spin (chops a heavy topspin, lifts a heavy backspin).
    fn bot_swing(&mut self, spin_in: P3) -> Vec2 {
        let r = self.rand();
        let (a, b, c) = (self.rand() - 0.5, self.rand(), self.rand());
        let mut swing = if r < 0.3 {
            Vec2::new(a * 800.0, 900.0 + 700.0 * b)
        } else if r < 0.5 {
            Vec2::new(a * 600.0, -700.0 - 600.0 * b)
        } else if r < 0.7 {
            Vec2::new(a.signum() * (800.0 + 600.0 * b), -200.0 + 700.0 * c)
        } else {
            Vec2::new(a * 800.0, -150.0 + 500.0 * b)
        };
        let (top, _) = top_side(spin_in);
        // Incoming topspin is backspin about our way back (and the other
        // way round): brushing along with the ball's face reads it.
        if c < 0.5 && top.abs() > 0.4 * SPIN_MAX {
            swing.y = top.signum() * (600.0 + 600.0 * b);
        }
        swing
    }

    /// `side`'s paddle is within reach of the ball: a computer player
    /// returns it; a person returns it if they're swinging at it, else
    /// it's a block once the ball is right on the paddle (`square`) or
    /// about to go past it (a paddle waiting near the ball's way doesn't
    /// block it before they've had the chance to swing).
    fn meet(&mut self, ctx: &mut Ctx, side: usize, square: bool) {
        if self.bot(ctx, side) {
            let swing = self.swing_of(ctx, side);
            self.hit(ctx, side, swing);
            return;
        }
        let at = self
            .screen(side, self.ball.pos)
            .map_or(Vec2::ZERO, |(at, _)| at);
        if self.paddles[side].swinging_at(at) {
            let swing = self.swing_of(ctx, side);
            self.hit(ctx, side, swing);
        } else if square {
            self.block(ctx, side, at);
        }
    }

    fn swing_of(&mut self, ctx: &Ctx, side: usize) -> Vec2 {
        if self.bot(ctx, side) {
            let spin_in = turn(side, self.ball.spin);
            self.bot_swing(spin_in)
        } else {
            self.paddles[side].hands[self.paddles[side].hand].swing()
        }
    }

    /// The follow-through: a person's swing still quickening just after
    /// contact puts more on the ball (re-launched from where it is, same
    /// aim and luck); then a heavy spin gets a kind word.
    fn follow(&mut self, ctx: &mut Ctx, dt: f32) {
        let Some(mut shot) = self.shot else { return };
        if shot.blocked {
            // Held still at contact: a swing at it now still returns it.
            let side = shot.side;
            if self.ball.hitter == Some(side)
                && !self.bot(ctx, side)
                && self.paddles[side].swinging_at(shot.at)
            {
                let p = &self.paddles[side];
                let swing = p.hands[p.hand].swing();
                self.hit(ctx, side, swing);
                return;
            }
            shot.left -= dt;
            self.shot = (shot.left > 0.0).then_some(shot);
            return;
        }
        if shot.left > 0.0 {
            shot.left -= dt;
            let side = shot.side;
            let near = local(side, self.ball.pos).ld < HALF_LEN - 0.3;
            let now = self.paddles[side].hands[self.paddles[side].hand].swing();
            if near && self.ball.hitter == Some(side) && now.length() > shot.swing.length() * 1.1 {
                shot.swing = now;
                self.launch(&shot);
            }
            self.shot = Some(shot);
            if shot.left > 0.0 {
                return;
            }
        }
        self.shot = None;
        self.spin_call(ctx, shot.side);
    }

    /// Now and then, a kind word for a heavy spin.
    fn spin_call(&mut self, ctx: &mut Ctx, side: usize) {
        let w = turn(side, self.ball.spin);
        self.rally_spin = self.rally_spin.max(w.len());
        let (top, curve) = top_side(w);
        let line = if top > 0.6 * SPIN_MAX {
            "Big topspin!"
        } else if top < -0.6 * SPIN_MAX {
            "Super backspin!"
        } else if curve.abs() > 0.55 * SPIN_MAX {
            "Wicked curve!"
        } else {
            return;
        };
        if ctx.time() - self.spin_said < 6.0 {
            return;
        }
        self.spin_said = ctx.time();
        let x = self.cx(side);
        self.say(ctx, line, gold(), 50.0, Vec2::new(x, 150.0), 1.1);
    }

    /// The ball and `side`'s paddle are touching on `side`'s screen.
    fn touching(&self, side: usize) -> bool {
        self.gap(side).is_some_and(|g| g < HIT_R)
    }

    /// How far apart the ball and `side`'s paddle are on `side`'s screen.
    fn gap(&self, side: usize) -> Option<f32> {
        match (
            self.screen(side, self.ball.pos),
            self.screen(side, self.paddles[side].pos),
        ) {
            (Some((b, _)), Some((p, _))) => Some(b.distance(p)),
            _ => None,
        }
    }

    // ---- per frame -------------------------------------------------------------

    pub fn update(&mut self, ctx: &mut Ctx) {
        if self.state == State::Parked {
            return;
        }
        self.clock += ctx.dt();
        // (Back to the card, KEEP PLAYING and GO BACK are the Play Card's.)
        for b in &self.bobs {
            b.update(ctx);
        }
        self.pops.update(ctx);
        // Someone came or went: the layout for who's here, this frame
        // (between points as it is; a point being played is played again,
        // a let, so nobody waits for a rally to end to be seen).
        let came = self.players(ctx);
        if self.wanted_layout(ctx) != self.solo {
            match self.state {
                State::Begin | State::Point | State::Results => {
                    self.choose_layout(ctx);
                }
                State::Serve => self.go(ctx, State::Serve),
                State::Rally => {
                    ctx.log("pingpong: players changed mid-rally: a let");
                    self.go(ctx, State::Serve);
                    self.say(
                        ctx,
                        "Let's play that point again!",
                        cream(),
                        52.0,
                        Vec2::new(0.0, 160.0),
                        1.8,
                    );
                }
                State::Parked => {}
            }
        }
        let welcome: Vec<usize> = (0..2)
            .filter(|&s| came[s] && self.state != State::Results)
            .collect();
        for side in welcome {
            ctx.sound("core:join", 0.5);
            let x = self.cx(side);
            self.say(
                ctx,
                &format!("Welcome, {}!", player_name(side)),
                player_light(side),
                72.0,
                Vec2::new(x, 230.0),
                1.8,
            );
        }
        self.move_paddles(ctx);
        self.nudge(ctx);
        match self.state {
            State::Begin => self.go(ctx, State::Serve),
            State::Serve => self.serve(ctx),
            State::Rally => self.rally_step(ctx),
            State::Point => {
                if self.clock >= POINT_SECS {
                    let next = if self.m.over() {
                        State::Results
                    } else {
                        State::Serve
                    };
                    self.go(ctx, next);
                }
            }
            State::Results => {}
            State::Parked => {}
        }
        self.draw(ctx);
    }

    /// Someone in play standing still a while: a friendly word over their
    /// half (their blocks keep the game moving meanwhile, and the serve
    /// goes in by itself).
    fn nudge(&mut self, ctx: &mut Ctx) {
        if !matches!(self.state, State::Serve | State::Rally) {
            return;
        }
        for side in 0..2 {
            if self.bot(ctx, side) {
                continue;
            }
            let p = &mut self.paddles[side];
            if p.idle > NUDGE_SECS && ctx.time() - p.nudged > NUDGE_GAP {
                p.nudged = ctx.time();
                let x = self.cx(side);
                ctx.log(&format!(
                    "pingpong: P{} still for {:.0} s: a nudge",
                    side + 1,
                    self.paddles[side].idle
                ));
                self.say(
                    ctx,
                    &format!("Give it a swing, {}!", player_name(side)),
                    player_light(side),
                    54.0,
                    Vec2::new(x, 130.0),
                    2.2,
                );
            }
        }
    }

    fn serve(&mut self, ctx: &mut Ctx) {
        let s = self.m.server();
        // The ball bobs in the server's hand-toss.
        self.ball.pos = self.serve_spot()
            + P3 {
                u: 0.0,
                d: 0.0,
                h: 0.08 * (self.clock * 3.0).sin().abs(),
            };
        // A serve is a swing at the ball (or a big fling of the paddle); a
        // still hand waits for it to go in by itself.
        let at = self
            .screen(s, self.ball.pos)
            .map_or(Vec2::ZERO, |(at, _)| at);
        let pad = &self.paddles[s];
        let swung = self.touching(s) && pad.swinging_at(at);
        let flung = pad.grip.speed(pad.hand) > FLING;
        let human = !self.bot(ctx, s);
        let key = ctx.key_enter();
        if (human && (swung || flung)) || key || self.clock > self.serve_wait {
            for n in self.screen.drain(..) {
                ctx.despawn(n);
            }
            // The serve carries the serving swing's spin too; a computer
            // player mixes its serves up.
            let swing = if human && (swung || flung) {
                self.paddles[s].hands[self.paddles[s].hand].swing()
            } else if !human {
                self.bot_swing(P3::default())
            } else {
                Vec2::new(0.0, 500.0)
            };
            self.hit(ctx, s, swing);
            self.rally = 1;
            ctx.set_text(self.rally_label, "HITS 1");
            self.state = State::Rally;
            self.clock = 0.0;
        }
    }

    fn rally_step(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt().min(1.0 / 20.0);
        self.follow(ctx, ctx.dt());
        let steps = 3;
        for _ in 0..steps {
            let h = dt / steps as f32;
            let prev = self.ball.pos;
            let mut f = Flight {
                pos: self.ball.pos,
                vel: self.ball.vel,
                spin: self.ball.spin,
            };
            f.step(h);
            (self.ball.pos, self.ball.vel, self.ball.spin) = (f.pos, f.vel, f.spin);
            let b = self.ball;
            // The net.
            if (prev.d < 0.0) != (b.pos.d < 0.0)
                && b.pos.h < NET_H + BALL_R
                && b.pos.h > 0.0
                && b.pos.u.abs() < HALF_W + 0.15
            {
                self.ball.vel = P3 {
                    u: b.vel.u * 0.2,
                    d: -b.vel.d * 0.15,
                    h: b.vel.h.min(0.0) * 0.3,
                };
                self.ball.spin = b.spin * 0.4;
                self.ball.pos.d = prev.d;
                if let Some(h) = b.hitter {
                    ctx.sound("bounce.wav", 0.3);
                    self.award(ctx, 1 - h, "Into the net");
                    return;
                }
            }
            // The table.
            if b.pos.h - BALL_R <= 0.0
                && prev.h - BALL_R > 0.0
                && b.pos.d.abs() <= HALF_LEN
                && b.pos.u.abs() <= HALF_W
            {
                self.ball.pos.h = BALL_R;
                (self.ball.vel, self.ball.spin) = bounce(b.vel, b.spin);
                let s = side_of(b.pos.d);
                self.ball.bounced[s] += 1;
                ctx.sound("bounce.wav", 0.45);
                if let Some(h) = b.hitter {
                    if s == h {
                        self.award(ctx, 1 - h, "Short");
                        return;
                    }
                    if self.ball.bounced[s] >= 2 {
                        self.award(ctx, h, "");
                        return;
                    }
                }
            }
            // Gone past an end, out wide, or down to the floor.
            if b.pos.d.abs() > OUT_LEN || b.pos.u.abs() > 2.5 || b.pos.h < FLOOR_H + BALL_R {
                if let Some(h) = b.hitter {
                    if self.ball.bounced[1 - h] > 0 {
                        self.award(ctx, h, "");
                    } else {
                        self.award(ctx, 1 - h, "Long");
                    }
                }
                return;
            }
            // A paddle at the end the ball is coming to.
            let s = side_of(self.ball.pos.d);
            let l = local(s, self.ball.pos);
            let coming = self.ball.vel.d * dir(s) < 0.0;
            let in_reach = l.ld <= REACH_IN && l.ld >= REACH_OUT && l.h > -0.1;
            if coming && in_reach && self.ball.hitter != Some(s) {
                if let Some(gap) = self.gap(s).filter(|&g| g < HIT_R) {
                    let passing = l.ld <= HIT_LD + 0.05;
                    self.meet(ctx, s, gap < BLOCK_R || passing);
                }
            }
        }
    }

    /// A point to `side`.
    fn award(&mut self, ctx: &mut Ctx, side: usize, why: &str) {
        self.m.point(side);
        self.shot = None;
        let spin = self.rally_spin.max(self.ball.spin.len());
        ctx.log(&format!(
            "pingpong: point P{} ({}) {}-{} after {} hits at {:.1}s, heaviest spin {:.0} rad/s",
            side + 1,
            if why.is_empty() { "not reached" } else { why },
            self.m.points[0],
            self.m.points[1],
            self.rally,
            ctx.time(),
            spin
        ));
        self.state = State::Point;
        self.clock = 0.0;
        // One shared call (the rally is everyone's): how long it went.
        let call = match self.rally {
            0..=1 => "Here comes the next one!",
            2..=3 => "Nice rally!",
            _ => "",
        };
        if !call.is_empty() {
            self.say(
                ctx,
                call,
                cream(),
                64.0,
                Vec2::new(0.0, 250.0),
                POINT_SECS - 0.1,
            );
        }
        if !self.m.over() {
            self.refresh_score(ctx);
        }
        // A point from a block: how to keep it going next time.
        if let Some(b) = self
            .blocked
            .take()
            .filter(|&b| b != side && self.solo.is_none_or(|v| v == b))
        {
            let x = self.cx(b);
            self.say(
                ctx,
                "Swing to hit it back!",
                cream(),
                52.0,
                Vec2::new(x, 140.0),
                POINT_SECS - 0.1,
            );
        }
        if self.rally >= 4 {
            self.say(
                ctx,
                &format!("Great rally! {} hits", self.rally),
                gold(),
                56.0,
                Vec2::new(0.0, 160.0),
                POINT_SECS - 0.1,
            );
            ctx.sound("core:cheer", 0.25);
        } else {
            ctx.sound("core:pop2", 0.4);
        }
    }

    /// The table in 3D: the cameras (a half each, or one full screen),
    /// each paddle in its player's avatar's hand (the hand pinned to it)
    /// or the computer's, each player standing at their end where they
    /// stand, the ball and its shadow.
    fn draw(&mut self, ctx: &mut Ctx) {
        if !self.on {
            return;
        }
        let to3 = |p: P3| table3d::to_world(p.u, p.d, p.h);
        // Each player stands within reach of their paddle: their place across
        // their end, kept beside the paddle on its hand's side.
        let stand: [f32; 2] = std::array::from_fn(|side| {
            let pad = &self.paddles[side];
            let lx = local(side, pad.pos).lx;
            let hand = if pad.hand == 1 { 1.0 } else { -1.0 };
            let near = lx - hand * 0.3;
            pad.body.clamp(near - 0.2, near + 0.2).clamp(-0.95, 0.95)
        });
        // Each half's camera on its own player (in the room's frame across).
        let k = 1.0 - (-2.0 * ctx.dt()).exp();
        for side in 0..2 {
            let across = stand[side] * dir(side);
            self.follow_cam[side] += (across - self.follow_cam[side]) * k;
        }
        let fc = self.follow_cam;
        match self.solo {
            Some(s) => ctx.camera3d(&table3d::camera(s, true, fc[s])),
            None if ctx.split3d_available() => ctx.camera3d_split(
                &table3d::camera(0, false, fc[0]),
                &table3d::camera(1, false, fc[1]),
            ),
            None => ctx.camera3d(&table3d::camera(0, true, fc[0])),
        }
        let mats = self.mats;
        let mut bot = None;
        for side in 0..2 {
            let pad = &self.paddles[side];
            let person = ctx.player(side).is_some();
            // The arm that holds it, as drawn last frame: its shoulder, and
            // an arm's length from the avatar's own size.
            let reach = person
                .then(|| {
                    let (sh, hip) = if pad.hand == 1 {
                        (op::JOINT_RIGHT_SHOULDER, op::JOINT_HIPS)
                    } else {
                        (op::JOINT_LEFT_SHOULDER, op::JOINT_HIPS)
                    };
                    Some((ctx.avatar_joint(side, sh)?, ctx.avatar_joint(side, hip)?))
                })
                .flatten()
                .map(|(sh, hip)| (sh, ((sh.y - hip.y).abs() * 1.35).clamp(0.35, 0.75)));
            let palm = self
                .table
                .paddle(ctx, side, to3(pad.pos), pad.turn, !person, &mats, reach);
            // Where they stand: their end, a step behind the paddles' plane.
            let body = to3(world(
                side,
                Local {
                    lx: stand[side],
                    ld: HIT_LD - 0.5,
                    h: -TABLE_TOP,
                },
            ));
            if person {
                ctx.avatar3d_place(side, body, table3d::facing(side), 1.0, 0.0);
                Table3d::hold(ctx, side, pad.hand, palm, side);
            } else {
                bot = Some((side, body, palm));
            }
        }
        // (At the results the computer steps away: the cheer is the
        // player's.)
        self.table
            .bot(ctx, bot.filter(|_| self.state != State::Results));
        let live = matches!(self.state, State::Serve | State::Rally | State::Point);
        if live {
            let b = self.ball.pos;
            let over_table = b.u.abs() <= HALF_W && b.d.abs() <= HALF_LEN && b.h >= 0.0;
            let ground = if over_table { TABLE_TOP } else { 0.0 };
            self.table.ball(ctx, Some((to3(b), ground)));
        } else {
            self.table.ball(ctx, None);
        }
    }

    fn enter_results(&mut self, ctx: &mut Ctx) {
        ctx.avatar_fade(true);
        ctx.sound("core:fanfare", 0.5);
        ctx.sound("core:cheer", 0.45);
        self.hide_ball(ctx);
        ctx.log(&format!(
            "pingpong: match over: {} rallies, longest {} hits",
            self.m.played(),
            self.longest
        ));
        // One shared cheer for both players (no winner, no score); the
        // longest rally is a small, muted detail under the handshake.
        let title = "Great match!";
        self.pops.spoke = None;
        self.pops.speak(
            ctx,
            "Great match! Well played!",
            dadtainment_sdk::Voice::Guide,
        );
        let node = ctx.spawn_text(title, 110.0, gold(), 9.0, None, Tf::at(0.0, 300.0, z::HUD));
        self.screen.push(node);
        self.bobs.push(Bob {
            node,
            base: Vec2::new(0.0, 300.0),
            z: z::HUD,
            phase: 0.0,
        });
        let thanks = match self.solo {
            Some(s) => format!("Well played, {}!", player_name(s)),
            None => format!("Well played, {} and {}!", player_name(0), player_name(1)),
        };
        self.label(ctx, &thanks, 54.0, cream(), Vec2::new(0.0, 200.0));
        let shake = ctx.spawn_mesh(self.shake_mesh, None, Tf::at(0.0, 60.0, z::HUD).scaled(0.8));
        self.screen.push(shake);
        let mut details: Vec<String> = Vec::new();
        if self.longest >= 2 {
            details.push(format!("Longest rally: {} hits!", self.longest));
        }
        if !details.is_empty() {
            self.label(
                ctx,
                &details.join(",  "),
                30.0,
                muted(),
                Vec2::new(0.0, -80.0),
            );
        }
        // (What next is the Play Card's end band: KEEP PLAYING / GO BACK.)
    }

    /// The match is over: how long its cheer has been up (s).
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
    }

    /// Back to the card: off stage.
    pub fn park(&mut self, ctx: &mut Ctx) {
        if self.state != State::Parked {
            self.go(ctx, State::Parked);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(m: &mut Match, wins: &[usize]) {
        for &w in wins {
            m.point(w);
        }
    }

    #[test]
    fn serve_changes_every_two_points() {
        let mut m = Match::new(11, 0);
        let mut servers = Vec::new();
        for k in 0..8 {
            servers.push(m.server());
            m.point(k % 2);
        }
        assert_eq!(servers, [0, 0, 1, 1, 0, 0, 1, 1]);
        let m = Match::new(11, 1);
        assert_eq!(m.server(), 1);
    }

    #[test]
    fn deuce_serves_alternate_every_point() {
        let mut m = Match::new(11, 0);
        for _ in 0..10 {
            m.point(0);
            m.point(1);
        }
        assert!(m.deuce());
        assert_eq!(m.points, [10, 10]);
        let a = m.server();
        m.point(0);
        assert_eq!(m.game_point(), Some(0));
        let b = m.server();
        m.point(1);
        let c = m.server();
        assert_ne!(a, b);
        assert_ne!(b, c);
        assert!(m.winner().is_none());
    }

    #[test]
    fn win_by_two() {
        let mut m = Match::new(5, 0);
        play(&mut m, &[0, 0, 0, 0]);
        assert_eq!(m.game_point(), Some(0));
        m.point(0);
        assert_eq!(m.winner(), Some(0));
        // No more points after the match.
        m.point(1);
        assert_eq!(m.points, [5, 0]);

        let mut m = Match::new(5, 1);
        play(&mut m, &[0, 1, 0, 1, 0, 1, 0, 1]);
        assert!(m.deuce());
        m.point(1);
        assert!(m.winner().is_none());
        m.point(0);
        assert!(m.deuce());
        m.point(0);
        m.point(0);
        assert_eq!(m.winner(), Some(0));
        assert_eq!(m.points, [7, 5]);
    }

    #[test]
    fn short_match_serve_rotation_at_deuce() {
        let mut m = Match::new(5, 0);
        play(&mut m, &[0, 1, 0, 1, 0, 1, 0, 1]);
        // 4-4: one serve each from here.
        let s0 = m.server();
        m.point(0);
        assert_ne!(m.server(), s0);
    }

    #[test]
    fn views_are_the_same_table_turned_round() {
        let p = P3 {
            u: 0.3,
            d: -0.9,
            h: 0.2,
        };
        let (a, b) = (local(0, p), local(1, p));
        assert!((a.lx + b.lx).abs() < 1e-6);
        assert!((a.ld + b.ld - 2.0 * HALF_LEN).abs() < 1e-6);
        for side in 0..2 {
            let back = world(side, local(side, p));
            assert!((back - p).u.abs() < 1e-6 && (back - p).d.abs() < 1e-6);
        }
    }

    #[test]
    fn on_plane_shows_where_the_point_shows() {
        let l = Local {
            lx: 0.4,
            ld: 0.3,
            h: 0.25,
        };
        let q = on_plane(l);
        assert!(proj(l.lx, l.ld, l.h).distance(proj(q.lx, q.ld, q.h)) < 0.01);
    }

    /// Flies a ball from `p` at `v` with spin `w` for `t` s.
    fn fly(p: P3, v: P3, w: P3, t: f32) -> Flight {
        let mut f = Flight {
            pos: p,
            vel: v,
            spin: w,
        };
        let n = (t * 120.0) as usize;
        for _ in 0..n {
            f.step(t / n as f32);
        }
        f
    }

    /// Side 0's spin of `top` (+ topspin) and `curve` (+ bends left), in
    /// the room.
    fn spin0(top: f32, curve: f32) -> P3 {
        turn(
            0,
            P3 {
                u: -top,
                d: 0.0,
                h: curve,
            },
        )
    }

    const START: P3 = P3 {
        u: 0.0,
        d: -1.5,
        h: 0.3,
    };
    const DRIVE: P3 = P3 {
        u: 0.0,
        d: 3.0,
        h: 0.8,
    };

    #[test]
    fn topspin_dips_and_backspin_floats() {
        let plain = fly(START, DRIVE, P3::default(), 0.6).pos.h;
        let top = fly(START, DRIVE, spin0(150.0, 0.0), 0.6).pos.h;
        let back = fly(START, DRIVE, spin0(-150.0, 0.0), 0.6).pos.h;
        assert!(top < plain - 0.1, "topspin {top} vs plain {plain}");
        assert!(back > plain + 0.1, "backspin {back} vs plain {plain}");
        // No spin: no bend sideways either.
        assert!(fly(START, DRIVE, P3::default(), 0.6).pos.u.abs() < 1e-5);
    }

    #[test]
    fn sweeping_right_curls_left_in_both_frames() {
        for side in 0..2 {
            let swing = Vec2::new(1400.0, 0.0);
            let (w, _) = contact(swing, P3::default());
            let (_, curve) = top_side(w);
            assert!(curve > 0.4 * SPIN_MAX, "side {side}: {w:?}");
            // Flown from this side's end towards the other, in the room.
            let p = world(
                side,
                Local {
                    lx: 0.0,
                    ld: -0.1,
                    h: 0.3,
                },
            );
            let v = turn(
                side,
                P3 {
                    u: 0.0,
                    d: 3.0,
                    h: 0.8,
                },
            );
            let end = fly(p, v, turn(side, w), 0.6).pos;
            let seen = local(side, end);
            assert!(seen.lx < -0.08, "side {side} curls to its left: {seen:?}");
        }
    }

    #[test]
    fn the_swing_sets_the_spin() {
        let (up, _) = contact(Vec2::new(0.0, 1500.0), P3::default());
        let (down, _) = contact(Vec2::new(0.0, -1500.0), P3::default());
        let (still, throw) = contact(Vec2::ZERO, P3::default());
        assert!(top_side(up).0 > 0.6 * SPIN_MAX);
        assert!(top_side(down).0 < -0.6 * SPIN_MAX);
        assert!(still.len() < 1e-3 && throw.length() < 1e-5);
        // Capped.
        let (hard, _) = contact(Vec2::new(3000.0, 3000.0), P3::default());
        assert!(hard.len() <= SPIN_MAX + 1e-3);
    }

    #[test]
    fn a_still_block_is_thrown_by_the_incoming_spin_and_a_brush_reads_it() {
        // Topspin coming at us is backspin about our way back (the
        // ball's face at the paddle turns down): a still block flies up.
        let incoming_top = P3 {
            u: 120.0,
            d: 0.0,
            h: 0.0,
        };
        let (out, throw) = contact(Vec2::ZERO, incoming_top);
        assert!(throw.y > 0.5, "{throw:?}");
        assert!(top_side(out).0 < 0.0, "comes back as backspin: {out:?}");
        // Chopping down with the face takes the throw out.
        let (_, read) = contact(Vec2::new(0.0, -1000.0), incoming_top);
        assert!(read.y.abs() < 0.1 * throw.y, "{read:?}");
        // Backspin coming at us: a still block goes down, a lift reads it.
        let incoming_back = P3 {
            u: -120.0,
            d: 0.0,
            h: 0.0,
        };
        let (_, throw) = contact(Vec2::ZERO, incoming_back);
        assert!(throw.y < -0.5, "{throw:?}");
        let (out, read) = contact(Vec2::new(0.0, 1000.0), incoming_back);
        assert!(read.y.abs() < 0.1 * throw.y.abs());
        assert!(top_side(out).0 > 0.6 * SPIN_MAX);
        // Sidespin coming at us kicks a still block sideways.
        let (_, throw) = contact(
            Vec2::ZERO,
            P3 {
                u: 0.0,
                d: 0.0,
                h: 120.0,
            },
        );
        assert!(throw.x.abs() > 0.5);
    }

    #[test]
    fn bounces_kick_check_and_turn_sideways() {
        let v = P3 {
            u: 0.0,
            d: 2.5,
            h: -2.0,
        };
        let (plain, plain_w) = bounce(v, P3::default());
        let (top, _) = bounce(v, spin0(150.0, 0.0));
        let (back, _) = bounce(v, spin0(-150.0, 0.0));
        // A plain ball loses a little pace and picks up topspin (rolling).
        assert!(plain.d < v.d && plain.d > 0.5 * v.d);
        assert!(top_side(plain_w).0 > 10.0);
        // Topspin kicks on, and low; backspin checks and sits up.
        assert!(
            top.d > plain.d + 0.3 && top.h < plain.h,
            "{top:?} vs {plain:?}"
        );
        assert!(
            back.d < plain.d - 0.05 && back.h > plain.h,
            "{back:?} vs {plain:?}"
        );
        // A corkscrew kicks sideways; the sweep's tilt kicks it the way it
        // was curling (left for side 0's sweep right).
        let (w, _) = contact(Vec2::new(1400.0, 0.0), P3::default());
        let (kicked, _) = bounce(v, turn(0, w));
        assert!(local(0, P3 { d: 0.0, ..kicked }).lx < -0.05, "{kicked:?}");
        // Seen from side 1 the same way round.
        let (kicked, _) = bounce(turn(1, v), turn(1, w));
        assert!(turn(1, kicked).u < -0.05, "{kicked:?}");
    }

    #[test]
    fn the_aim_allows_for_the_bend() {
        let p = world(
            0,
            Local {
                lx: 0.1,
                ld: -0.1,
                h: 0.35,
            },
        );
        let target = world(
            0,
            Local {
                lx: -0.3,
                ld: 2.2,
                h: BALL_R,
            },
        );
        for w in [
            P3::default(),
            spin0(150.0, 0.0),
            spin0(-150.0, 0.0),
            spin0(0.0, 150.0),
            spin0(80.0, -120.0),
        ] {
            let t = 0.9;
            let (v, over) = solve(p, target, t, w);
            let end = fly(p, v, w, t).pos;
            assert!((end - target).len() < 0.04, "{w:?}: {end:?}");
            assert!(over > 0.0, "{w:?} clears the net: {over}");
        }
        // Topspin goes up steeper to come down there; sidespin sets off
        // the other way to bend back in.
        let (plain, _) = solve(p, target, 0.9, P3::default());
        let (top, _) = solve(p, target, 0.9, spin0(150.0, 0.0));
        let (curl, _) = solve(p, target, 0.9, spin0(0.0, 150.0));
        assert!(top.h > plain.h + 0.2);
        assert!(curl.u > plain.u + 0.2);
    }

    #[test]
    fn the_paddles_plane_shows_where_the_hand_is_in_any_layout() {
        // A half (P1's, left) and the one full view (zoomed, centred).
        for (cx, zoom) in [(-480.0, 1.0), (0.0, SOLO_ZOOM)] {
            for q in [Vec2::new(-300.0, -200.0), Vec2::new(250.0, 120.0)] {
                let l = to_plane(cx, zoom, q);
                let back = proj(l.lx, l.ld, l.h) * zoom + Vec2::new(cx, 0.0);
                assert!(back.distance(q) < 0.01, "{cx} {zoom}: {q:?} -> {back:?}");
            }
        }
    }

    fn arm(elbow: Vec2, wrist: Vec2) -> dadtainment_sdk::Body {
        let mut j = [[0.0f32; 3]; dadtainment_sdk::protocol::LANDMARKS];
        j[landmark::RIGHT_ELBOW] = [elbow.x, elbow.y, 1.0];
        j[landmark::RIGHT_WRIST] = [wrist.x, wrist.y, 1.0];
        dadtainment_sdk::Body::from_joints(0, j)
    }

    fn paddle_for_test() -> Paddle {
        Paddle {
            pos: P3::default(),
            ..Paddle::new(0)
        }
    }

    #[test]
    fn the_blade_is_on_past_the_wrist_along_the_forearm() {
        let mut p = paddle_for_test();
        // Forearm straight out to the right: the blade on past the wrist.
        track_hands(
            &mut p,
            &arm(Vec2::new(100.0, 0.0), Vec2::new(200.0, 0.0)),
            0.0,
            1.0 / 60.0,
            1.0,
        );
        let h = &p.hands[1];
        assert!(h.head.unwrap().distance(Vec2::new(200.0 + BLADE_PX, 0.0)) < 0.01);
        assert!(h.angle.abs() < 1e-4);
        // The forearm turns up: the paddle follows within a few frames.
        for k in 1..=6 {
            track_hands(
                &mut p,
                &arm(Vec2::new(200.0, -100.0), Vec2::new(200.0, 0.0)),
                k as f32 / 60.0,
                1.0 / 60.0,
                1.0,
            );
        }
        let a = p.hands[1].angle;
        assert!((a - std::f32::consts::FRAC_PI_2).abs() < 0.2, "{a}");
        // The short way round.
        assert!((turn_towards(3.0, -3.0, 1.0) - (2.0 * std::f32::consts::PI - 3.0)).abs() < 1e-4);
    }

    #[test]
    fn the_swing_is_the_trails_average() {
        let trail: Vec<(f32, Vec2)> = (0..8)
            .map(|i| (i as f32 / 30.0, Vec2::new(0.0, 30.0 * i as f32)))
            .collect();
        let s = trail_swing(&trail).unwrap();
        assert!((s.y - 900.0).abs() < 1.0, "{s:?}");
        assert!(trail_swing(&trail[..1]).is_none());
    }

    #[test]
    fn spinning_turns_a_mark_on_the_ball() {
        // Spinning turns the mark, keeping it on the ball.
        let m = spun(
            P3 {
                u: 0.0,
                d: 0.0,
                h: 1.0,
            },
            P3 {
                u: 10.0,
                d: 0.0,
                h: 0.0,
            },
            0.1,
        );
        assert!((m.len() - 1.0).abs() < 1e-4 && m.d.abs() > 0.5);
    }

    // ---- whole matches against synthetic players at phone scale ----------------

    use crate::testkit::{Noise, TORSO as T, frame, person};
    use dadtainment_sdk::Ctx;

    const DT: f32 = 1.0 / 30.0;

    /// Where a ball in flight is well within reach of Red's end (into the
    /// table a little), and how long until then: flown as the rally flies
    /// it, bouncing off the table.
    fn arrival(b: &Ball) -> Option<(f32, P3)> {
        let mut f = Flight {
            pos: b.pos,
            vel: b.vel,
            spin: b.spin,
        };
        let h = 1.0 / 180.0;
        let mut t = 0.0;
        while t < 3.0 {
            let prev = f.pos;
            f.step(h);
            t += h;
            if f.pos.h - BALL_R <= 0.0
                && prev.h - BALL_R > 0.0
                && f.pos.d.abs() <= HALF_LEN
                && f.pos.u.abs() <= HALF_W
            {
                f.pos.h = BALL_R;
                (f.vel, f.spin) = bounce(f.vel, f.spin);
            }
            let l = local(0, f.pos);
            if l.ld <= 0.15 && l.h > -0.1 {
                return Some((t, f.pos));
            }
        }
        None
    }

    /// What Red's paddle did with the balls sent at them.
    #[derive(Debug, Default)]
    struct Tally {
        sent: u32,
        returned: u32,
        blocked: u32,
        points: [u32; 2],
        nudges: u32,
    }

    /// Red alone against the computer for `secs`, standing at the middle on
    /// a noisy phone camera. Each ball the computer sends them (and each of
    /// their serves), their paddle is held right where the ball will come
    /// (the hand jumping there as the computer hits, then held), and
    /// `swing` (time to the ball's arrival -> sideways offset of the hand,
    /// torso lengths) moves it. Not `follow`ing, the hand never moves at
    /// all.
    fn red_plays(secs: f32, seed: u64, follow: bool, swing: impl Fn(f32) -> f32) -> Tally {
        let mut ctx = Ctx::new();
        frame(&mut ctx, 0.0, DT, [None; 4], false);
        let world = World::new(&mut ctx, &crate::quality::TIERS[0]);
        let mut p = Pong::new(&mut ctx, &world);
        p.start(&mut ctx, 11);
        let mut n = Noise(seed);
        let mut tally = Tally::default();
        let mut plan: Option<(f32, Vec2)> = None;
        let mut rest = Vec2::new(0.45 * T, 0.4 * T);
        let mut hitter = None;
        let mut blocking = false;
        let mut t = 0.0;
        while t < secs {
            t += DT;
            // The computer has just hit one at Red: where it'll come.
            if p.state == State::Rally && p.ball.hitter == Some(1) && plan.is_none() {
                if let Some((dt, at)) = arrival(&p.ball) {
                    let (c, _) = p.screen(0, at).unwrap();
                    tally.sent += 1;
                    // The blade on the ball's way: the wrist about that far
                    // back along the forearm (up from the elbow).
                    plan = Some((t + dt, c - Vec2::new(0.0, BLADE_PX * p.zoom)));
                }
            }
            // Red's serve: the same, a second in, at the tossed ball.
            if p.state == State::Serve && p.m.server() == 0 {
                if plan.is_none() {
                    let (c, _) = p.screen(0, p.serve_spot()).unwrap();
                    plan = Some((t + 1.0, c - Vec2::new(0.0, BLADE_PX * p.zoom)));
                }
            } else if p.ball.hitter != Some(1) || p.state != State::Rally {
                plan = None;
            }
            if let Some((due, c)) = plan.filter(|_| follow) {
                rest = c;
                rest.x += swing(t - due) * T;
            }
            let mut joints = person(
                0.0,
                0.0,
                [Some(Vec2::new(-0.35 * T, -0.05 * T)), Some(rest)],
                Some(&mut n),
            );
            // The forearm upright: the blade straight up from the wrist.
            let w = joints[landmark::RIGHT_WRIST];
            joints[landmark::RIGHT_ELBOW] =
                [w[0] + n.gauss(8.0), w[1] - 0.5 * T + n.gauss(8.0), 0.95];
            frame(&mut ctx, t, DT, [Some(joints), None, None, None], false);
            let before = p.m.points;
            let nudged = p.paddles[0].nudged;
            let (rally, state) = (p.rally, p.state);
            p.update(&mut ctx);
            if p.paddles[0].nudged != nudged {
                tally.nudges += 1;
            }
            for s in 0..2 {
                tally.points[s] += p.m.points[s].saturating_sub(before[s]);
            }
            // A return: Red's hit in a rally (perhaps a block a swing just
            // after made one). A block: the point ending on one.
            if state == State::Rally && p.ball.hitter == Some(0) && p.rally > rally {
                tally.returned += 1;
                blocking = false;
            }
            if hitter == Some(1) && p.ball.hitter == Some(0) && p.blocked == Some(0) {
                blocking = true;
            }
            if blocking && p.state == State::Point {
                blocking = false;
                tally.blocked += 1;
            }
            hitter = p.ball.hitter;
            if p.state == State::Results {
                p.go(&mut ctx, State::Begin);
            }
        }
        tally
    }

    /// A player must not be able to hold their hand rigid in one spot and
    /// have the ball keep volleying off the paddle. Held still right where
    /// every ball comes, it never goes back with pace: each is blocked
    /// onto Red's own side and the point goes on (no rally stalls), with
    /// a nudge now and then.
    #[test]
    fn a_rigid_hand_does_not_rally() {
        for seed in [1, 2] {
            let tally = red_plays(150.0, seed, true, |_| 0.0);
            println!("rigid: {tally:?}");
            assert!(tally.sent >= 8, "{tally:?}");
            assert_eq!(
                tally.returned, 0,
                "a still paddle returned the ball: {tally:?}"
            );
            assert!(tally.blocked * 10 >= tally.sent * 8, "{tally:?}");
            assert!(tally.points[1] >= tally.blocked, "{tally:?}");
        }
        // Frozen in one spot the whole time: the match still goes on
        // (their serves go in by themselves, the points come), and they're
        // nudged now and then.
        let tally = red_plays(150.0, 5, false, |_| 0.0);
        println!("frozen: {tally:?}");
        assert_eq!(tally.returned, 0, "{tally:?}");
        assert!(
            tally.points[0] + tally.points[1] >= 15,
            "the match stalled: {tally:?}"
        );
        assert!(tally.nudges >= 3, "{tally:?}");
    }

    /// A real swing through the ball returns it: the hand sweeping across
    /// at an easy 3.5 torso lengths a second (a child's forehand) as it
    /// comes.
    #[test]
    fn a_real_swing_returns_it() {
        for seed in [3, 4] {
            let tally = red_plays(150.0, seed, true, |to| (to * 3.5).clamp(-0.8, 0.5));
            println!("swinging: {tally:?}");
            assert!(tally.sent >= 8, "{tally:?}");
            assert!(tally.returned * 10 >= tally.sent * 7, "{tally:?}");
            assert!(tally.blocked * 10 <= tally.sent, "{tally:?}");
            assert_eq!(tally.nudges, 0, "{tally:?}");
        }
    }

    /// Red playing the computer full screen; Blue takes the other seat:
    /// the screen splits that very frame, whether between points or in
    /// the middle of a rally (the point played again).
    #[test]
    fn a_new_player_is_laid_out_at_once() {
        for mid_rally in [false, true] {
            let mut ctx = Ctx::new();
            frame(&mut ctx, 0.0, DT, [None; 4], false);
            let world = World::new(&mut ctx, &crate::quality::TIERS[0]);
            let mut p = Pong::new(&mut ctx, &world);
            p.start(&mut ctx, 11);
            let mut n = Noise(9);
            let red = |n: &mut Noise| person(0.0, 0.0, [None, None], Some(n));
            let mut t = 0.0;
            let wanted = if mid_rally {
                State::Rally
            } else {
                State::Serve
            };
            while p.state != wanted || p.clock < 0.2 {
                t += DT;
                frame(
                    &mut ctx,
                    t,
                    DT,
                    [Some(red(&mut n)), None, None, None],
                    false,
                );
                p.update(&mut ctx);
                assert!(t < 30.0, "never got to {wanted:?}");
            }
            assert_eq!(p.solo, Some(0));
            let points = p.m.points;
            t += DT;
            frame(
                &mut ctx,
                t,
                DT,
                [
                    Some(red(&mut n)),
                    Some(person(0.0, 0.0, [None, None], Some(&mut n))),
                    None,
                    None,
                ],
                true,
            );
            p.update(&mut ctx);
            assert_eq!(p.solo, None, "mid-rally {mid_rally}: still full screen");
            assert_eq!(p.state, State::Serve, "mid-rally {mid_rally}");
            assert_eq!(p.m.points, points, "the let changed the score");
            // Blue leaves (the core gives the seat up): full screen again
            // at once.
            t += DT;
            frame(&mut ctx, t, DT, [Some(red(&mut n)), None, None, None], true);
            p.update(&mut ctx);
            assert_eq!(p.solo, Some(0), "mid-rally {mid_rally}: still split");
        }
    }
}
