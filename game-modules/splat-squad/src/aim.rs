//! Aiming with the body: turning the torso on the spot points the throw
//! across the whole town, left to right (the SDK's `Turning`, one per
//! seat, calibrated as the countdown starts, as in Lily Hop and Mech
//! City). How hard the throw is still says how far: a soft one lands on
//! the plaza, a big one reaches the walls and climbs them.
//!
//! - **The turn to a direction:** a turn of [`FULL_TURN_DEGREES`] (1.0
//!   from `Turning`) aims [`YAW_MAX`] radians off straight, about the side
//!   buildings; a quarter turn the main building's corner. `Turning`
//!   smooths it and keeps a small dead zone, so standing facing the TV
//!   aims straight at the main building.
//! - **Held through the throw:** a pitch twists the torso (back on the
//!   wind-up, round on the release), which a turn reader would read as an
//!   aim. So while an arm is wound up, the aim is the one from just before
//!   the wind-up began, and it stays a moment after the release.
//! - **A little aim assist:** the throw is pulled towards the nearest grey
//!   in the aimed direction (within [`ASSIST_CONE`]), mostly in direction
//!   and partly in distance: every throw brings colour back somewhere.
//!
//! [`FULL_TURN_DEGREES`]: dadtainment_sdk::turn::FULL_TURN_DEGREES

use dadtainment_sdk::scene3d::Vec3;
use dadtainment_sdk::{Body, Turning, Vec2};

use crate::fx::{CLIMB, RANGE_MIN, RANGE_SPAN, throw_target};
use crate::paint::PaintWorld;

/// Radians of aim per unit of turn, and the most.
pub const YAW_PER_TURN: f32 = 1.15;
pub const YAW_MAX: f32 = 1.15;
/// The assist looks this far either side of the aim (radians), pulls the
/// direction this share of the way to the grey it found, and the power
/// this share.
pub const ASSIST_CONE: f32 = 0.24;
const ASSIST_YAW: f32 = 0.8;
const ASSIST_POWER: f32 = 0.55;
/// Grey this close to the player's feet isn't a target (metres).
const ASSIST_NEAR: f32 = 3.0;
/// A grey block counts as reachable if a throw at it lands this close.
const REACH_SLOP: f32 = 1.4;
/// The aim held through a throw: from this long before the wind-up, until
/// this long after the arm is down again.
const HOLD_BEFORE: f32 = 0.35;
const HOLD_AFTER: f32 = 0.5;
/// A power for the aim indicator before a player has thrown.
pub const REF_POWER: f32 = 0.6;

/// A turn (-1 .. 1) to an aim (radians, + to the right).
pub fn turn_to_yaw(turn: f32) -> f32 {
    (turn * YAW_PER_TURN).clamp(-YAW_MAX, YAW_MAX)
}

/// One player's aim.
#[derive(Clone, Debug)]
pub struct Aim {
    turning: Turning,
    /// The turn now (-1 .. 1), smoothed.
    pub turn: f32,
    /// Recent turns (time, turn), newest last.
    hist: Vec<(f32, f32)>,
    /// The aim held through a throw.
    held: Option<f32>,
    wound_at: f32,
    /// How hard this player throws (smoothed): where the indicator shows.
    pub power: f32,
}

impl Default for Aim {
    fn default() -> Self {
        Aim {
            turning: Turning::new(),
            turn: 0.0,
            hist: Vec::with_capacity(48),
            held: None,
            wound_at: -10.0,
            power: REF_POWER,
        }
    }
}

impl Aim {
    /// They face the TV now (the countdown): their neutral, aim straight.
    pub fn calibrate(&mut self, b: &Body) {
        self.turning.calibrate(b);
        self.turn = 0.0;
        self.hist.clear();
        self.held = None;
    }

    /// A new frame at time `t`: the body (if seen) and whether an arm is
    /// wound up for a throw.
    pub fn update(&mut self, body: Option<&Body>, t: f32, dt: f32, winding: bool) {
        if let Some(b) = body {
            self.turn = self.turning.update(b, dt);
        }
        self.record(t, winding);
    }

