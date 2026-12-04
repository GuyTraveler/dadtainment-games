//! Table tennis in 3D: the paddles, the ball and its shadow, the friendly
//! computer player, and the cameras. The rally itself (the ball's flight,
//! spin, bounces, the swing-to-hit) is pong.rs's, unchanged; this draws it
//! in the rec room (world.rs) and puts each paddle in its player's avatar's
//! hand (the hand is pinned to the paddle, so what the game hits with is
//! what's drawn).
//!
//! Room frame (pong.rs): `u` across (Red's right), `d` along (Red's end at
//! -HALF_LEN), `h` above the table's top. World: x = TT_X + u, y =
//! TABLE_TOP + h, z = -d. Red's camera is behind Red's end looking -Z,
//! Blue's behind Blue's looking +Z.

use dadtainment_sdk::scene3d::{Camera3, Grip, Limb, LimbPin, Mesh3, Quat, Tf3, Vec3};
use dadtainment_sdk::{Color, Ctx, Node, Vec2};

use crate::mesh::{self, tint};
use crate::world::{Mats, TABLE_TOP, TT_X, World};

/// The ball drawn a little bigger than true (0.02 m) so it reads on a TV
/// across the room.
const BALL_SHOW: f32 = 0.04;
/// The paddle drawn this much bigger than true (a 15 cm blade).
const PADDLE_SHOW: f32 = 1.35;
/// From the blade's centre to the palm on the handle (m, before scaling).
const HANDLE: f32 = 0.115;

pub fn to_world(u: f32, d: f32, h: f32) -> Vec3 {
    Vec3::new(TT_X + u, TABLE_TOP + h, -d)
}

/// The facing of a player (or the computer) at `side`'s end: towards the
/// other end.
pub fn facing(side: usize) -> Quat {
    if side == 0 {
        Quat::IDENTITY
    } else {
        Quat::from_rotation_y(std::f32::consts::PI)
    }
}

/// `side`'s camera: behind and above their end, looking down the table
/// (the style still's framing), centred on the player: `follow` is where
/// they stand across (m, room frame), so they're in the middle of their
/// half, never against the divider.
pub fn camera(side: usize, solo: bool, follow: f32) -> Camera3 {
    let s = if side == 0 { 1.0 } else { -1.0 };
    let (pos, look, fov) = if solo {
        (
            Vec3::new(0.35 * s + follow * 0.8, 2.75, 4.9 * s),
            Vec3::new(-0.05 * s + follow * 0.35, 0.55, -1.5 * s),
            44.0,
        )
    } else {
        (
            Vec3::new(follow, 2.7, 5.1 * s),
            Vec3::new(follow * 0.45, 0.55, -1.5 * s),
            48.0,
        )
    };
    let o = Vec3::new(TT_X, 0.0, 0.0);
    Camera3 {
        fov_y_deg: fov,
        ..Camera3::looking_at(o + pos, o + look)
    }
}

struct Paddle3 {
    group: Node,
    blade: Node,
}

/// The computer player: a friendly round robot in cream and teal (not a
/// player's colour) on a wheeled base, its face lit, one arm to its
/// paddle.
struct Bot3 {
    group: Node,
    arm: Node,
    on: bool,
}

pub struct Table3d {
    paddles: [Paddle3; 2],
    ball: Node,
    shadow: Node,
    bot: Bot3,
    shown: bool,
    rubber: [dadtainment_sdk::scene3d::MaterialId; 2],
}

impl Table3d {
    pub fn new(ctx: &mut Ctx, world: &World) -> Table3d {
        let m: &Mats = &world.mats;
        let w = Color::WHITE;
        // The blade (a disc facing along the table) and its handle below.
        let blade_mesh = ctx.mesh3d(&tint(Mesh3::cylinder(0.075, 0.012, 24), w));
        let handle_mesh = ctx.mesh3d(&mesh::slab(Vec3::new(0.026, 0.1, 0.022), Vec2::ONE, w));
        let face = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        let paddles = [0usize, 1].map(|side| {
            let group = ctx.spawn3d(None, None, None, Tf3::IDENTITY);
            let blade = ctx.spawn3d(
                Some(blade_mesh),
                Some(m.rubber[side]),
                Some(group),
                Tf3::at(0.0, 0.0, 0.006).rotated(face),
            );
            ctx.spawn3d(
                Some(handle_mesh),
                Some(m.handle),
                Some(group),
                Tf3::at(0.0, -0.11, 0.0),
            );
            ctx.set_visible(group, false);
            Paddle3 { group, blade }
        });
        let ball_mesh = ctx.mesh3d(&tint(Mesh3::sphere(BALL_SHOW, 16, 10), w));
        let ball = ctx.spawn3d(Some(ball_mesh), Some(m.tt_ball), None, Tf3::IDENTITY);
        let shadow_mesh = ctx.mesh3d(&mesh::disc(1.0, 20, Color::srgb(0.35, 0.33, 0.3), w));
        let shadow = ctx.spawn3d(Some(shadow_mesh), Some(m.shadow), None, Tf3::IDENTITY);
        for n in [ball, shadow] {
            ctx.set_visible(n, false);
        }
        let bot = Bot3::new(ctx, m);
        Table3d {
            paddles,
            ball,
            shadow,
            bot,
            shown: false,
            rubber: [m.rubber[0], m.rubber[1]],
        }
    }

