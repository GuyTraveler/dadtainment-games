//! The lane from above, in metres: x across (0 the middle, the bowler's
//! left negative), d down the lane from the foul line. A ball and ten pins
//! as circles: the ball knocks pins, pins knock pins and bounce off the
//! kickbacks, and anything past the deck drops into the pit.
//!
//! The ball is a real rolling ball: it has a velocity and a spin, and the
//! lane's friction acts where it touches the boards. Released, it skids
//! (the spin doesn't match the speed); friction slows the skid and turns
//! it into roll, pulling the ball the way its spin points. On the oiled
//! front of the lane that friction is tiny (the ball skids nearly
//! straight), on the dry back end it bites (a ball with side spin hooks),
//! and once spin and speed match the ball rolls on in a straight line. A
//! ball with no side spin never curves. Nothing steers it: the release
//! decides the whole path, and the same release always rolls the same way
//! (fixed time steps, whatever the frame rate).

use dadtainment_sdk::Vec2;

pub const LANE_HALF: f32 = 0.533;
pub const GUTTER: f32 = 0.235;
/// The kickbacks (side walls by the pins) and the gutters' outer edge.
pub const WALL: f32 = LANE_HALF + GUTTER;
pub const HEAD_PIN: f32 = 18.29;
pub const DECK_END: f32 = 19.16;
pub const KICKBACK_FROM: f32 = 17.4;
pub const BALL_R: f32 = 0.109;
pub const PIN_R: f32 = 0.06;
/// A pin lying down covers more of the deck.
const DOWN_R: f32 = 0.08;
const BALL_M: f32 = 6.4;
const PIN_M: f32 = 1.6;
/// A standing pin touched slower than this only wobbles.
const KNOCK_SPEED: f32 = 0.35;
const FALL_SECS: f32 = 0.3;
/// The fixed time step (s): six a 60 Hz frame.
const H: f32 = 1.0 / 360.0;
const G: f32 = 9.81;
/// Ball-on-board friction: the oiled heads and mid-lane, the dry back end
/// (and the pin deck); the oil fades out between these distances (m).
const MU_OIL: f32 = 0.03;
const MU_DRY: f32 = 0.16;
const OIL_TO: (f32, f32) = (10.5, 13.5);
/// The ball's moment of inertia as a fraction of m r^2 (a solid sphere
/// is 0.4; a real ball's heavy core brings it down to about 0.35).
const INERTIA: f32 = 0.35;
/// Rolling resistance (m/s^2): a slight, steady loss of speed.
const ROLL_DRAG: f32 = 0.05;

/// What the bowler's release gives the ball: everything about its roll.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Release {
    /// Where across the lane it's laid down (m, the bowler's left negative).
    pub x: f32,
    /// Speed (m/s), and direction: radians off straight down the lane,
    /// positive to the right.
    pub speed: f32,
    pub angle: f32,
    /// How fast it spins (rad/s), and the spin's axis rotation: 0 rolls it
    /// end over end (straight), positive turns it to hook right, negative
    /// left (radians, at most about 60 degrees).
    pub revs: f32,
    pub axis: f32,
}

impl Release {
    /// The spin it leaves the hand with, as the velocity (over the radius)
    /// it gives the ball's contact point: along the roll for the forward
    /// part, to the right of it for the side part.
    fn spin(&self) -> Vec2 {
        let u = Vec2::new(self.angle.sin(), self.angle.cos());
        let n = Vec2::new(u.y, -u.x);
        (u * self.axis.cos() + n * self.axis.sin()) * self.revs
    }
}

/// The lane's friction `d` metres down it.
pub fn friction(d: f32) -> f32 {
    let t = ((d - OIL_TO.0) / (OIL_TO.1 - OIL_TO.0)).clamp(0.0, 1.0);
    MU_OIL + (MU_DRY - MU_OIL) * t * t * (3.0 - 2.0 * t)
}

