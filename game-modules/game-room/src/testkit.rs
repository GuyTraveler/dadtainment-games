//! Synthetic players for the tests, at phone scale: a body as a Galaxy
//! S21 FE sees it from living-room distance (a torso about 190 world units,
//! its keypoints jittering 0.02 to 0.07 of a torso a frame), turned on the
//! spot or not, its wrists where a test puts them, and MoveNet's habit of
//! swapping the left and right wrists for a frame or two.

use dadtainment_sdk::protocol::{Input, LANDMARKS, MAX_PLAYERS, Writer};
use dadtainment_sdk::{Body, Ctx, Vec2, landmark as lm};

/// A torso (shoulders' middle to hips' middle) on the phone's camera at
/// living-room distance, world units.
pub const TORSO: f32 = 190.0;

/// Gaussian noise (Box-Muller over a fixed-seed LCG): the same run every
/// time.
pub struct Noise(pub u64);

impl Noise {
    pub fn uniform(&mut self) -> f32 {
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

    /// A jitter for one keypoint: 0.02 to 0.07 of a torso, per frame.
    pub fn jitter(&mut self) -> Vec2 {
        let size = TORSO * (0.02 + 0.05 * self.uniform());
        Vec2::new(self.gauss(size), self.gauss(size))
    }
}

/// A person standing with their hips' middle at screen `(x, 0)`, turned
/// `degrees` to their own right (the screen's right in the mirrored
/// picture), at phone scale, the camera seeing less of what goes behind
/// the body. Their arms hang by their sides unless `wrists` puts them
/// somewhere (screen, None: by their side); their elbows sit between the
/// shoulder and the wrist, a little out.
pub fn person(
    x: f32,
    degrees: f32,
    wrists: [Option<Vec2>; 2],
    noise: Option<&mut Noise>,
) -> [[f32; 3]; LANDMARKS] {
    // Metres, facing the camera along +z, the player's left at -x.
    let scale = TORSO / 0.5;
    let wide = 0.19;
    let a = degrees.to_radians();
    let mut points: Vec<(usize, [f32; 3])> = vec![
        (lm::NOSE, [0.0, 1.62, 0.11]),
        (lm::LEFT_EAR, [-0.075, 1.64, 0.0]),
        (lm::RIGHT_EAR, [0.075, 1.64, 0.0]),
        (lm::LEFT_SHOULDER, [-wide, 1.42, 0.0]),
        (lm::RIGHT_SHOULDER, [wide, 1.42, 0.0]),
        (lm::LEFT_ELBOW, [-wide - 0.05, 1.15, 0.0]),
        (lm::RIGHT_ELBOW, [wide + 0.05, 1.15, 0.0]),
        (lm::LEFT_WRIST, [-wide - 0.03, 0.9, 0.05]),
        (lm::RIGHT_WRIST, [wide + 0.03, 0.9, 0.05]),
        (lm::LEFT_HIP, [-wide * 0.65, 0.92, 0.0]),
        (lm::RIGHT_HIP, [wide * 0.65, 0.92, 0.0]),
        (lm::LEFT_KNEE, [-wide * 0.6, 0.5, 0.02]),
        (lm::RIGHT_KNEE, [wide * 0.6, 0.5, 0.02]),
        (lm::LEFT_ANKLE, [-wide * 0.6, 0.08, 0.0]),
        (lm::RIGHT_ANKLE, [wide * 0.6, 0.08, 0.0]),
    ];
    let mut joints = [[0.0, 0.0, 0.0]; LANDMARKS];
    let mut n = noise;
    for (i, [px, py, pz]) in points.drain(..) {
        let (xr, zr) = (px * a.cos() + pz * a.sin(), -px * a.sin() + pz * a.cos());
        let vis = (0.95 + zr.min(0.0) * 6.0).clamp(0.05, 0.95);
        // The hips' middle at screen y 0.
        let p = Vec2::new(x + xr * scale, (py - 0.92) * scale);
        joints[i] = [p.x, p.y, vis];
    }
    // The wrists where the test wants them, the elbows following.
    for (k, (w, e, s)) in [
        (lm::LEFT_WRIST, lm::LEFT_ELBOW, lm::LEFT_SHOULDER),
        (lm::RIGHT_WRIST, lm::RIGHT_ELBOW, lm::RIGHT_SHOULDER),
    ]
    .into_iter()
    .enumerate()
    {
        if let Some(at) = wrists[k] {
            let sh = Vec2::new(joints[s][0], joints[s][1]);
            let out = if k == 0 { -1.0 } else { 1.0 };
            let elbow = (sh + at) * 0.5 + Vec2::new(out * 0.12 * TORSO, -0.1 * TORSO);
            joints[w] = [at.x, at.y, 0.95];
            joints[e] = [elbow.x, elbow.y, 0.95];
        }
    }
    if let Some(n) = n.as_deref_mut() {
        for j in joints.iter_mut().filter(|j| j[2] > 0.0) {
            let d = n.jitter();
            j[0] += d.x;
            j[1] += d.y;
            j[2] = (j[2] + n.gauss(0.08)).clamp(0.0, 1.0);
        }
    }
    joints
}

/// The joints as a body (slot 0).
pub fn body(joints: [[f32; 3]; LANDMARKS]) -> Body {
    Body::from_joints(0, joints)
}

/// MoveNet's left/right mix-up: the wrists' labels swapped (and, if
/// `arms`, the elbows' too).
pub fn swap_wrists(j: &mut [[f32; 3]; LANDMARKS], arms: bool) {
    j.swap(lm::LEFT_WRIST, lm::RIGHT_WRIST);
    if arms {
        j.swap(lm::LEFT_ELBOW, lm::RIGHT_ELBOW);
    }
}

/// A frame for a test Ctx: the time, the players by seat, and whether the
/// core says the seats changed this frame.
pub fn frame(
    ctx: &mut Ctx,
    time: f32,
    dt: f32,
    players: [Option<[[f32; 3]; LANDMARKS]>; MAX_PLAYERS],
    changed: bool,
) {
    let input = Input {
        time,
        dt,
        flags: if changed {
            dadtainment_sdk::protocol::FLAG_PLAYERS_CHANGED
        } else {
            0
        },
        field: [1920.0, 1080.0],
        players,
        ..Input::default()
    };
    let mut w = Writer::default();
    input.encode(&mut w);
    assert!(ctx.begin_frame(&w.buf));
}
