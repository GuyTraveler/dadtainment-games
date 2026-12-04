//! A bowling lane's moving parts in 3D: its ten pins, the ball (on the
//! ball return, in the bowler's hands, laid down and rolling on its trail
//! of light), the sweep bar, the aim dots in the bowler's colour and the
//! glow ring at their feet. The lane itself is the world's (world.rs); the
//! physics is physics.rs, unchanged: this only draws what it says.

use dadtainment_sdk::scene3d::{MaterialId, Quat, Tf3, Vec3};
use dadtainment_sdk::{Color, Ctx, MeshId, Node, Vec2};

use crate::mesh;
use crate::physics::{BALL_R, Lane, WALL};
use crate::world::{LANE_X, Mats, World, on_lane};

/// Aim dots down the lane.
pub const DOTS: usize = 12;
/// The ball coming down from the hand onto the lane (s).
pub const LAY_DOWN: f32 = 0.25;

/// Meshes every lane shares.
pub struct LaneArt {
    sweep: MeshId,
    dot: MeshId,
    ring: MeshId,
    trail: MeshId,
}

impl LaneArt {
    pub fn new(ctx: &mut Ctx) -> LaneArt {
        let w = Color::WHITE;
        LaneArt {
            sweep: ctx.mesh3d(&mesh::slab(
                Vec3::new(WALL * 2.0 - 0.04, 0.14, 0.05),
                Vec2::ONE,
                w,
            )),
            dot: ctx.mesh3d(&mesh::disc(0.045, 12, w, Color::srgba(0.0, 0.0, 0.0, 0.0))),
            ring: ctx.mesh3d(&mesh::ring(0.32, 0.5, 32, w)),
            trail: ctx.mesh3d(&mesh::streak(0.32, 1.0, w)),
        }
    }
}

/// A node and what was last sent for it (unchanged ones aren't sent).
struct Thing {
    node: Node,
    tf: Option<Tf3>,
    on: bool,
}

impl Thing {
    fn spawn(ctx: &mut Ctx, mesh: MeshId, mat: MaterialId) -> Thing {
        let node = ctx.spawn3d(Some(mesh), Some(mat), None, Tf3::IDENTITY);
        ctx.set_visible(node, false);
        Thing {
            node,
            tf: None,
            on: false,
        }
    }

    fn place(&mut self, ctx: &mut Ctx, tf: Tf3) {
        self.show(ctx, true);
        if self.tf != Some(tf) {
            ctx.set_transform3d(self.node, tf);
            self.tf = Some(tf);
        }
    }

    fn show(&mut self, ctx: &mut Ctx, on: bool) {
        if self.on != on {
            ctx.set_visible(self.node, on);
            self.on = on;
        }
    }
}

/// Where the ball is, as the lane's frame decides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BallAt {
    Hidden,
    /// Waiting on the ball return for its bowler.
    Rack,
    /// In the hands of the bowler (seat): in one hand swinging (true: the
    /// right), or between both (None).
    Held(usize, Option<bool>),
    /// On the lane (physics), `since` seconds after the release, laid down
    /// from where it left the hand.
    Rolling {
        pos: Vec2,
        turn: Vec2,
        vel: Vec2,
        gutter: bool,
        since: f32,
    },
}

pub struct Lane3d {
    pub side: usize,
    pins: Vec<Thing>,
    ball: Thing,
    trail: Thing,
    sweep: Thing,
    dots: Vec<Thing>,
    ring: Thing,
    /// The seat whose colour the ball, dots and ring wear.
    dressed: Option<usize>,
    /// The ball's last drawn place, and where it was as it left the hand.
    ball_at: Vec3,
    left_hand_at: Option<Vec3>,
    /// Which hand has the ball (the one that swings), sticky.
    hand: Option<bool>,
    hand_speed: [f32; 2],
    last_hands: [Option<Vec3>; 2],
    picked: f32,
    /// The ball is attached to this avatar's hand (seat, right hand).
    attached: Option<(usize, bool)>,
}

impl Lane3d {
    pub fn new(ctx: &mut Ctx, side: usize, art: &LaneArt, world: &World) -> Lane3d {
        let m = &world.mats;
        let pins = (0..10)
            .map(|_| Thing::spawn(ctx, world.pin_mesh, m.pin))
            .collect();
        let ball = Thing::spawn(ctx, world.ball_mesh, m.balls[side]);
        let trail = Thing::spawn(ctx, art.trail, m.glows[side]);
        let sweep = Thing::spawn(ctx, art.sweep, m.dark_wood);
        let dots = (0..DOTS)
            .map(|_| Thing::spawn(ctx, art.dot, m.glows[side]))
            .collect();
        let ring = Thing::spawn(ctx, art.ring, m.glows[side]);
        Lane3d {
            side,
            pins,
            ball,
            trail,
            sweep,
            dots,
            ring,
            dressed: None,
            ball_at: Vec3::ZERO,
            left_hand_at: None,
            hand: None,
            hand_speed: [0.0; 2],
            last_hands: [None; 2],
            picked: 1.0,
            attached: None,
        }
    }