/// Where pin `i` (0 = the head pin, 1-2 the second row left to right, ...)
/// stands.
pub fn spot(i: usize) -> Vec2 {
    let (row, k) = match i {
        0 => (0, 0),
        1 | 2 => (1, i - 1),
        3..=5 => (2, i - 3),
        _ => (3, i - 6),
    };
    Vec2::new(
        (k as f32 - row as f32 * 0.5) * 0.3048,
        HEAD_PIN + row as f32 * 0.2639,
    )
}

#[derive(Clone, Copy, Debug)]
pub struct Pin {
    pub pos: Vec2,
    pub vel: Vec2,
    pub standing: bool,
    /// 0 upright .. 1 lying down.
    pub fall: f32,
    /// Which way it tips (screen: -1 left, 1 right), and how much of the
    /// fall is backwards (towards the pit: drawn shorter, not turned).
    pub tip: f32,
    pub back: f32,
    /// In the pit (or swept).
    pub gone: bool,
    /// Standing when this ball was rolled.
    pub was_up: bool,
    pub wobble: f32,
}

impl Pin {
    fn new(i: usize) -> Pin {
        Pin {
            pos: spot(i),
            vel: Vec2::ZERO,
            standing: true,
            fall: 0.0,
            tip: 1.0,
            back: 0.0,
            gone: false,
            was_up: true,
            wobble: 0.0,
        }
    }

    fn radius(&self) -> f32 {
        if self.standing { PIN_R } else { DOWN_R }
    }