    /// Autoplay: the bot's own turn.
    pub fn steer(&mut self, turn: f32, t: f32, winding: bool) {
        self.turn = turn.clamp(-1.0, 1.0);
        self.record(t, winding);
    }

    fn record(&mut self, t: f32, winding: bool) {
        if self.hist.len() == self.hist.capacity() {
            self.hist.remove(0);
        }
        self.hist.push((t, self.turn));
        if winding {
            if self.held.is_none() {
                self.held = Some(self.turn_at(t - HOLD_BEFORE));
            }
            self.wound_at = t;
        } else if self.held.is_some() && t - self.wound_at > HOLD_AFTER {
            self.held = None;
        }
    }

    /// The turn about time `t` (the oldest kept if before them all).
    fn turn_at(&self, t: f32) -> f32 {
        self.hist
            .iter()
            .rev()
            .find(|(ht, _)| *ht <= t + 1e-4)
            .or(self.hist.first())
            .map_or(self.turn, |h| h.1)
    }

    /// The aim (radians, + to the right): held through a throw.
    pub fn yaw(&self) -> f32 {
        turn_to_yaw(self.held.unwrap_or(self.turn))
    }

    /// Held through a throw just now.
    pub fn holding(&self) -> bool {
        self.held.is_some()
    }

    /// A throw went off at `power`: the indicator follows how hard they throw.
    pub fn thrown(&mut self, power: f32) {
        self.power += (power - self.power) * 0.35;
    }
}

/// Where a throw goes, after the assist.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub target: Vec3,
    pub yaw: f32,
    pub power: f32,
    /// The grey it was pulled towards, if any.
    pub grey: Option<Vec3>,
}

/// The power that lands a throw from `hand` on `at` (on a wall: that high
/// up it).
fn power_for(hand: Vec3, at: Vec3, vertical: bool) -> f32 {
    let d = Vec2::new(at.x - hand.x, at.z - hand.z).length();
    let range = if vertical {
        d + (at.y - 1.0).max(0.0) / CLIMB
    } else {
        d
    };
    ((range - RANGE_MIN) / RANGE_SPAN).clamp(0.0, 1.0)
}

