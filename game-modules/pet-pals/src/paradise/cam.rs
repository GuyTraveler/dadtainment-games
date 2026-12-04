//! The cameras: gentle and stable, third person behind each player's
//! avatar.
//!
//! - **Chase**: behind and a little above, looking a few steps ahead; it
//!   turns with the player's heading smoothed (never snapping), and comes
//!   a little closer and lower while they're with an animal, framing both.
//! - **Shared** (two players together): behind the pair, by their mean
//!   heading, backing off a little as they spread.
//! - **The picnic**: one calm view over the players' shoulders at the
//!   animals on the blanket and the sunset beyond.
//!
//! Everything eases (critically damped, about half a second), so a body
//! turn's small wobbles never shake the picture.

use dadtainment_sdk::Vec2;
use dadtainment_sdk::scene3d::{Camera3, Quat, Vec3, look_rotation};

use super::map;
use super::sim::{Walker, fwd};

pub const FOV: f32 = 55.0;
/// The fastest a camera glides (m/s): well above walking, so it keeps up.
pub const MAX_GLIDE: f32 = 8.0;
/// Well back and up (2026-11-23: at 3.7 m by 2.15 m the avatar filled the
/// middle of the picture and hid the animals and the play area).
const BACK: f32 = 6.0;
const UP: f32 = 3.4;
const AHEAD: f32 = 2.4;
const LOOK_UP: f32 = 0.55;

fn cam(pos: Vec3, look: Vec3) -> Camera3 {
    Camera3 {
        fov_y_deg: FOV,
        near: 0.1,
        far: 420.0,
        ..Camera3::looking_at(pos, look)
    }
}

/// Where a chase camera wants to be for a player facing `yaw` (smoothed),
/// with an animal they're with at `focus`.
pub fn chase_target(w: &Walker, yaw: f32, focus: Option<Vec3>) -> (Vec3, Vec3) {
    let f = fwd(yaw);
    let base = Vec3::new(w.pos.x, w.y, w.pos.y);
    let f3 = Vec3::new(f.x, 0.0, f.y);
    match focus {
        Some(p) => {
            // Closer and lower, over the shoulder on the animal's side, so
            // both show: the avatar to one side, the animal in front.
            let right = Vec3::new(-f.y, 0.0, f.x);
            let side = if (p - base).dot(right) < 0.0 {
                -1.0
            } else {
                1.0
            };
            let mid = base.lerp(p, 0.65);
            (
                base - f3 * 2.5 + right * side * 0.95 + Vec3::Y * 1.45,
                mid + Vec3::Y * 0.35,
            )
        }
        None => (
            base - f3 * BACK + Vec3::Y * UP,
            base + f3 * AHEAD + Vec3::Y * LOOK_UP,
        ),
    }
}

/// The two players' shared view: behind the pair by their mean heading.
pub fn shared_target(ws: &[&Walker], yaw: f32) -> (Vec3, Vec3) {
    let n = ws.len().max(1) as f32;
    let c = ws
        .iter()
        .map(|w| Vec3::new(w.pos.x, w.y, w.pos.y))
        .sum::<Vec3>()
        / n;
    let spread = if ws.len() > 1 {
        ws[0].pos.distance(ws[1].pos)
    } else {
        0.0
    };
    let f = fwd(yaw);
    let f3 = Vec3::new(f.x, 0.0, f.y);
    (
        c - f3 * (BACK + spread * 0.55) + Vec3::Y * (UP + spread * 0.22),
        c + f3 * AHEAD + Vec3::Y * LOOK_UP,
    )
}

/// The mean of headings (None when they cancel out: keep the last).
pub fn mean_heading(hs: &[f32]) -> Option<f32> {
    let v: Vec2 = hs.iter().map(|h| Vec2::new(h.sin(), h.cos())).sum();
    (v.length() > 0.35 * hs.len() as f32).then(|| v.x.atan2(v.y))
}

/// The picnic's view: over the players' shoulders at the animals round
/// the blanket, the sunset beyond.
pub fn picnic() -> Camera3 {
    let c = map::PICNIC;
    // (Looking a little down past the animals: they sit in the upper half,
    // clear of the end choice's band low on the screen.)
    Camera3 {
        fov_y_deg: 48.0,
        ..cam(
            Vec3::new(c.x + 1.3, 2.5, c.y + 4.6),
            Vec3::new(c.x - 0.7, -0.35, c.y - 0.9),
        )
    }
}

/// A camera easing towards its target.
#[derive(Clone, Copy, Debug)]
pub struct Eased {
    pub cam: Camera3,
    /// The heading it follows, smoothed.
    pub yaw: f32,
    pub ready: bool,
}

