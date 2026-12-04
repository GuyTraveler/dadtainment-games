//! The top-out: a mantle over the lip onto the summit, as a climber does
//! it. Both hands on the lip; press up until the chest is over them; lean
//! in over the lip and put a knee (the right foot) up onto it; bring the
//! left foot up onto the top, then the right under the body, low, the
//! hands still pressing on the top; only then let go and stand up. At
//! least two limbs are on the rock every frame (never a float). Pure: the
//! game drives the engine's pins with it and the test checks every frame.

use dadtainment_sdk::scene3d::Vec3;

use crate::body::Dims;

/// The phases' ends (s): press, knee up, feet up (crouched on the top,
/// the hands let go), stand.
pub const PRESS: f32 = 0.8;
pub const KNEE: f32 = 1.6;
pub const STEP: f32 = 2.35;
pub const STAND: f32 = 2.95;

/// A frame of the mantle (world space).
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    /// The body's placement (the feet's root) and its lean in (rad).
    pub pos: Vec3,
    pub lean: f32,
    /// The hands on the lip (open, pressing), None once let go.
    pub hands: [Option<Vec3>; 2],
    /// The feet: on the face below, on the lip, then on the top.
    pub feet: [Option<Vec3>; 2],
    /// The limbs on their way somewhere (LIMB_* order): off the rock in
    /// between, as a moving limb is.
    pub moving: [bool; 4],
    /// Standing on top (the pins all off).
    pub done: bool,
}