    /// The ball, dots and ring in `seat`'s colour.
    pub fn dress(&mut self, ctx: &mut Ctx, seat: usize, mats: &Mats) {
        if self.dressed == Some(seat) {
            return;
        }
        self.dressed = Some(seat);
        let s = seat % 4;
        ctx.set_mesh3d(self.ball.node, None, Some(mats.balls[s]));
        ctx.set_mesh3d(self.trail.node, None, Some(mats.glows[s]));
        ctx.set_mesh3d(self.ring.node, None, Some(mats.glows[s]));
        for d in &self.dots {
            ctx.set_mesh3d(d.node, None, Some(mats.glows[s]));
        }
    }

    /// Nothing of the lane's moving parts shows (the pack's menu).
    pub fn hide(&mut self, ctx: &mut Ctx) {
        for t in self.pins.iter_mut().chain(self.dots.iter_mut()) {
            t.show(ctx, false);
        }
        for t in [
            &mut self.ball,
            &mut self.trail,
            &mut self.sweep,
            &mut self.ring,
        ] {
            t.show(ctx, false);
        }
    }

    /// The pins, as the physics has them; the sweep (`sweep`: its clock in
    /// the sweep, and whether the rack is reset) clears and drops them.
    pub fn pins(&mut self, ctx: &mut Ctx, lane: &Lane, sweep: Option<(f32, bool)>, time: f32) {
        let cx = LANE_X[self.side];
        let (bar_d, lift) = match sweep {
            Some((t, _)) if t < 0.35 => (17.75, 1.0 - t / 0.35),
            Some((t, _)) if t < 1.0 => (17.75 + (t - 0.35) / 0.65 * 1.55, 0.0),
            Some((t, _)) => (19.3, ((t - 1.15) / 0.4).clamp(0.0, 1.0)),
            None => (17.75, 1.0),
        };
        if sweep.is_some() && lift < 0.99 {
            self.sweep
                .place(ctx, Tf3::at(cx, 0.08 + lift * 0.55, -bar_d));
        } else {
            self.sweep.show(ctx, false);
        }
        let clearing = sweep.is_some_and(|(t, _)| t < 1.0);
        let reset = sweep.is_some_and(|(_, r)| r);
        let drop = match sweep {
            Some((t, true)) if t >= 1.0 => 1.0 - smooth((t - 1.0) / 0.45),
            _ => 0.0,
        };
        for (i, pin) in lane.pins.iter().enumerate() {
            let swept = clearing
                && sweep.is_some_and(|(t, _)| t > 0.35)
                && bar_d > pin.pos.y - 0.1
                && (!pin.standing || reset);
            if pin.gone || swept {
                self.pins[i].show(ctx, false);
                continue;
            }
            let f = smooth(pin.fall);
            // Falling: tipped over towards the way it was knocked (sideways
            // by `tip`, back towards the pit by `back`), about its base.
            let dir = Vec3::new(pin.tip * (1.0 - pin.back), 0.0, -pin.back).normalize_or(Vec3::X);
            let axis = Vec3::Y.cross(dir).normalize_or(Vec3::Z);
            let wobble = Quat::from_rotation_z(pin.wobble * 0.12 * (time * 28.0).sin());
            let rot = Quat::from_axis_angle(axis, f * std::f32::consts::FRAC_PI_2) * wobble;
            // Lying down, its side is on the deck (lifted by its radius).
            let pos = Vec3::new(cx + pin.pos.x, f * 0.05 + drop * 0.6, -pin.pos.y);
            self.pins[i].place(
                ctx,
                Tf3 {
                    pos,
                    rot,
                    scale: Vec3::ONE,
                },
            );
        }
    }