impl Default for Eased {
    fn default() -> Self {
        Eased {
            cam: cam(Vec3::new(0.0, 2.0, 14.0), Vec3::new(0.0, 0.5, 8.0)),
            yaw: 0.0,
            ready: false,
        }
    }
}

impl Eased {
    /// Follows a heading (smoothed: a body turn's wobble never shakes it).
    pub fn follow_yaw(&mut self, heading: f32, dt: f32) {
        if !self.ready {
            self.yaw = heading;
            return;
        }
        let mut d = heading - self.yaw;
        while d > std::f32::consts::PI {
            d -= std::f32::consts::TAU;
        }
        while d < -std::f32::consts::PI {
            d += std::f32::consts::TAU;
        }
        self.yaw += d * (1.0 - (-dt * 2.4).exp());
    }

    pub fn ease(&mut self, pos: Vec3, look: Vec3, dt: f32) {
        let want = cam(pos, look);
        if !self.ready {
            self.cam = want;
            self.ready = true;
            return;
        }
        let k = 1.0 - (-dt * 2.6).exp();
        // Eased, and never faster than a gentle glide (a split's halves
        // sliding over to their players).
        let step = (want.pos - self.cam.pos) * k;
        self.cam.pos += step.clamp_length_max(MAX_GLIDE * dt);
        let rot: Quat = look_rotation(look - self.cam.pos, Vec3::Y);
        self.cam.rot = self.cam.rot.slerp(rot, k);
        self.cam.fov_y_deg += (want.fov_y_deg - self.cam.fov_y_deg) * k;
    }

    /// Jumps to another camera's place (a split starting, or joining).
    pub fn take(&mut self, other: &Eased) {
        self.cam = other.cam;
        self.yaw = other.yaw;
        self.ready = other.ready;
    }
}

/// One view: whose, its camera, its part of the screen (x, y, w, h).
pub type View = (usize, Camera3, [f32; 4]);

pub const FULL: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

/// All the cameras: each player's chase, the shared one, the split.
#[derive(Clone, Debug, Default)]
pub struct Rig {
    pub chase: [Eased; dadtainment_sdk::protocol::MAX_PLAYERS],
    pub shared: Eased,
    pub split: super::split::Split,
    was_split: bool,
}

impl Rig {
    /// One frame: the views to draw (one full screen, or the two halves
    /// while split). `can_split`: the core has split screen.
    pub fn update(&mut self, sim: &super::sim::Sim, dt: f32, can_split: bool) -> Vec<View> {
        use super::sim::Phase;
        let ws = &sim.walkers;
        let first = ws.first().map_or(0, |w| w.slot);
        if matches!(sim.phase, Phase::Picnic(_)) {
            self.split.update(None, dt);
            self.was_split = false;
            self.shared.cam = picnic();
            self.shared.ready = true;
            return vec![(first, self.shared.cam, FULL)];
        }
        let focus = |w: &Walker| w.focus.map(|i| sim.pals[i].at()).filter(|_| w.calm > 0.6);
        for w in ws {
            let e = &mut self.chase[w.slot];
            e.follow_yaw(w.heading, dt);
            let (p, l) = chase_target(w, e.yaw, focus(w));
            e.ease(p, l, dt);
        }
        let headings: Vec<f32> = ws.iter().map(|w| w.heading).collect();
        if let Some(h) = mean_heading(&headings) {
            self.shared.follow_yaw(h, dt);
        }
        let refs: Vec<&Walker> = ws.iter().collect();
        let (p, l) = if refs.len() == 1 {
            chase_target(refs[0], self.shared.yaw, focus(refs[0]))
        } else {
            shared_target(&refs, self.shared.yaw)
        };
        self.shared.ease(p, l, dt);
        // Apart or together (two players); the one further left as the
        // shared camera sees them gets the left half.
        let apart = (ws.len() == 2).then(|| {
            let right = self.shared.cam.rot * Vec3::X;
            let x = |w: &Walker| Vec3::new(w.pos.x, 0.0, w.pos.y).dot(right);
            (
                ws[0].pos.distance(ws[1].pos),
                if x(&ws[0]) <= x(&ws[1]) {
                    ws[0].slot
                } else {
                    ws[1].slot
                },
            )
        });
        self.split.update(apart, dt);
        let split = self.split.active() && can_split && ws.len() == 2;
        if split && !self.was_split {
            // Splitting: both halves start from the shared view.
            let shared = self.shared;
            for w in ws {
                self.chase[w.slot].take(&shared);
            }
        } else if !split && self.was_split {
            // Joined: the shared view starts where the left half was.
            let c = self.chase[self.split.left.unwrap_or(first)];
            self.shared.take(&c);
        }
        self.was_split = split;
        if split {
            let left = self.split.left.unwrap_or(first);
            let right = ws
                .iter()
                .map(|w| w.slot)
                .find(|s| *s != left)
                .unwrap_or(left);
            let (rl, rr) = self.split.rects();
            vec![
                (left, self.chase[left].cam, rl),
                (right, self.chase[right].cam, rr),
            ]
        } else {
            ws.iter().map(|w| (w.slot, self.shared.cam, FULL)).collect()
        }
    }
}