/// The mantle at `t` s for a body that hangs at `from` (its placement),
/// hands on the lip at `hands` (world), feet on `feet`; the lip's top at
/// `top`, its edge at z `lip_z` (the top runs back toward -z).
/// `back`: how far back from the edge it stands up (a summit 0.2 m, a
/// rest ledge nearer the face above).
pub fn frame(
    d: &Dims,
    t: f32,
    from: Vec3,
    hands: [Vec3; 2],
    feet: [Vec3; 2],
    top: f32,
    lip_z: f32,
    back: f32,
) -> Frame {
    let e = |a: f32, b: f32| {
        let u = ((t - a) / (b - a)).clamp(0.0, 1.0);
        u * u * (3.0 - 2.0 * u)
    };
    let (u1, u2, u3, u4) = (e(0.0, PRESS), e(PRESS, KNEE), e(KNEE, STEP), e(STEP, STAND));
    let x = (hands[0].x + hands[1].x) * 0.5;
    // Press: the body rises until the hips are just under the lip (arms
    // straight down onto it), close in to the face.
    let press = Vec3::new(x, top - d.hip_y - 0.05, lip_z + d.off * 0.8);
    // Knee up: the hips over the lip edge, leaning in over the hands.
    let knee = Vec3::new(x, top - d.hip_y * 0.85, lip_z + 0.02);
    // Feet up: crouched on the top (the hips low, the feet under them),
    // the hands pressing on the top in front.
    let crouch = Vec3::new(x, top + 0.2 - d.hip_y, lip_z - 0.15);
    // Stand: on the top, a step back from the edge.
    let stand = Vec3::new(x, top, lip_z - back);
    let pos = from
        .lerp(press, u1)
        .lerp(knee, u2)
        .lerp(crouch, u3)
        .lerp(stand, u4);
    let lean = (0.12 + 0.18 * u1 + 0.25 * u2) * (1.0 - u4) + 0.04 * u4;
    // The hands press on the lip, sliding back onto the top as the body
    // comes over it.
    let slide = Vec3::new(0.0, 0.01 * u3, -0.14 * u3);
    let hands_on = t < STEP;
    // The feet walk up the face as the body presses up, one at a time,
    // each to a smear a bent leg below the hips (never a straight leg
    // hanging): the left, the right, the left again; then the right foot
    // high-steps onto the lip beside the hands (outboard, so the camera
    // sees it), the left foot up onto the top, the right beside it.
    let ez = |a: f32, b: f32, tt: f32| {
        let u = ((tt - a) / (b - a)).clamp(0.0, 1.0);
        u * u * (3.0 - 2.0 * u)
    };
    let body_y = |tt: f32| {
        let (a, b, c) = (ez(0.0, PRESS, tt), ez(PRESS, KNEE, tt), ez(KNEE, STEP, tt));
        from.lerp(press, a).lerp(knee, b).lerp(crouch, c).y
    };
    let smear = |f: Vec3, tt: f32| {
        Vec3::new(
            f.x,
            (body_y(tt) + d.hip_y - d.leg2 * 0.6).min(top - 0.12),
            f.z,
        )
    };
    let knee_spot = Vec3::new(x + 0.24, top + 0.02, lip_z - 0.08);
    let top_l = Vec3::new(x - 0.12, top + 0.01, lip_z - back);
    let top_r = Vec3::new(x + 0.12, top + 0.01, lip_z - back);
    // (Each smear is a bent leg below where the hips will be when that
    // foot next moves: the knee straightens as the body presses up.)
    let (l_a, l_b, r_a) = (
        smear(feet[0], 0.6),
        smear(feet[0], KNEE),
        smear(feet[1], PRESS),
    );
    let (l0, l1) = (KNEE, KNEE + 0.4);
    let (r0, r1) = (KNEE + 0.42, STEP - 0.02);
    let left = if t < 0.6 {
        feet[0].lerp(l_a, e(0.1, 0.35))
    } else if t < l0 {
        l_a.lerp(l_b, e(0.6, 0.8))
    } else {
        l_b.lerp(top_l, e(l0, l1))
    };
    let right = if t < PRESS {
        feet[1].lerp(r_a, e(0.35, 0.6))
    } else if t < r0 {
        r_a.lerp(knee_spot, e(PRESS, KNEE - 0.15))
    } else {
        knee_spot.lerp(top_r, e(r0, r1))
    };
    let done = t >= STAND;
    let inside = |a: f32, b: f32| t > a && t < b;
    let right_moving = inside(0.35, 0.6) || inside(PRESS, KNEE - 0.15) || inside(r0, r1);
    let left_moving = inside(0.1, 0.35) || inside(0.6, 0.8) || inside(l0, l1);
    Frame {
        moving: [false, false, left_moving, right_moving],
        pos,
        lean,
        hands: if hands_on && !done {
            [Some(hands[0] + slide), Some(hands[1] + slide)]
        } else {
            [None, None]
        },
        feet: if done {
            [None, None]
        } else {
            [Some(left), Some(right)]
        },
        done,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mantle_is_on_the_rock_every_frame_and_never_floats() {
        let d = Dims::new(1.15);
        let (top, lip_z) = (6.0f32, 0.0f32);
        let from = Vec3::new(0.0, top - d.sh_y - d.arm2 * 0.9, lip_z + d.off);
        let hands = [
            Vec3::new(-0.22, top, lip_z + 0.02),
            Vec3::new(0.22, top, lip_z + 0.02),
        ];
        let feet = [
            Vec3::new(-0.15, from.y + 0.45, lip_z + 0.04),
            Vec3::new(0.15, from.y + 0.6, lip_z + 0.04),
        ];
        let on_rock = |p: Vec3| {
            // On the face (at its z, under the top) or on the top (at its
            // height, behind the edge).
            ((p.z - lip_z).abs() < 0.06 && p.y <= top + 0.03)
                || ((p.y - top).abs() < 0.05 && p.z <= lip_z + 0.03)
        };
        let mut t = 0.0;
        let mut worst_knee = 0.0f32;
        while t <= STAND + 0.2 {
            let f = frame(&d, t, from, hands, feet, top, lip_z, 0.2);
            // The planted contacts (a limb on its way is in the air).
            let contacts: Vec<Vec3> = f
                .hands
                .iter()
                .chain(f.feet.iter())
                .enumerate()
                .filter(|(n, c)| c.is_some() && !f.moving[*n])
                .map(|(_, c)| c.unwrap())
                .collect();
            for c in &contacts {
                assert!(on_rock(*c), "t {t:.2}: a contact off the rock at {c:?}");
            }
            if !f.done {
                // Three points on until the knee is up, two after (never a float).
                let need = if t < KNEE { 3 } else { 2 };
                assert!(
                    contacts.len() >= need,
                    "t {t:.2}: {} contacts",
                    contacts.len()
                );
                // From mid-press on, every planted foot on a bent leg (the
                // knee under about 160 degrees): no legs hanging straight.
                if t > PRESS * 0.45 && t < STEP {
                    let hip = f.pos + Vec3::new(0.0, d.hip_y, 0.0);
                    let (l1, l2) = (0.365 * d.scale, 0.405 * d.scale);
                    for (n, c) in f.feet.iter().enumerate() {
                        let Some(c) = c else { continue };
                        if f.moving[2 + n] {
                            continue;
                        }
                        let dd = c.distance(hip).min(l1 + l2);
                        let knee = ((l1 * l1 + l2 * l2 - dd * dd) / (2.0 * l1 * l2))
                            .clamp(-1.0, 1.0)
                            .acos()
                            .to_degrees();
                        worst_knee = worst_knee.max(knee);
                        assert!(
                            knee < 160.0,
                            "t {t:.2}: foot {n} on a straight leg ({knee:.0} deg)"
                        );
                    }
                }
                // Every pinned hand and foot within its reach of the body
                // (the hips over the edge leaning in).
                let hip = f.pos + Vec3::new(0.0, d.hip_y, 0.0);
                for c in f.feet.iter().flatten() {
                    assert!(
                        c.distance(hip) < d.leg2 / 0.97 + 0.1,
                        "t {t:.2}: a foot {:.2} from the hips",
                        c.distance(hip)
                    );
                }
                // (The upper body leaning in over the lip.)
                let up = d.sh_y - d.hip_y;
                let shoulders = hip + Vec3::new(0.0, up * f.lean.cos(), -up * f.lean.sin());
                for c in f.hands.iter().flatten() {
                    assert!(
                        c.distance(shoulders) < d.arm2 / 0.97 + 0.12,
                        "t {t:.2}: a hand {:.2} from the shoulders",
                        c.distance(shoulders)
                    );
                }
            }
            // Never floating: the feet's root is never above the top
            // until it stands on it, and never up in the air off the face.
            assert!(
                f.pos.y <= top + 0.01,
                "t {t:.2}: the body rises over the top"
            );
            assert!(
                f.pos.z <= lip_z + d.off + 0.01,
                "t {t:.2}: the body leaves the face"
            );
            t += 1.0 / 30.0;
        }
        eprintln!("mantle: planted knees at most {worst_knee:.0} deg from mid-press to standing");
        let end = frame(&d, STAND, from, hands, feet, top, lip_z, 0.2);
        assert!(end.done && (end.pos.y - top).abs() < 1e-3 && end.pos.z < lip_z);
    }
}