    fn knock(&mut self, dir: Vec2) {
        if self.standing {
            self.standing = false;
            let d = dir.normalize_or(Vec2::Y);
            self.tip = if d.x < 0.0 { -1.0 } else { 1.0 };
            self.back = d.y.max(0.0).powi(2);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Ball {
    pub pos: Vec2,
    pub vel: Vec2,
    /// The spin, as the velocity it gives the contact point over the
    /// radius (rad/s): `spin * BALL_R == vel` is a pure roll.
    pub spin: Vec2,
    pub gutter: bool,
    pub gone: bool,
    /// How far it has turned (radians): side roll (x) and end over end
    /// (y), for the drawing.
    pub turn: Vec2,
}

impl Ball {
    /// The contact point's slide over the boards (m/s): zero once rolling.
    pub fn slip(&self) -> Vec2 {
        self.vel - self.spin * BALL_R
    }
}

/// What happened in a step (for sounds).
#[derive(Default, Clone, Copy, Debug)]
pub struct Events {
    /// The ball reached the pins: how hard (m/s).
    pub ball_hit: Option<f32>,
    /// Pins knocked over this step by other pins.
    pub pin_hits: u32,
    pub gutter: bool,
}

pub struct Lane {
    pub pins: [Pin; 10],
    pub ball: Option<Ball>,
    pub time: f32,
    touched: bool,
    /// Frame time not yet stepped (the steps are fixed).
    owed: f32,
}

impl Default for Lane {
    fn default() -> Self {
        Lane {
            pins: core::array::from_fn(Pin::new),
            ball: None,
            time: 0.0,
            touched: false,
            owed: 0.0,
        }
    }
}

impl Lane {
    /// A fresh rack of ten.
    pub fn rack(&mut self) {
        self.pins = core::array::from_fn(Pin::new);
        self.ball = None;
    }

    /// Clears the pins that went down (the sweep), leaving the standing.
    pub fn clear_down(&mut self) {
        for p in &mut self.pins {
            if !p.standing {
                p.gone = true;
            }
            p.vel = Vec2::ZERO;
            p.wobble = 0.0;
        }
        self.ball = None;
    }

    pub fn standing(&self) -> u8 {
        self.pins.iter().filter(|p| p.standing && !p.gone).count() as u8
    }

    /// Pins this ball knocked down.
    pub fn knocked(&self) -> u8 {
        self.pins
            .iter()
            .filter(|p| p.was_up && (!p.standing || p.gone))
            .count() as u8
    }

    /// Lays the ball down at the foul line as `r` released it.
    pub fn roll(&mut self, r: Release) {
        for p in &mut self.pins {
            p.was_up = p.standing && !p.gone;
        }
        let vel = Vec2::new(r.angle.sin(), r.angle.cos()) * r.speed;
        self.ball = Some(Ball {
            pos: Vec2::new(r.x, 0.0),
            vel,
            spin: r.spin(),
            gutter: false,
            gone: false,
            turn: Vec2::ZERO,
        });
        self.time = 0.0;
        self.owed = 0.0;
        self.touched = false;
    }

    /// Everything has come to rest (or long enough has passed).
    pub fn settled(&self) -> bool {
        let ball_done = self.ball.is_none_or(|b| b.gone);
        let pins_still = self
            .pins
            .iter()
            .all(|p| p.gone || (p.vel.length() < 0.05 && (p.standing || p.fall >= 1.0)));
        (ball_done && pins_still && self.time > 0.6) || self.time > 9.0
    }

    /// Moves everything on by `dt` (in fixed steps: whatever the frame
    /// rate, the same roll takes the same path).
    pub fn step(&mut self, dt: f32) -> Events {
        let mut ev = Events::default();
        self.owed += dt.clamp(0.0, 0.1);
        while self.owed >= H {
            self.owed -= H;
            self.substep(H, &mut ev);
            self.time += H;
            for p in &mut self.pins {
                if !p.standing {
                    p.fall = (p.fall + H / FALL_SECS).min(1.0);
                }
                p.wobble = (p.wobble - H * 2.0).max(0.0);
            }
        }
        ev
    }

    fn substep(&mut self, h: f32, ev: &mut Events) {
        // The ball: friction where it touches the boards works against
        // its slide, slowing the ball a little and spinning it up until it
        // rolls (a slide with a sideways part pulls it sideways: the hook).
        if let Some(b) = self.ball.as_mut().filter(|b| !b.gone) {
            if !b.gutter {
                let slip = b.slip();
                let s = slip.length();
                if s > 1e-4 {
                    // The slide shrinks (1 + 1/INERTIA) times faster than
                    // the speed changes; it can stop, not reverse.
                    let k = 1.0 + 1.0 / INERTIA;
                    let less = (friction(b.pos.y) * G * k * h).min(s);
                    let dv = -slip / s * (less / k);
                    b.vel += dv;
                    b.spin -= dv / (INERTIA * BALL_R);
                }
            }
            let speed = b.vel.length();
            if speed > 0.0 {
                let keep = (speed - ROLL_DRAG * h).max(0.0) / speed;
                b.vel *= keep;
                b.spin *= keep;
            }
            b.pos += b.vel * h;
            b.turn += b.spin * h;
            if !b.gutter && b.pos.y < KICKBACK_FROM && b.pos.x.abs() > LANE_HALF {
                // Over the edge: it drops in and runs down the channel.
                b.gutter = true;
                b.pos.x = b.pos.x.signum() * (LANE_HALF + GUTTER * 0.5);
                b.vel.x = 0.0;
                b.spin = b.vel / BALL_R;
                ev.gutter = true;
            }
            if b.pos.y > KICKBACK_FROM && b.pos.x.abs() > WALL - BALL_R {
                b.pos.x = b.pos.x.signum() * (WALL - BALL_R);
                b.vel.x = -b.vel.x * 0.4;
            }
            if b.pos.y > DECK_END + 0.15 || b.vel.y < 0.05 {
                b.gone = true;
            }
        }
        // Pins slide (lying ones scrape to a stop quicker).
        for p in &mut self.pins {
            if p.gone {
                continue;
            }
            let speed = p.vel.length();
            if speed > 0.0 {
                let drag = if p.standing { 3.0 } else { 2.2 };
                p.vel *= (speed - drag * h).max(0.0) / speed;
            }
            p.pos += p.vel * h;
            if p.pos.x.abs() > WALL - p.radius() {
                p.pos.x = p.pos.x.signum() * (WALL - p.radius());
                p.vel.x = -p.vel.x * 0.6;
            }
            if p.pos.y > DECK_END + 0.05 {
                p.gone = true;
                p.standing = false;
            }
        }
        // Ball against pins.
        if let Some(b) = self.ball.as_mut().filter(|b| !b.gone) {
            for p in &mut self.pins {
                if p.gone {
                    continue;
                }
                let rel_speed = (b.vel - p.vel).length();
                let pr = p.radius();
                if collide(
                    &mut b.pos, &mut b.vel, BALL_M, BALL_R, &mut p.pos, &mut p.vel, PIN_M, pr, 0.75,
                ) {
                    if !self.touched {
                        self.touched = true;
                        ev.ball_hit = Some(rel_speed);
                    }
                    if rel_speed > KNOCK_SPEED {
                        let dir = p.vel;
                        p.knock(dir);
                    } else {
                        p.wobble = 1.0;
                        p.vel = Vec2::ZERO;
                    }
                }
            }
        }
        // Pins against pins.
        for i in 0..10 {
            for j in i + 1..10 {
                let (a, b) = pair(&mut self.pins, i, j);
                if a.gone || b.gone {
                    continue;
                }
                if a.vel == Vec2::ZERO && b.vel == Vec2::ZERO {
                    continue;
                }
                let rel = (a.vel - b.vel).length();
                let (ra, rb) = (a.radius(), b.radius());
                if collide(
                    &mut a.pos, &mut a.vel, PIN_M, ra, &mut b.pos, &mut b.vel, PIN_M, rb, 0.6,
                ) {
                    let (va, vb) = (a.vel, b.vel);
                    for (p, other_vel) in [(a, vb), (b, va)] {
                        if p.standing {
                            if rel > KNOCK_SPEED {
                                let dir = if p.vel.length() > 0.01 {
                                    p.vel
                                } else {
                                    other_vel
                                };
                                p.knock(dir);
                                ev.pin_hits += 1;
                            } else {
                                p.wobble = 1.0;
                                p.vel = Vec2::ZERO;
                            }
                        }
                    }
                }
            }
        }
    }
}

fn pair(pins: &mut [Pin; 10], i: usize, j: usize) -> (&mut Pin, &mut Pin) {
    let (l, r) = pins.split_at_mut(j);
    (&mut l[i], &mut r[0])
}

/// Two circles: pushed apart and bounced (restitution `e`) if touching and
/// closing. Returns whether they touched while closing.
#[allow(clippy::too_many_arguments)]
fn collide(
    pa: &mut Vec2,
    va: &mut Vec2,
    ma: f32,
    ra: f32,
    pb: &mut Vec2,
    vb: &mut Vec2,
    mb: f32,
    rb: f32,
    e: f32,
) -> bool {
    let delta = *pb - *pa;
    let dist = delta.length();
    let reach = ra + rb;
    if dist >= reach || dist < 1e-6 {
        return false;
    }
    let n = delta / dist;
    let (wa, wb) = (1.0 / ma, 1.0 / mb);
    let push = (reach - dist) / (wa + wb);
    *pa -= n * push * wa;
    *pb += n * push * wb;
    let closing = (*va - *vb).dot(n);
    if closing <= 0.0 {
        return false;
    }
    let j = (1.0 + e) * closing / (wa + wb);
    *va -= n * j * wa;
    *vb += n * j * wb;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(lane: &mut Lane) {
        for _ in 0..(10.0 / (1.0 / 60.0)) as usize {
            lane.step(1.0 / 60.0);
            if lane.settled() {
                break;
            }
        }
    }

    fn rel(x: f32, speed: f32, angle: f32, revs: f32, axis: f32) -> Release {
        Release {
            x,
            speed,
            angle,
            revs,
            axis,
        }
    }

    /// The ball's path down to just short of the pins: (lane time,
    /// position, velocity), a sample a frame of `dt`.
    fn path(r: Release, dt: f32) -> Vec<(f32, Vec2, Vec2)> {
        let mut lane = Lane::default();
        lane.roll(r);
        let mut out = Vec::new();
        while let Some(b) = lane.ball.filter(|b| !b.gone && b.pos.y < HEAD_PIN - 0.5) {
            out.push((lane.time, b.pos, b.vel));
            lane.step(dt);
            assert!(out.len() < 2000);
        }
        out
    }

    /// Where the ball crosses `d` down the lane (m across).
    fn x_at(p: &[(f32, Vec2, Vec2)], d: f32) -> f32 {
        p.iter()
            .find(|s| s.1.y >= d)
            .map(|s| s.1.x)
            .unwrap_or(p.last().unwrap().1.x)
    }

    #[test]
    fn a_good_roll_knocks_pins() {
        let mut lane = Lane::default();
        lane.roll(rel(0.0, 8.0, 0.003, 15.0, 0.0));
        run(&mut lane);
        assert!(lane.knocked() >= 5, "only {}", lane.knocked());
    }

    #[test]
    fn a_wide_roll_finds_the_gutter() {
        let mut lane = Lane::default();
        lane.roll(rel(0.4, 7.0, 0.05, 15.0, 0.0));
        run(&mut lane);
        assert_eq!(lane.knocked(), 0);
        let b = lane.ball.unwrap();
        assert!(b.gutter && b.pos.x.abs() > LANE_HALF);
    }

    #[test]
    fn rolls_settle_and_stay_finite() {
        for k in 0..40 {
            let mut lane = Lane::default();
            let x = (k as f32 / 39.0 - 0.5) * 0.7;
            lane.roll(rel(
                x,
                5.0 + (k % 5) as f32 * 1.0,
                -x / HEAD_PIN,
                10.0 + (k % 4) as f32 * 9.0,
                ((k % 3) as f32 - 1.0) * 0.8,
            ));
            run(&mut lane);
            assert!(lane.settled());
            assert!(lane.pins.iter().all(|p| p.pos.is_finite()));
        }
    }

    /// The same release rolls the same path, every time and at any frame
    /// rate.
    #[test]
    fn same_release_same_path() {
        let r = rel(0.2, 7.3, -0.012, 28.0, -0.7);
        let a = path(r, 1.0 / 60.0);
        assert_eq!(a, path(r, 1.0 / 60.0));
        // At 30 or 144 frames a second the ball passes the same points at
        // the same lane times.
        for dt in [1.0 / 30.0, 1.0 / 144.0, 0.021] {
            let b = path(r, dt);
            let mut common = 0;
            for (t, p, _) in &b {
                if let Some((_, q, _)) = a.iter().find(|s| s.0 == *t) {
                    assert!(p.distance(*q) < 1e-5, "dt {dt}: {p} vs {q}");
                    common += 1;
                }
            }
            assert!(common > 10, "dt {dt}: {common}");
        }
    }

    /// No side spin, no curve: a straight ball (with any amount of forward
    /// roll) goes where it was pointed.
    #[test]
    fn a_straight_ball_stays_straight() {
        for (angle, revs) in [(0.0, 0.0), (0.0, 30.0), (0.02, 20.0), (-0.015, 35.0)] {
            let p = path(rel(0.1, 7.0, angle, revs, 0.0), 1.0 / 60.0);
            for (_, pos, _) in &p {
                let want = 0.1 + angle.tan() * pos.y;
                assert!(
                    (pos.x - want).abs() < 2e-3,
                    "angle {angle} revs {revs}: {} at {} (want {want})",
                    pos.x,
                    pos.y
                );
            }
        }
    }

    /// Side spin hooks the ball its way: little in the oil, most of it on
    /// the dry back end, then it rolls on.
    #[test]
    fn side_spin_hooks_on_the_back_end() {
        for sign in [-1.0f32, 1.0] {
            let p = path(rel(-0.2 * sign, 7.5, 0.0, 30.0, 0.6 * sign), 1.0 / 60.0);
            let x0 = -0.2 * sign;
            let in_oil = (x_at(&p, 9.0) - x0) * sign;
            let at_pins = (x_at(&p, HEAD_PIN - 0.6) - x0) * sign;
            println!("hook {sign}: {in_oil:.3} m by 9 m, {at_pins:.3} m by the pins");
            assert!(in_oil > 0.0 && at_pins > 0.15, "{in_oil} {at_pins}");
            assert!(
                in_oil < at_pins * 0.3,
                "the oil lets it skid: {in_oil} of {at_pins}"
            );
            // It ends up rolling, a bit slower than it left the hand.
            let mut lane = Lane::default();
            lane.roll(rel(x0, 7.5, 0.0, 30.0, 0.6 * sign));
            while lane.ball.unwrap().pos.y < HEAD_PIN - 0.5 {
                lane.step(1.0 / 60.0);
            }
            let b = lane.ball.unwrap();
            let speed = b.vel.length();
            println!(
                "  at the pins: {speed:.2} m/s, slip {:.2}",
                b.slip().length()
            );
            assert!(speed > 5.5 && speed < 7.5, "{speed}");
            assert!(b.slip().length() < 0.05, "{}", b.slip().length());
        }
    }

    /// A faster ball skids further before it hooks, and hooks less.
    #[test]
    fn faster_balls_hook_later_and_less() {
        let hook = |speed: f32| {
            let p = path(rel(0.25, speed, 0.0, 22.0, -0.4), 1.0 / 60.0);
            let total = 0.25 - x_at(&p, HEAD_PIN - 0.6);
            let start = p
                .iter()
                .find(|s| 0.25 - s.1.x > 0.05)
                .map(|s| s.1.y)
                .unwrap_or(99.0);
            (total, start)
        };
        let (slow, slow_at) = hook(6.0);
        let (fast, fast_at) = hook(9.0);
        println!("6 m/s: {slow:.3} m from {slow_at:.1} m; 9 m/s: {fast:.3} m from {fast_at:.1} m");
        assert!(fast < slow && fast_at > slow_at);
    }

    /// The pins fall to balls into the pocket or the nose at all speeds,
    /// straight or hooking in: a check of the pin action with the real
    /// ball.
    #[test]
    fn pin_action() {
        for axis in [0.0f32, -0.5, 0.5] {
            let mut total = 0u32;
            let mut strikes = 0;
            for k in 0..30 {
                // Where it arrives: around the head pin, or (hooking) the
                // pocket it hooks into.
                let pocket = if axis < 0.0 {
                    0.06
                } else if axis > 0.0 {
                    -0.06
                } else {
                    0.0
                };
                let arrive = pocket + (k % 6) as f32 * 0.03 - 0.075;
                // (A slow ball with this much spin hooks more than the
                // lane is wide: from 6.5 m/s up.)
                let (speed, revs) = (
                    if axis == 0.0 { 5.0 } else { 6.5 } + (k % 5) as f32 * 0.75,
                    25.0,
                );
                // Started from where it hooks into that (from the other
                // side of the lane, so it doesn't find the gutter first).
                let x0 = -axis.signum() * 0.25 * (axis != 0.0) as u8 as f32;
                let drift = path(rel(x0, speed, 0.0, revs, axis), 1.0 / 60.0)
                    .last()
                    .unwrap()
                    .1
                    .x
                    - x0;
                let mut lane = Lane::default();
                lane.roll(rel(arrive - drift, speed, 0.0, revs, axis));
                run(&mut lane);
                total += lane.knocked() as u32;
                strikes += (lane.knocked() == 10) as u32;
            }
            println!("axis {axis}: 30 balls, {total} pins, {strikes} strikes");
            assert!(
                total > 200 && strikes > 2,
                "axis {axis}: {total} pins, {strikes} strikes"
            );
        }
    }
}