    /// Everything of the table's moving parts on (in play) or off.
    pub fn show(&mut self, ctx: &mut Ctx, on: bool) {
        if self.shown == on {
            return;
        }
        self.shown = on;
        for p in &self.paddles {
            ctx.set_visible(p.group, on);
        }
        if !on {
            for n in [self.ball, self.shadow] {
                ctx.set_visible(n, false);
            }
            self.bot(ctx, None);
        }
    }

    /// `side`'s paddle: its blade's centre at `at` (room frame, world
    /// coordinates), turned `turn` on its owner's screen (0: handle down);
    /// the computer's in black rubber. Returns where the palm holds it.
    pub fn paddle(
        &mut self,
        ctx: &mut Ctx,
        side: usize,
        at: Vec3,
        turn: f32,
        cpu: bool,
        mats: &Mats,
        reach: Option<(Vec3, f32)>,
    ) -> Vec3 {
        // In the player's own frame their camera is behind them (+Z): the
        // screen's turn is a turn about that axis.
        let rot = facing(side) * Quat::from_rotation_z(turn);
        // Drawn within the arm's reach of the shoulder that holds it (the
        // game's paddle can be further than the avatar's arm: the drawn one
        // stays in the hand).
        let grip = rot * Vec3::new(0.0, -HANDLE * PADDLE_SHOW, 0.0);
        let at = match reach {
            Some((shoulder, len)) => {
                let palm = at + grip;
                let d = palm - shoulder;
                if d.length() > len {
                    shoulder + d.normalize() * len - grip
                } else {
                    at
                }
            }
            None => at,
        };
        let p = &self.paddles[side];
        ctx.set_transform3d(
            p.group,
            Tf3 {
                pos: at,
                rot,
                scale: Vec3::splat(PADDLE_SHOW),
            },
        );
        let want = if cpu {
            mats.rubber_cpu
        } else {
            mats.rubber[side]
        };
        if self.rubber[side] != want {
            self.rubber[side] = want;
            ctx.set_mesh3d(p.blade, None, Some(want));
        }
        at + grip
    }

    /// Pins a player's paddle hand to the handle (`hand`: 1 the right).
    pub fn hold(ctx: &mut Ctx, slot: usize, hand: usize, palm: Vec3, side: usize) {
        let limb = if hand == 1 {
            Limb::RightHand
        } else {
            Limb::LeftHand
        };
        let normal = facing(side) * Vec3::Z;
        ctx.avatar_limb(
            slot,
            limb,
            Some(&LimbPin {
                target: palm,
                normal,
                weight: 1.0,
                grip: Grip::Hold,
                blend: 0.0,
            }),
        );
        let other = if hand == 1 {
            Limb::LeftHand
        } else {
            Limb::RightHand
        };
        ctx.avatar_limb(slot, other, None);
    }

    /// Lets go of a player's hands (they left, or the game ended).
    pub fn release(ctx: &mut Ctx, slot: usize) {
        ctx.avatar_limb(slot, Limb::LeftHand, None);
        ctx.avatar_limb(slot, Limb::RightHand, None);
    }

    /// The ball (None: not in play) and its soft shadow on the table or
    /// the floor under it.
    pub fn ball(&mut self, ctx: &mut Ctx, at: Option<(Vec3, f32)>) {
        match at {
            Some((p, ground_y)) => {
                ctx.set_visible(self.ball, true);
                ctx.set_transform3d(self.ball, Tf3::at_v(p));
                let height = (p.y - ground_y).max(0.0);
                let r = 0.045 + height * 0.04;
                ctx.set_visible(self.shadow, true);
                ctx.set_transform3d(
                    self.shadow,
                    Tf3 {
                        pos: Vec3::new(p.x, ground_y + 0.003, p.z),
                        rot: Quat::IDENTITY,
                        scale: Vec3::new(r, 1.0, r),
                    },
                );
            }
            None => {
                ctx.set_visible(self.ball, false);
                ctx.set_visible(self.shadow, false);
            }
        }
    }

    /// The computer player at `side`'s end, standing at `body` (world),
    /// its arm to `palm`; None: not playing.
    pub fn bot(&mut self, ctx: &mut Ctx, at: Option<(usize, Vec3, Vec3)>) {
        match at {
            Some((side, body, palm)) => {
                if !self.bot.on {
                    self.bot.on = true;
                    ctx.set_visible(self.bot.group, true);
                    ctx.set_visible(self.bot.arm, true);
                }
                let t = ctx.time();
                let bob = 0.015 * (t * 2.2).sin();
                // Built facing +Z: turned to face down the table.
                let rot = facing(side) * Quat::from_rotation_y(std::f32::consts::PI);
                ctx.set_transform3d(
                    self.bot.group,
                    Tf3 {
                        pos: body + Vec3::Y * bob,
                        rot,
                        scale: Vec3::ONE,
                    },
                );
                // The arm from the shoulder on its paddle's side to the
                // paddle's handle.
                let right = rot * Vec3::X;
                let toward = if (palm - body).dot(right) >= 0.0 {
                    1.0
                } else {
                    -1.0
                };
                let shoulder = body + right * (0.26 * toward) + Vec3::Y * (1.12 + bob);
                let d = palm - shoulder;
                let len = d.length().max(0.05);
                let rot = Quat::from_rotation_arc(Vec3::Y, d / len);
                ctx.set_transform3d(
                    self.bot.arm,
                    Tf3 {
                        pos: shoulder,
                        rot,
                        scale: Vec3::new(1.0, len, 1.0),
                    },
                );
            }
            None => {
                if self.bot.on {
                    self.bot.on = false;
                    ctx.set_visible(self.bot.group, false);
                    ctx.set_visible(self.bot.arm, false);
                }
            }
        }
    }
}