/// A throw from `hand` (by a player standing at `spot`) aimed `yaw` at
/// `power`, pulled towards the nearest grey in that direction.
pub fn resolve(spot: Vec3, hand: Vec3, yaw: f32, power: f32, world: &PaintWorld) -> Shot {
    let surfaces = &world.surfaces;
    let mut best: Option<(f32, f32, f32, Vec3)> = None;
    for (surf, c) in world.greys.grey_blocks() {
        let d = c - spot;
        if Vec2::new(d.x, d.z).length() < ASSIST_NEAR {
            continue;
        }
        let by = d.x.atan2(-d.z);
        let off = (by - yaw).abs();
        if off > ASSIST_CONE {
            continue;
        }
        let bp = power_for(hand, c, surfaces[surf].vertical);
        let score = off / ASSIST_CONE + (bp - power).abs() * 1.5;
        if best.is_some_and(|b| score >= b.0) {
            continue;
        }
        // Reachable: a throw straight at it lands there (not on a wall in
        // front of it, not under a building).
        if throw_target(hand, by, bp, surfaces).distance(c) > REACH_SLOP {
            continue;
        }
        best = Some((score, by, bp, c));
    }
    match best {
        Some((_, by, bp, c)) => {
            let (y, p) = (
                yaw + (by - yaw) * ASSIST_YAW,
                power + (bp - power) * ASSIST_POWER,
            );
            Shot {
                target: throw_target(hand, y, p, surfaces),
                yaw: y,
                power: p,
                grey: Some(c),
            }
        }
        None => Shot {
            target: throw_target(hand, yaw, power, surfaces),
            yaw,
            power,
            grey: None,
        },
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::level::Kind;
    use crate::paint::{Stamps, pack};
    use crate::town::PLAYER_Z;
    use dadtainment_sdk::landmark as lm;
    use dadtainment_sdk::protocol::LANDMARKS;

    /// Gaussian noise (Box-Muller over a fixed-seed LCG).
    pub struct Noise(pub u64);
    impl Noise {
        fn uniform(&mut self) -> f32 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((self.0 >> 40) as f32 + 0.5) / (1u64 << 24) as f32
        }
        pub fn gauss(&mut self, sigma: f32) -> f32 {
            let (u, v) = (self.uniform(), self.uniform());
            (-2.0 * u.ln()).sqrt() * (std::f32::consts::TAU * v).cos() * sigma
        }
    }

    /// A body (metres, facing the camera, the player's left at -x as in
    /// the mirrored picture) turned `degrees` to its own right, projected
    /// flat at `scale` world units a metre (a grown-up near the phone about
    /// 400, a small child at the back of the room about 180): what goes
    /// behind the body is seen less. `wide`: shoulder half width. `noise`:
    /// the phone's jitter (0.03 torso lengths) and visibility noise.
    /// `right_wrist`: where the right hand is (metres, unturned), else by
    /// the side.
    pub fn turned(
        degrees: f32,
        scale: f32,
        wide: f32,
        noise: Option<&mut Noise>,
        right_wrist: Option<[f32; 3]>,
    ) -> Body {
        let a = degrees.to_radians();
        let points: Vec<(usize, [f32; 3])> = vec![
            (lm::NOSE, [0.0, 1.62, 0.11]),
            (lm::LEFT_EAR, [-0.075, 1.64, 0.0]),
            (lm::RIGHT_EAR, [0.075, 1.64, 0.0]),
            (lm::LEFT_SHOULDER, [-wide, 1.42, 0.0]),
            (lm::RIGHT_SHOULDER, [wide, 1.42, 0.0]),
            (lm::LEFT_ELBOW, [-wide - 0.05, 1.15, 0.0]),
            (lm::RIGHT_ELBOW, [wide + 0.05, 1.15, 0.0]),
            (lm::LEFT_WRIST, [-wide - 0.03, 0.9, 0.05]),
            (
                lm::RIGHT_WRIST,
                right_wrist.unwrap_or([wide + 0.03, 0.9, 0.05]),
            ),
            (lm::LEFT_HIP, [-wide * 0.65, 0.92, 0.0]),
            (lm::RIGHT_HIP, [wide * 0.65, 0.92, 0.0]),
            (lm::LEFT_KNEE, [-wide * 0.6, 0.5, 0.02]),
            (lm::RIGHT_KNEE, [wide * 0.6, 0.5, 0.02]),
            (lm::LEFT_ANKLE, [-wide * 0.6, 0.08, 0.0]),
            (lm::RIGHT_ANKLE, [wide * 0.6, 0.08, 0.0]),
        ];
        let mut joints = [[0.0, 0.0, 0.0]; LANDMARKS];
        let mut n = noise;
        let torso = 0.5 * scale;
        for (i, [x, y, z]) in points {
            let (xr, zr) = (x * a.cos() + z * a.sin(), -x * a.sin() + z * a.cos());
            let mut vis = (0.95 + zr.min(0.0) * 6.0).clamp(0.05, 0.95);
            let mut p = [xr * scale, (y - 1.2) * scale];
            if let Some(n) = n.as_deref_mut() {
                p[0] += n.gauss(0.03 * torso);
                p[1] += n.gauss(0.03 * torso);
                vis = (vis + n.gauss(0.12)).clamp(0.0, 1.0);
            }
            joints[i] = [p[0], p[1], vis];
        }
        Body::from_joints(0, joints)
    }

    pub fn world(kind: Kind) -> PaintWorld {
        let mut t = kind.build();
        pack(&mut t.surfaces);
        PaintWorld::new(t.surfaces, t.regions)
    }

    /// A second facing the TV (calibrated on its first pose), then a
    /// second turned `deg`, 30 poses a second: the aim at the end.
    fn aim_after(deg: f32, scale: f32, wide: f32, seed: u64) -> f32 {
        let mut n = Noise(seed);
        let mut aim = Aim::default();
        aim.calibrate(&turned(0.0, scale, wide, Some(&mut n), None));
        let mut t = 0.0;
        for k in 0..60 {
            let d = if k < 30 { 0.0 } else { deg };
            aim.update(
                Some(&turned(d, scale, wide, Some(&mut n), None)),
                t,
                1.0 / 30.0,
                false,
            );
            t += 1.0 / 30.0;
        }
        aim.yaw()
    }

    #[test]
    fn facing_the_tv_aims_at_the_middle_of_the_main_building() {
        let w = world(Kind::Square);
        let spot = Vec3::new(0.0, 0.0, PLAYER_Z);
        let hand = spot + Vec3::new(0.35, 2.0, 0.1);
        for (scale, wide, seed) in [(400.0, 0.2, 1), (180.0, 0.15, 2)] {
            let yaw = aim_after(0.0, scale, wide, seed);
            assert!(yaw.abs() < 0.15, "{scale}: {yaw}");
            let t = throw_target(hand, yaw, REF_POWER, &w.surfaces);
            assert!(
                t.x.abs() < 2.5 && (t.z - -8.0).abs() < 0.1,
                "{scale}: lands at {t}"
            );
        }
    }

    #[test]
    fn turning_aims_left_and_right_across_the_whole_town() {
        let w = world(Kind::Square);
        let spot = Vec3::new(0.0, 0.0, PLAYER_Z);
        let hand = spot + Vec3::new(0.35, 2.0, 0.1);
        for (scale, wide) in [(400.0, 0.2), (180.0, 0.15)] {
            let mut last = 0.0;
            for (k, deg) in [15.0f32, 30.0, 50.0].iter().enumerate() {
                let (r, l) = (
                    aim_after(*deg, scale, wide, 10 + k as u64),
                    aim_after(-*deg, scale, wide, 20 + k as u64),
                );
                assert!(r > last + 0.1, "{scale} at {deg}: {r} after {last}");
                assert!(
                    l < -0.1 && (r + l).abs() < 0.25,
                    "{scale} at {deg}: {r} {l}"
                );
                last = r;
            }
            // A quarter turn reaches the main building's sides; a full one
            // the buildings either side.
            let side = |deg: f32, seed: u64| {
                throw_target(hand, aim_after(deg, scale, wide, seed), 0.75, &w.surfaces)
            };
            let (l30, r30) = (side(-30.0, 31), side(30.0, 32));
            assert!(
                l30.x < -2.5 && r30.x > 2.5,
                "{scale}: a 30 degree turn lands at {l30} / {r30}"
            );
            let (l50, r50) = (side(-50.0, 33), side(50.0, 34));
            assert!(
                l50.x < -7.0 && r50.x > 7.0,
                "{scale}: a 50 degree turn lands at {l50} / {r50}"
            );
        }
    }

    #[test]
    fn the_aim_is_never_the_wrong_way_on_a_noisy_phone() {
        for (scale, wide) in [(400.0, 0.2), (180.0, 0.15)] {
            let mut n = Noise(7);
            let mut aim = Aim::default();
            aim.calibrate(&turned(0.0, scale, wide, Some(&mut n), None));
            let mut t = 0.0;
            // (The countdown: a second or more facing the TV.)
            for deg in [0.0f32, 25.0, -25.0, 40.0, -40.0, 0.0] {
                let (mut wrong, mut off) = (0, 0);
                for k in 0..45 {
                    aim.update(
                        Some(&turned(deg, scale, wide, Some(&mut n), None)),
                        t,
                        1.0 / 30.0,
                        false,
                    );
                    t += 1.0 / 30.0;
                    let y = aim.yaw();
                    if k >= 12 {
                        if deg == 0.0 {
                            off += (y.abs() > 0.15) as u32;
                        } else {
                            wrong += (y * deg < 0.0) as u32;
                        }
                    }
                }
                assert_eq!(wrong, 0, "{scale} at {deg}: aimed the wrong way");
                assert!(
                    off <= 2,
                    "{scale}: facing the TV wandered {off} times (now {})",
                    aim.yaw()
                );
            }
        }
    }

    #[test]
    fn the_aim_holds_through_the_twist_of_a_throw() {
        // Turned 30 degrees right and settled; then a pitch: the hand goes
        // up by the head (wound up), the torso twists back another 25
        // degrees, then whips round to 5 degrees left as it lets go.
        let mut n = Noise(5);
        let mut aim = Aim::default();
        aim.calibrate(&turned(0.0, 300.0, 0.18, Some(&mut n), None));
        let mut t = 0.0;
        let mut frame =
            |deg: f32, wrist: Option<[f32; 3]>, winding: bool, aim: &mut Aim, n: &mut Noise| {
                aim.update(
                    Some(&turned(deg, 300.0, 0.18, Some(n), wrist)),
                    t,
                    1.0 / 30.0,
                    winding,
                );
                t += 1.0 / 30.0;
            };
        for _ in 0..40 {
            frame(30.0, None, false, &mut aim, &mut n);
        }
        let before = aim.yaw();
        assert!(before > 0.3, "{before}");
        // The wind-up starts (a third of a second before it reads wound up).
        for k in 0..10 {
            let f = k as f32 / 10.0;
            frame(
                30.0 + 25.0 * f,
                Some([0.25, 0.9 + 0.8 * f, 0.0]),
                k >= 6,
                &mut aim,
                &mut n,
            );
        }
        for k in 0..6 {
            let f = k as f32 / 6.0;
            frame(
                55.0 - 60.0 * f,
                Some([0.25 - 0.4 * f, 1.7 - 0.6 * f, 0.3]),
                k < 4,
                &mut aim,
                &mut n,
            );
        }
        let at_release = aim.yaw();
        assert!(
            (at_release - before).abs() < 0.12,
            "held {before} -> {at_release}"
        );
        // A moment later, facing 30 degrees again: the aim follows the body.
        for _ in 0..30 {
            frame(30.0, None, false, &mut aim, &mut n);
        }
        assert!(!aim.holding());
        assert!((aim.yaw() - before).abs() < 0.15);
    }

    #[test]
    fn the_assist_pulls_towards_the_nearest_grey_in_the_aimed_direction() {
        let mut w = world(Kind::Square);
        let spot = Vec3::new(0.0, 0.0, PLAYER_Z);
        let hand = spot + Vec3::new(0.35, 2.0, 0.1);
        // All grey: a throw lands about where it's aimed.
        let s = resolve(spot, hand, 0.1, 0.6, &w);
        let raw = throw_target(hand, 0.1, 0.6, &w.surfaces);
        assert!(
            s.grey.is_some() && s.target.distance(raw) < 1.5,
            "{} vs {raw}",
            s.target
        );
        // Colour the middle of the hall and the plaza in front of it: a
        // throw aimed there is pulled out to grey nearby, never further
        // than the cone.
        let mut out = Stamps::default();
        for x in [-2.0f32, 0.0, 2.0] {
            for (y, z) in [
                (1.5f32, -7.95f32),
                (4.5, -7.95),
                (7.5, -7.95),
                (0.0, -4.0),
                (0.0, -1.0),
            ] {
                let n = if z < -7.9 { Vec3::Z } else { Vec3::Y };
                w.seed_splat_at(&mut out, Vec3::new(x, y, z), n, 2.0);
            }
        }
        let s = resolve(spot, hand, 0.0, 0.6, &w);
        let g = s.grey.expect("grey within reach");
        let gy = (g.x - spot.x).atan2(-(g.z - spot.z));
        assert!(gy.abs() <= ASSIST_CONE + 1e-3, "{gy}");
        assert!(s.yaw.abs() > 0.02, "pulled off the middle: {}", s.yaw);
        // Nothing grey left: the throw goes where it's aimed.
        w.greys.restore_all();
        let s = resolve(spot, hand, 0.3, 0.6, &w);
        assert!(s.grey.is_none());
        assert_eq!(s.target, throw_target(hand, 0.3, 0.6, &w.surfaces));
    }
}