    /// The ball where the lane's frame has it (`hands`: the holding
    /// bowler's avatar hands, left and right, as drawn last frame).
    pub fn ball(&mut self, ctx: &mut Ctx, at: BallAt, hands: [Option<Vec3>; 2], dt: f32) {
        let side = self.side;
        let rack = Vec3::new(LANE_X[side] * 0.13, 0.66, 0.92);
        // Which hand holds it: the one moving more (the swinging one), both
        // when they're together (cradling it).
        for k in 0..2 {
            let v = match (hands[k], self.last_hands[k]) {
                (Some(a), Some(b)) => (a - b).length() / dt.max(1e-3),
                _ => 0.0,
            };
            self.hand_speed[k] += (v - self.hand_speed[k]) * (dt * 8.0).min(1.0);
        }
        self.last_hands = hands;
        if !matches!(at, BallAt::Held(..)) && self.attached.take().is_some() {
            ctx.detach3d(self.ball.node);
            self.ball.tf = None;
        }
        match at {
            BallAt::Hidden => {
                self.ball.show(ctx, false);
                self.trail.show(ctx, false);
                self.left_hand_at = None;
                self.hand = None;
            }
            BallAt::Rack => {
                self.picked = 0.0;
                self.ball_at = rack;
                self.ball.place(ctx, Tf3::at_v(rack));
                self.trail.show(ctx, false);
                self.left_hand_at = None;
                self.hand = None;
            }
            BallAt::Held(seat, hand) => {
                // In the hand the engine draws: attached to it (no lag), under
                // the palm; held in both, between them (from the right hand).
                let right = hand.unwrap_or(true);
                let offset = if hand.is_some() {
                    Vec3::new(0.0, -0.075, 0.0)
                } else {
                    Vec3::new(-0.09, -0.05, 0.0)
                };
                if self.attached != Some((seat, right)) {
                    ctx.attach3d_hand(self.ball.node, seat, right, offset);
                    self.attached = Some((seat, right));
                    self.ball.tf = None;
                }
                self.ball.show(ctx, true);
                let at = hands[right as usize]
                    .map(|p| p + offset)
                    .unwrap_or(self.ball_at);
                self.ball_at = at;
                self.left_hand_at = Some(at);
                self.trail.show(ctx, false);
            }
            BallAt::Rolling {
                pos,
                turn,
                vel,
                gutter,
                since,
            } => {
                let lane = on_lane(
                    side,
                    pos.x,
                    pos.y,
                    BALL_R - if gutter { 0.075 } else { 0.0 },
                );
                let from = self.left_hand_at.unwrap_or(lane);
                let k = smooth(since / LAY_DOWN);
                let p = from.lerp(lane, k);
                self.ball_at = p;
                // End over end down the lane, side roll for the hook.
                let rot = Quat::from_rotation_z(-turn.x) * Quat::from_rotation_x(-turn.y);
                self.ball.place(
                    ctx,
                    Tf3 {
                        pos: p,
                        rot,
                        scale: Vec3::ONE,
                    },
                );
                let speed = vel.length();
                if k >= 1.0 && !gutter && speed > 0.5 {
                    // The trail behind it along its way, longer when fast.
                    let heading = Quat::from_rotation_y(-(vel.x).atan2(vel.y));
                    let len = (speed * 0.35).clamp(0.5, 2.6);
                    let tp = Vec3::new(p.x, 0.004, p.z + 0.02);
                    self.trail.place(
                        ctx,
                        Tf3 {
                            pos: tp,
                            rot: heading,
                            scale: Vec3::new(1.0, 1.0, len),
                        },
                    );
                } else {
                    self.trail.show(ctx, false);
                }
            }
        }
    }

    /// The aim dots marching down the lane from the ball's spot the way
    /// the bowler faces (a guide, not a path), or none.
    pub fn dots(&mut self, ctx: &mut Ctx, aim: Option<(f32, f32)>, time: f32) {
        let n = self.dots.len();
        for (k, dot) in self.dots.iter_mut().enumerate() {
            let Some((x0, heading)) = aim else {
                dot.show(ctx, false);
                continue;
            };
            let u = ((k as f32 + time * 1.2) % n as f32) / n as f32;
            let d = 0.8 + u * 15.5;
            let x = x0 + heading.tan() * d;
            let s = 0.7 + 0.6 * (1.0 - u);
            dot.place(
                ctx,
                Tf3 {
                    pos: on_lane(self.side, x, d, 0.004),
                    rot: Quat::IDENTITY,
                    scale: Vec3::splat(s),
                },
            );
        }
    }

    /// The glow ring at the bowler's feet while it's their go (or none).
    pub fn ring(&mut self, ctx: &mut Ctx, at: Option<Vec3>, time: f32) {
        match at {
            Some(p) => {
                let pulse = 1.0 + 0.05 * (time * 3.0).sin();
                self.ring.place(
                    ctx,
                    Tf3 {
                        pos: p + Vec3::Y * 0.006,
                        rot: Quat::IDENTITY,
                        scale: Vec3::splat(pulse),
                    },
                );
            }
            None => self.ring.show(ctx, false),
        }
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// An inset's frame on screen: a white border round `size` (px) and a dark
/// tab under it for its label.
pub fn inset_frame(size: Vec2) -> dadtainment_sdk::Shape {
    let mut s = dadtainment_sdk::Shape::new();
    let (w, h) = (size.x * 0.5, size.y * 0.5);
    let e = 5.0;
    let white = Color::WHITE;
    for (a, b) in [
        (Vec2::new(-w, h), Vec2::new(w, h)),
        (Vec2::new(-w, -h), Vec2::new(w, -h)),
        (Vec2::new(-w, -h), Vec2::new(-w, h)),
        (Vec2::new(w, -h), Vec2::new(w, h)),
    ] {
        s.line(a, b, e, white);
    }
    s.rounded_rect(
        Vec2::new(0.0, -h - 30.0),
        Vec2::new(size.x, 50.0),
        10.0,
        Color::srgba(0.0, 0.0, 0.0, 0.7),
        Color::srgba(0.0, 0.0, 0.0, 0.7),
    );
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::Lane;

    #[test]
    fn a_racked_lane_stands_its_pins_on_the_deck() {
        let lane = Lane::default();
        for p in &lane.pins {
            let w = on_lane(0, p.pos.x, p.pos.y, 0.0);
            assert!(w.z < -18.0 && w.z > -19.2);
        }
    }
}