impl Bot3 {
    fn new(ctx: &mut Ctx, m: &Mats) -> Bot3 {
        let w = Color::WHITE;
        let group = ctx.spawn3d(None, None, None, Tf3::IDENTITY);
        let part = |ctx: &mut Ctx, mesh: Mesh3, mat, tf: Tf3| {
            let id = ctx.mesh3d(&mesh);
            ctx.spawn3d(Some(id), Some(mat), Some(group), tf);
        };
        // Built facing +Z (towards whoever it plays).
        part(
            ctx,
            tint(Mesh3::cylinder(0.3, 0.16, 24), w),
            m.bot_trim,
            Tf3::IDENTITY,
        );
        part(
            ctx,
            tint(Mesh3::cylinder(0.05, 0.6, 10), w),
            m.chrome,
            Tf3::at(0.0, 0.16, 0.0),
        );
        part(
            ctx,
            tint(Mesh3::sphere(0.3, 24, 16), w),
            m.bot_shell,
            Tf3::at(0.0, 1.0, 0.0).scaled_xyz(Vec3::new(1.0, 1.1, 0.9)),
        );
        part(
            ctx,
            tint(Mesh3::cylinder(0.31, 0.05, 24), w),
            m.bot_trim,
            Tf3::at(0.0, 0.93, 0.0),
        );
        part(
            ctx,
            tint(Mesh3::sphere(0.21, 20, 14), w),
            m.bot_shell,
            Tf3::at(0.0, 1.52, 0.0),
        );
        // Its face: a dark visor with glowing eyes and a smile.
        part(
            ctx,
            tint(Mesh3::sphere(0.165, 18, 12), w),
            m.bot_face,
            Tf3::at(0.0, 1.53, 0.07).scaled_xyz(Vec3::new(1.0, 0.75, 0.9)),
        );
        let eye = tint(Mesh3::sphere(0.026, 10, 8), w);
        for x in [-0.06f32, 0.06] {
            part(ctx, eye.clone(), m.glows[3], Tf3::at(x, 1.565, 0.215));
        }
        for k in 0..5 {
            let a = (k as f32 - 2.0) * 0.32;
            part(
                ctx,
                tint(Mesh3::sphere(0.012, 8, 6), w),
                m.glows[3],
                Tf3::at(a.sin() * 0.07, 1.495 - a.cos() * 0.025 + 0.025, 0.21),
            );
        }
        part(
            ctx,
            tint(Mesh3::sphere(0.035, 10, 8), w),
            m.bot_trim,
            Tf3::at(0.0, 1.78, 0.0),
        );
        part(
            ctx,
            tint(Mesh3::cylinder(0.008, 0.1, 6), w),
            m.chrome,
            Tf3::at(0.0, 1.7, 0.0),
        );
        // The other arm resting at its side.
        part(
            ctx,
            tint(Mesh3::cylinder(0.035, 0.42, 10), w),
            m.bot_trim,
            Tf3::at(0.27, 1.12, 0.0).rotated(Quat::from_rotation_z(2.75)),
        );
        // The paddle arm: a unit-long tube along +Y, stretched each frame.
        let arm_mesh = ctx.mesh3d(&tint(Mesh3::cylinder(0.035, 1.0, 10), w));
        let arm = ctx.spawn3d(Some(arm_mesh), Some(m.bot_trim), None, Tf3::IDENTITY);
        ctx.set_visible(group, false);
        ctx.set_visible(arm, false);
        Bot3 {
            group,
            arm,
            on: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_camera_looks_down_the_table_from_its_own_end() {
        for side in 0..2 {
            for solo in [false, true] {
                let c = camera(side, solo, 0.0);
                let ahead = c.rot * -Vec3::Z;
                let s = if side == 0 { -1.0 } else { 1.0 };
                assert!(ahead.z * s > 0.8, "side {side}: looks along the table");
                // The table's middle is on screen.
                assert!(
                    c.project(to_world(0.0, 0.0, 0.0), Vec2::new(1920.0, 1080.0))
                        .is_some()
                );
            }
        }
    }

    #[test]
    fn a_player_faces_the_far_end() {
        assert!((facing(0) * -Vec3::Z).z < -0.99);
        assert!((facing(1) * -Vec3::Z).z > 0.99);
    }
}