/// Where a world point shows on the 2D layer (the play field's units,
/// origin at the middle), seen by `cam` drawing in `rect` (fractions of
/// the screen, y down).
pub fn project(cam: &Camera3, p: Vec3, field: Vec2, rect: [f32; 4]) -> Option<Vec2> {
    let local = cam.rot.inverse() * (p - cam.pos);
    if local.z >= -1e-4 {
        return None;
    }
    let f = 1.0 / (cam.fov_y_deg.to_radians() * 0.5).tan();
    let size = Vec2::new(field.x * rect[2], field.y * rect[3]);
    let aspect = size.x / size.y.max(1.0);
    let ndc = Vec2::new(local.x * f / aspect / -local.z, local.y * f / -local.z);
    let centre = Vec2::new(
        (rect[0] + rect[2] * 0.5 - 0.5) * field.x,
        (0.5 - rect[1] - rect[3] * 0.5) * field.y,
    );
    Some(centre + ndc * size * 0.5)
}

/// Is a box (world min, max) at least partly in the camera's view, for a
/// view of this aspect (for the budget's count; the engine culls itself).
#[cfg(test)]
pub fn sees(cam: &Camera3, min: Vec3, max: Vec3, aspect: f32) -> bool {
    let f = 1.0 / (cam.fov_y_deg.to_radians() * 0.5).tan();
    let inv = cam.rot.inverse();
    let c = (min + max) * 0.5;
    let r = (max - min).length() * 0.5;
    let l = inv * (c - cam.pos);
    let depth = -l.z;
    if depth < -r || depth > cam.far + r {
        return false;
    }
    // The sphere round the box against the four side planes (a point is
    // inside while |x| f / aspect <= depth, and |y| f <= depth).
    let x = l.x.abs() * f / aspect;
    let y = l.y.abs() * f;
    let k = (1.0 + (f / aspect).powi(2)).sqrt();
    let ky = (1.0 + f * f).sqrt();
    x - depth <= r * k && y - depth <= r * ky
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_ahead_shows_in_the_middle_of_its_view() {
        let c = cam(Vec3::new(0.0, 2.0, 5.0), Vec3::new(0.0, 2.0, 0.0));
        let field = Vec2::new(1920.0, 1080.0);
        let full = project(&c, Vec3::new(0.0, 2.0, 0.0), field, [0.0, 0.0, 1.0, 1.0]).unwrap();
        assert!(full.length() < 1e-3);
        let left = project(&c, Vec3::new(0.0, 2.0, 0.0), field, [0.0, 0.0, 0.5, 1.0]).unwrap();
        assert!((left.x + 480.0).abs() < 1e-2, "{left:?}");
        assert!(
            project(&c, Vec3::new(0.0, 2.0, 9.0), field, [0.0, 0.0, 1.0, 1.0]).is_none(),
            "behind"
        );
        assert!(sees(&c, Vec3::splat(-0.5), Vec3::splat(0.5), 16.0 / 9.0));
        assert!(!sees(
            &c,
            Vec3::new(-0.5, -0.5, 8.0),
            Vec3::new(0.5, 0.5, 9.0),
            16.0 / 9.0
        ));
        assert!(!sees(
            &c,
            Vec3::new(40.0, 0.0, -2.0),
            Vec3::new(41.0, 1.0, -1.0),
            16.0 / 9.0
        ));
    }

    #[test]
    fn the_camera_eases_and_never_jumps() {
        let mut e = Eased::default();
        let w = super::super::sim::Sim::new(&[0]).walkers[0].clone();
        let (p, l) = chase_target(&w, 0.0, None);
        e.ease(p, l, 1.0 / 30.0);
        let start = e.cam.pos;
        // The player turns half round at once: the camera swings over
        // seconds, a little each frame.
        let mut last = e.cam.pos;
        for _ in 0..90 {
            e.follow_yaw(std::f32::consts::PI * 0.9, 1.0 / 30.0);
            let (p, l) = chase_target(&w, e.yaw, None);
            e.ease(p, l, 1.0 / 30.0);
            assert!(
                e.cam.pos.distance(last) < 0.35,
                "a jump of {}",
                e.cam.pos.distance(last)
            );
            last = e.cam.pos;
        }
        assert!(e.cam.pos.distance(start) > 3.0);
        assert!(mean_heading(&[0.0, std::f32::consts::PI]).is_none());
        assert!((mean_heading(&[0.2, 0.4]).unwrap() - 0.3).abs() < 1e-4);
    }
}
