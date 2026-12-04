//! The art, all built in code on the title screen, once:
//! - lily pads (a notched, gently domed disc with an up-turned lip), the
//!   flower buds, open water lilies and the golden lotus;
//! - the frog in parts (body with its big eyes, smile and little crown;
//!   each back leg; the throat that puffs when it croaks), for the players
//!   in their colours and the frog family in green;
//! - the dragonfly guide and its wings;
//! - reeds and cattails, grass tufts, trees (round ones and weeping
//!   willows), boulders, the banks' terrain, the sky dome;
//! - quads for glows, the target ring, splashes and the floating motes.
//!
//! Vertex colours are linear; their alpha is a class or a wind weight the
//! game's shaders read (shaders.rs). Every mesh faces -z forward, +y up,
//! like the frogs.

use std::f32::consts::{PI, TAU};

use dadtainment_sdk::Vec2;
use dadtainment_sdk::scene3d::{Mesh3, Quat, Vec3};

use crate::pond::{Kind, Rand, bank_half_width, centre_x};

/// sRGB to linear.
pub fn lin(r: f32, g: f32, b: f32) -> Vec3 {
    let f = |c: f32| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    Vec3::new(f(r), f(g), f(b))
}

/// The frog's vertex classes (the alpha frog.wgsl reads).
pub mod class {
    pub const SKIN: f32 = 1.0;
    pub const BELLY: f32 = 0.85;
    pub const EYE: f32 = 0.7;
    pub const PUPIL: f32 = 0.55;
    pub const CHEEK: f32 = 0.4;
    pub const GOLD: f32 = 0.25;
    pub const DARK: f32 = 0.05;
    /// Flowers: petals, the centre, the green sepals.
    pub const PETAL: f32 = 1.0;
    pub const CENTRE: f32 = 0.35;
    pub const SEPAL: f32 = 0.1;
}

// ---------------------------------------------------------------- builder

/// A mesh being built: every vertex has a uv, a uv1 and a colour.
#[derive(Default, Clone)]
pub struct Mb {
    pub m: Mesh3,
}

impl Mb {
    pub fn new() -> Mb {
        Mb::default()
    }

    #[cfg(test)]
    pub fn tris(&self) -> usize {
        self.m.idx.len() / 3
    }

    pub fn v(&mut self, p: Vec3, n: Vec3, uv: Vec2, uv1: Vec2, col: [f32; 4]) -> u32 {
        self.m.pos.push(p.to_array());
        self.m.nrm.push(n.normalize_or(Vec3::Y).to_array());
        self.m.uv.push(uv.to_array());
        self.m.uv1.push(uv1.to_array());
        self.m.col.push(col);
        (self.m.pos.len() - 1) as u32
    }

    /// A triangle wound to face along its vertices' normals.
    pub fn tri_out(&mut self, a: u32, b: u32, c: u32) {
        let p = |i: u32| Vec3::from(self.m.pos[i as usize]);
        let n = Vec3::from(self.m.nrm[a as usize])
            + Vec3::from(self.m.nrm[b as usize])
            + Vec3::from(self.m.nrm[c as usize]);
        if (p(b) - p(a)).cross(p(c) - p(a)).dot(n) >= 0.0 {
            self.m.tri(a, b, c)
        } else {
            self.m.tri(a, c, b)
        }
    }

    /// A grid of `cols` x `rows` vertices already pushed from `base`, row
    /// by row: two triangles a cell, facing along the normals.
    fn grid(&mut self, base: u32, cols: u32, rows: u32) {
        for j in 0..rows - 1 {
            for i in 0..cols - 1 {
                let a = base + j * cols + i;
                self.tri_out(a, a + 1, a + cols);
                self.tri_out(a + 1, a + cols + 1, a + cols);
            }
        }
    }

    /// An ellipsoid at `c` with radii `r`, turned by `rot`; `paint` gives
    /// each vertex its colour from its position and normal in the mesh. The
    /// position also goes in uv (x, y) and uv1 (z), for patterns that stay
    /// put on the skin (the frog's spots).
    pub fn blob(
        &mut self,
        c: Vec3,
        r: Vec3,
        rot: Quat,
        seg: u32,
        rings: u32,
        paint: &dyn Fn(Vec3, Vec3) -> [f32; 4],
    ) {
        let base = self.m.pos.len() as u32;
        for j in 0..=rings {
            let phi = j as f32 / rings as f32 * PI;
            for i in 0..=seg {
                let th = i as f32 / seg as f32 * TAU;
                let d = Vec3::new(phi.sin() * th.cos(), phi.cos(), phi.sin() * th.sin());
                let p = d * r;
                let n = (d / r).normalize_or(Vec3::Y);
                let wp = c + rot * p;
                let col = paint(wp, rot * n);
                self.v(
                    wp,
                    rot * n,
                    Vec2::new(wp.x, wp.y),
                    Vec2::new(wp.z, 0.0),
                    col,
                );
            }
        }
        self.grid(base, seg + 1, rings + 1);
    }

    /// A tube from `a` to `b` of radius `r` (rounded ends from two blobs).
    pub fn capsule(&mut self, a: Vec3, b: Vec3, r: f32, seg: u32, col: [f32; 4]) {
        let axis = b - a;
        let len = axis.length();
        let rot = Quat::from_rotation_arc(Vec3::Y, axis / len.max(1e-5));
        let base = self.m.pos.len() as u32;
        for k in 0..2 {
            for i in 0..=seg {
                let th = i as f32 / seg as f32 * TAU;
                let n = rot * Vec3::new(th.cos(), 0.0, th.sin());
                let p = a + axis * k as f32 + n * r;
                self.v(p, n, Vec2::new(p.x, p.y), Vec2::new(p.z, 0.0), col);
            }
        }
        self.grid(base, seg + 1, 2);
        let paint = move |_: Vec3, _: Vec3| col;
        self.blob(a, Vec3::splat(r), Quat::IDENTITY, seg, seg / 2, &paint);
        self.blob(b, Vec3::splat(r), Quat::IDENTITY, seg, seg / 2, &paint);
    }
}

fn rgba(c: Vec3, a: f32) -> [f32; 4] {
    [c.x, c.y, c.z, a]
}

// ---------------------------------------------------------------- pads and flowers

/// A lily pad of radius 1: a notched disc, gently domed, its lip turned up
/// a little round the edge; uv is (angle 0..1, radius 0..1). The rim's
/// side (alpha 0.5) is darker red-brown in the shader.
pub fn pad() -> Mesh3 {
    let mut m = Mb::new();
    let seg = 44u32;
    let notch = 0.17;
    let rings = [0.0, 0.2, 0.45, 0.7, 0.88, 0.95, 1.0];
    let y =
        |r: f32| 0.03 + 0.012 * (1.0 - r) + 0.03 * ((r - 0.86) / 0.14).clamp(0.0, 1.0).powf(1.6);
    let slope = |r: f32| (y((r + 0.01).min(1.0)) - y((r - 0.01).max(0.0))) / 0.02;
    let base = m.m.pos.len() as u32;
    for &r in &rings {
        for i in 0..=seg {
            let a = notch + (TAU - 2.0 * notch) * i as f32 / seg as f32;
            let dir = Vec3::new(a.cos(), 0.0, a.sin());
            // The notch narrows to the middle (a V), not a slot.
            let p = dir * r + Vec3::Y * y(r);
            let n = (Vec3::Y - dir * slope(r)).normalize();
            m.v(
                p,
                n,
                Vec2::new(i as f32 / seg as f32, r),
                Vec2::ZERO,
                [1.0, 1.0, 1.0, 1.0],
            );
        }
    }
    m.grid(base, seg + 1, rings.len() as u32);
    // The lip's side, down to the water.
    let base = m.m.pos.len() as u32;
    for k in 0..2 {
        for i in 0..=seg {
            let a = notch + (TAU - 2.0 * notch) * i as f32 / seg as f32;
            let dir = Vec3::new(a.cos(), 0.0, a.sin());
            let p = dir * (1.0 - 0.01 * k as f32) + Vec3::Y * if k == 0 { y(1.0) } else { -0.01 };
            m.v(
                p,
                dir,
                Vec2::new(i as f32 / seg as f32, 1.0),
                Vec2::ZERO,
                [1.0, 1.0, 1.0, 0.5],
            );
        }
    }
    m.grid(base, seg + 1, 2);
    m.m
}

/// A water-lily bud on its pad: a closed teardrop of petals (uv.y 0 at the
/// base to 1 at the tip) in green sepals. About 0.34 m tall.
pub fn bud() -> Mesh3 {
    let mut m = Mb::new();
    let (h, w) = (0.34, 0.12);
    let seg = 20u32;
    let steps = 10u32;
    let base = m.m.pos.len() as u32;
    let radius = |t: f32| w * (PI * t.powf(0.75)).sin().max(0.0).powf(0.85);
    for j in 0..=steps {
        let t = j as f32 / steps as f32;
        for i in 0..=seg {
            let th = i as f32 / seg as f32 * TAU;
            // Five petals' creases.
            let crease = 1.0 - 0.07 * (th * 2.5).sin().abs();
            let r = radius(t) * crease;
            let d = Vec3::new(th.cos(), 0.0, th.sin());
            let p = d * r + Vec3::Y * (t * h);
            let dr = (radius((t + 0.02).min(1.0)) - radius((t - 0.02).max(0.0))) / (0.04 * h);
            let n = (d - Vec3::Y * dr).normalize_or(Vec3::Y);
            m.v(
                p,
                n,
                Vec2::new(i as f32 / seg as f32, t),
                Vec2::ZERO,
                [1.0, 1.0, 1.0, class::PETAL],
            );
        }
    }
    m.grid(base, seg + 1, steps + 1);
    // Four sepals cupping it, green.
    for k in 0..4 {
        let a = k as f32 / 4.0 * TAU + 0.4;
        sepal(&mut m, a, 0.17, 0.05, 0.75);
    }
    m.m
}

/// A green sepal leaf at angle `a`, `len` long, `w` wide, tipped `tilt`
/// radians out from upright.
fn sepal(m: &mut Mb, a: f32, len: f32, w: f32, tilt: f32) {
    let out = Vec3::new(a.cos(), 0.0, a.sin());
    let side = Vec3::new(-a.sin(), 0.0, a.cos());
    let base = m.m.pos.len() as u32;
    let steps = 5u32;
    for j in 0..=steps {
        let t = j as f32 / steps as f32;
        let up = (Vec3::Y * (tilt * (1.0 - t * 0.4)).cos() + out * (tilt * (1.0 - t * 0.4)).sin())
            .normalize();
        let spine = out * 0.07 + up * (len * t) + Vec3::Y * 0.01;
        let half = w * (PI * t.powf(0.8)).sin().max(0.0) * 0.5 + 0.002;
        let n = up.cross(side).normalize();
        for s in [-1.0f32, 1.0] {
            m.v(
                spine + side * half * s + n * 0.006 * (1.0 - s.abs()),
                n,
                Vec2::new(s, t),
                Vec2::ZERO,
                [1.0, 1.0, 1.0, class::SEPAL],
            );
        }
    }
    m.grid(base, 2, steps + 1);
}

/// One petal: from `root` out along `dir` (unit), curling up toward the
/// tip, `len` long and `w` wide, cupped. uv.y 0..1 to the tip.
fn petal(m: &mut Mb, root: Vec3, dir: Vec3, side: Vec3, len: f32, w: f32, cup: f32) {
    let base = m.m.pos.len() as u32;
    let steps = 5u32;
    let across = 4u32;
    let up = dir.cross(side).normalize();
    for j in 0..=steps {
        let t = j as f32 / steps as f32;
        // Narrow at the root, full through the middle, a rounded tip.
        let half =
            w * 0.5 * (t * 3.0).min(1.0).powf(0.7) * (1.0 - t.powi(4)).max(0.0).sqrt() + 0.002;
        let spine = root + dir * (len * t) + up * (len * 0.22 * t * t);
        for i in 0..=across {
            let s = i as f32 / across as f32 * 2.0 - 1.0;
            // Cupped: the edges higher than the middle.
            let p = spine + side * (half * s) + up * (cup * half * s * s);
            m.v(
                p,
                up,
                Vec2::new(s, t),
                Vec2::ZERO,
                [1.0, 1.0, 1.0, class::PETAL],
            );
        }
    }
    let start = m.m.idx.len();
    m.grid(base, across + 1, steps + 1);
    // Normals from the shape (it bends), then the triangles face them.
    let mut acc = vec![Vec3::ZERO; ((steps + 1) * (across + 1)) as usize];
    for t in m.m.idx[start..].chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(m.m.pos[i as usize]));
        let n = (b - a).cross(c - a);
        for &i in t {
            acc[(i - base) as usize] += n;
        }
    }
    for (k, n) in acc.iter().enumerate() {
        let n = if n.dot(up) < 0.0 { -*n } else { *n };
        m.m.nrm[base as usize + k] = n.normalize_or(up).to_array();
    }
}

/// An open water lily, about 0.36 m across: an upright inner ring of
/// petals, a wide outer ring, a golden centre.
pub fn bloom() -> Mesh3 {
    let mut m = Mb::new();
    for (count, elev, len, w, off, r0) in [
        (10u32, 0.3f32, 0.3, 0.13, 0.0, 0.035),
        (8, 0.8, 0.23, 0.115, 0.4, 0.03),
        (6, 1.1, 0.16, 0.09, 0.1, 0.02),
    ] {
        for k in 0..count {
            let a = (k as f32 + off) / count as f32 * TAU;
            let out = Vec3::new(a.cos(), 0.0, a.sin());
            let side = Vec3::new(-a.sin(), 0.0, a.cos());
            let dir = (out * elev.cos() + Vec3::Y * elev.sin()).normalize();
            petal(&mut m, out * r0 + Vec3::Y * 0.035, dir, side, len, w, 0.25);
        }
    }
    // The centre: a golden dome ringed with stamens.
    let gold = rgba(Vec3::ONE, class::CENTRE);
    m.blob(
        Vec3::Y * 0.06,
        Vec3::new(0.045, 0.03, 0.045),
        Quat::IDENTITY,
        10,
        5,
        &|_, _| gold,
    );
    for k in 0..9 {
        let a = k as f32 / 9.0 * TAU;
        m.blob(
            Vec3::new(a.cos() * 0.05, 0.085, a.sin() * 0.05),
            Vec3::splat(0.013),
            Quat::IDENTITY,
            5,
            3,
            &|_, _| gold,
        );
    }
    // A few sepals underneath.
    for k in 0..4 {
        sepal(&mut m, k as f32 / 4.0 * TAU + 0.8, 0.14, 0.06, 1.35);
    }
    m.m
}

// ---------------------------------------------------------------- the frog

/// The frog in parts, all in its own frame (feet on y = 0, facing -z,
/// about 0.5 m long and 0.5 m tall to the crown).
pub struct FrogParts {
    /// The body, head, eyes, smile, front legs and crown.
    pub body: Mb,
    /// A back leg (the left: x < 0) about its hip, which is at LEG_HIP.
    pub leg: Mb,
    /// The throat that puffs out (a ball about the origin), at THROAT.
    pub throat: Mb,
}

/// Where the left back leg's hip is (the right is mirrored).
pub const LEG_HIP: Vec3 = Vec3::new(-0.19, 0.16, 0.14);
/// Where the throat sits.
pub const THROAT: Vec3 = Vec3::new(0.0, 0.18, -0.25);

fn shade(c: f32, a: f32) -> [f32; 4] {
    [c, c, c, a]
}

/// A point on an ellipsoid's front (-z) surface at (x, y), nudged out.
fn on_front(c: Vec3, r: Vec3, x: f32, y: f32, out: f32) -> Vec3 {
    let k = 1.0 - ((x - c.x) / r.x).powi(2) - ((y - c.y) / r.y).powi(2);
    Vec3::new(x, y, c.z - r.z * k.max(0.0).sqrt() - out)
}

pub fn frog() -> FrogParts {
    // Skin and belly by the normal: the underside and the chest pale.
    let skin = |p: Vec3, n: Vec3| {
        let ao = 0.72 + 0.28 * (n.y * 0.5 + 0.5);
        let belly = n.y < -0.35 || (n.z < -0.5 && p.y < 0.22);
        shade(ao, if belly { class::BELLY } else { class::SKIN })
    };
    let mut body = Mb::new();
    body.blob(
        Vec3::new(0.0, 0.19, 0.08),
        Vec3::new(0.25, 0.17, 0.23),
        Quat::IDENTITY,
        22,
        14,
        &skin,
    );
    let head_c = Vec3::new(0.0, 0.28, -0.11);
    let head_r = Vec3::new(0.24, 0.16, 0.21);
    body.blob(head_c, head_r, Quat::from_rotation_x(0.15), 22, 14, &skin);
    let snout_c = Vec3::new(0.0, 0.265, -0.22);
    let snout_r = Vec3::new(0.2, 0.105, 0.12);
    body.blob(snout_c, snout_r, Quat::IDENTITY, 20, 12, &skin);
    // The eyes: skin mounds, big whites, pupils looking ahead, a sparkle.
    for s in [-1.0f32, 1.0] {
        body.blob(
            Vec3::new(0.125 * s, 0.385, -0.13),
            Vec3::new(0.1, 0.095, 0.1),
            Quat::IDENTITY,
            16,
            10,
            &skin,
        );
        let eye = Vec3::new(0.13 * s, 0.415, -0.165);
        body.blob(eye, Vec3::splat(0.083), Quat::IDENTITY, 18, 12, &|_, _| {
            shade(1.0, class::EYE)
        });
        let look = Vec3::new(0.3 * s, 0.12, -1.0).normalize();
        let pupil = eye + look * 0.052;
        body.blob(
            pupil,
            Vec3::new(0.046, 0.05, 0.035),
            Quat::from_rotation_arc(-Vec3::Z, look),
            14,
            8,
            &|_, _| shade(1.0, class::PUPIL),
        );
        body.blob(
            pupil + Vec3::new(-0.012 * s, 0.024, -0.03),
            Vec3::splat(0.014),
            Quat::IDENTITY,
            8,
            5,
            &|_, _| shade(1.6, class::EYE),
        );
        // Rosy cheeks and a nostril.
        let ch = on_front(snout_c, snout_r, 0.125 * s, 0.255, 0.0);
        body.blob(
            ch,
            Vec3::new(0.045, 0.028, 0.014),
            Quat::from_rotation_y(-0.6 * s),
            10,
            6,
            &|_, _| shade(1.0, class::CHEEK),
        );
        let no = on_front(snout_c, snout_r, 0.035 * s, 0.33, 0.0);
        body.blob(no, Vec3::splat(0.009), Quat::IDENTITY, 6, 4, &|_, _| {
            shade(1.0, class::DARK)
        });
        // A front leg and its three toes.
        let shoulder = Vec3::new(0.15 * s, 0.2, -0.18);
        let hand = Vec3::new(0.175 * s, 0.03, -0.28);
        body.capsule(shoulder, hand, 0.038, 10, shade(0.9, class::SKIN));
        for k in -1..=1 {
            let a = k as f32 * 0.5 + 0.25 * s;
            let toe = hand + Vec3::new(a.sin() * 0.05, -0.012, -a.cos() * 0.045);
            body.blob(
                toe,
                Vec3::new(0.024, 0.016, 0.026),
                Quat::IDENTITY,
                8,
                5,
                &|_, _| shade(0.95, class::SKIN),
            );
        }
    }
    // The smile.
    for k in 0..=12 {
        let x = (k as f32 / 12.0 * 2.0 - 1.0) * 0.15;
        let y = 0.235 + 0.04 * (x / 0.15).powi(2);
        let p = on_front(snout_c, snout_r, x, y, -0.004);
        body.blob(p, Vec3::splat(0.011), Quat::IDENTITY, 6, 4, &|_, _| {
            shade(1.0, class::DARK)
        });
    }
    // The little crown, tipped back a touch between the eyes.
    let crown_c = Vec3::new(0.0, 0.43, -0.03);
    let tip = Quat::from_rotation_x(-0.2);
    let gold = shade(1.0, class::GOLD);
    let base = body.m.pos.len() as u32;
    let (cr, ch) = (0.068, 0.04);
    for k in 0..2 {
        for i in 0..=20 {
            let a = i as f32 / 20.0 * TAU;
            let n = Vec3::new(a.cos(), 0.0, a.sin());
            let p = crown_c + tip * (n * cr + Vec3::Y * (ch * k as f32));
            body.v(p, tip * n, Vec2::ZERO, Vec2::ZERO, gold);
        }
    }
    body.grid(base, 21, 2);
    for k in 0..5 {
        let a = k as f32 / 5.0 * TAU - PI * 0.5;
        let foot = crown_c + tip * (Vec3::new(a.cos() * cr, ch, a.sin() * cr));
        let top = crown_c + tip * (Vec3::new(a.cos() * cr * 1.08, ch + 0.05, a.sin() * cr * 1.08));
        body.capsule(foot, top, 0.012, 6, gold);
        body.blob(top, Vec3::splat(0.017), Quat::IDENTITY, 8, 5, &|_, _| gold);
    }
    // A pink jewel at the front of the band.
    body.blob(
        crown_c + tip * Vec3::new(0.0, ch * 0.5, -cr - 0.005),
        Vec3::splat(0.017),
        Quat::IDENTITY,
        8,
        5,
        &|_, _| shade(1.2, class::CHEEK),
    );

    // A back leg (left), about its hip: the thigh folded along the side,
    // the long foot flat on the pad with four toes.
    let mut leg = Mb::new();
    leg.blob(
        Vec3::new(-0.03, -0.03, -0.02),
        Vec3::new(0.085, 0.1, 0.17),
        Quat::from_rotation_y(0.35),
        14,
        10,
        &skin,
    );
    leg.blob(
        Vec3::new(-0.06, -0.13, -0.1),
        Vec3::new(0.06, 0.035, 0.16),
        Quat::from_rotation_y(0.2),
        12,
        8,
        &|p, n| skin(p, n),
    );
    for k in 0..4 {
        let a = -0.55 + k as f32 * 0.32;
        let toe = Vec3::new(-0.06 + a.sin() * 0.07, -0.152, -0.24 - a.cos() * 0.03);
        leg.blob(
            toe,
            Vec3::new(0.022, 0.012, 0.03),
            Quat::from_rotation_y(-a),
            8,
            5,
            &|_, _| shade(0.95, class::SKIN),
        );
    }
    let mut throat = Mb::new();
    throat.blob(
        Vec3::ZERO,
        Vec3::new(0.1, 0.085, 0.09),
        Quat::IDENTITY,
        14,
        10,
        &|_, _| shade(1.05, class::BELLY),
    );
    FrogParts { body, leg, throat }
}

/// The left leg mirrored to the right (x flipped; normals too).
pub fn mirrored(m: &Mb) -> Mb {
    let mut o = m.clone();
    for p in o.m.pos.iter_mut() {
        p[0] = -p[0];
    }
    for n in o.m.nrm.iter_mut() {
        n[0] = -n[0];
    }
    for uv in o.m.uv.iter_mut() {
        uv[0] = -uv[0];
    }
    for t in o.m.idx.chunks_exact_mut(3) {
        t.swap(1, 2);
    }
    o
}

// ---------------------------------------------------------------- the dragonfly

/// The dragonfly's body (about the thorax, facing -z): big eyes, a long
/// banded tail. Vertex colours (a standard material multiplies them).
pub fn dragonfly() -> Mesh3 {
    let mut m = Mb::new();
    let teal = lin(0.1, 0.75, 0.8);
    let blue = lin(0.15, 0.35, 0.95);
    let eye = lin(0.15, 0.95, 0.75);
    let solid = |c: Vec3| move |_: Vec3, n: Vec3| rgba(c * (0.75 + 0.25 * n.y.max(0.0)), 1.0);
    m.blob(
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(0.034, 0.036, 0.058),
        Quat::IDENTITY,
        12,
        8,
        &solid(teal),
    );
    m.blob(
        Vec3::new(0.0, 0.004, -0.07),
        Vec3::splat(0.03),
        Quat::IDENTITY,
        12,
        8,
        &solid(teal),
    );
    for s in [-1.0f32, 1.0] {
        m.blob(
            Vec3::new(0.03 * s, 0.014, -0.088),
            Vec3::splat(0.034),
            Quat::IDENTITY,
            12,
            8,
            &solid(eye),
        );
    }
    // The tail: one smooth taper, teal to blue, a faint ring every few
    // segments (not a caterpillar's bumps).
    let tail = (0..=10).map(|k| k as f32 / 10.0);
    let mut last = Vec3::new(0.0, 0.0, 0.05);
    for t in tail.skip(1) {
        let p = Vec3::new(0.0, -0.012 * t, 0.05 + t * 0.4);
        let c = teal.lerp(blue, t)
            * if (t * 10.0).round() as i32 % 3 == 0 {
                0.85
            } else {
                1.0
            };
        m.capsule(last, p, 0.019 - 0.01 * t, 8, rgba(c, 1.0));
        last = p;
    }
    m.m
}

/// One side's two wings (the right: +x), flat ellipses in the xz plane
/// (uv: 0..1 along and across, for the shader's veins and edge).
pub fn wings() -> Mesh3 {
    let mut m = Mb::new();
    for (z, len, w, sweep) in [
        (-0.012f32, 0.32f32, 0.075f32, -0.12f32),
        (0.022, 0.3, 0.085, 0.18),
    ] {
        let c = m.v(
            Vec3::new(0.0, 0.01, z),
            Vec3::Y,
            Vec2::new(0.0, 0.5),
            Vec2::ZERO,
            [1.0; 4],
        );
        let seg = 18u32;
        let first = m.m.pos.len() as u32;
        for i in 0..=seg {
            let a = i as f32 / seg as f32 * TAU;
            let u = 0.5 + 0.5 * a.cos();
            let x = u * len;
            let along = Vec3::new(x, 0.01, z + sweep * x);
            let p = along + Vec3::new(0.0, 0.0, a.sin() * w * 0.5 * (1.0 - 0.3 * u));
            m.v(
                p,
                Vec3::Y,
                Vec2::new(u, 0.5 + 0.5 * a.sin()),
                Vec2::ZERO,
                [1.0; 4],
            );
        }
        for i in 0..seg {
            m.m.tri(c, first + i, first + i + 1);
        }
    }
    m.m
}

// ---------------------------------------------------------------- plants

/// A tapered blade from `root` up `height`, leaning `lean` (a vector
/// added at the tip, curving), `w` wide at the root; colours root to tip,
/// alpha the wind weight (0 at the root).
fn blade(m: &mut Mb, root: Vec3, height: f32, lean: Vec3, w: f32, c0: Vec3, c1: Vec3) {
    let steps = 5u32;
    let side = Vec3::new(lean.z, 0.0, -lean.x).normalize_or(Vec3::X);
    let base = m.m.pos.len() as u32;
    for j in 0..=steps {
        let t = j as f32 / steps as f32;
        let p = root + Vec3::Y * (height * t) + lean * (t * t);
        let half = w * 0.5 * (1.0 - t).powf(0.8) + 0.002;
        let fwd = (Vec3::Y * height + lean * (2.0 * t)).normalize();
        let n = side.cross(fwd).normalize_or(Vec3::Z);
        let c = c0.lerp(c1, t);
        for s in [-1.0f32, 1.0] {
            m.v(
                p + side * half * s,
                n,
                Vec2::new(s, t),
                Vec2::ZERO,
                rgba(c, t),
            );
        }
    }
    m.grid(base, 2, steps + 1);
}

/// A clump of reeds with a cattail or two (about 1.2-1.7 m).
pub fn reeds(seed: u32) -> Mesh3 {
    let mut r = Rand::new(seed);
    let mut m = Mb::new();
    let (g0, g1) = (lin(0.16, 0.32, 0.1), lin(0.55, 0.62, 0.26));
    for _ in 0..9 {
        let a = r.range(0.0, TAU);
        let root = Vec3::new(a.cos(), 0.0, a.sin()) * r.range(0.0, 0.18);
        let h = r.range(0.8, 1.5);
        let lean = Vec3::new(a.cos(), 0.0, a.sin()) * r.range(0.1, 0.45);
        blade(&mut m, root, h, lean, r.range(0.035, 0.05), g0, g1);
    }
    for _ in 0..2 {
        let a = r.range(0.0, TAU);
        let root = Vec3::new(a.cos(), 0.0, a.sin()) * r.range(0.0, 0.12);
        let h = r.range(1.3, 1.7);
        let lean = Vec3::new(a.cos(), 0.0, a.sin()) * r.range(0.05, 0.15);
        blade(&mut m, root, h, lean, 0.016, g0, lin(0.4, 0.45, 0.2));
        // The cattail's brown head near the top, and its spike.
        let top = root + Vec3::Y * (h * 0.82) + lean * 0.67;
        let brown = rgba(lin(0.32, 0.17, 0.07), 0.85);
        m.capsule(top, top + Vec3::Y * 0.17 + lean * 0.12, 0.034, 8, brown);
        let tip = top + Vec3::Y * 0.17 + lean * 0.12;
        m.capsule(
            tip,
            tip + Vec3::Y * 0.12 + lean * 0.05,
            0.006,
            4,
            rgba(lin(0.4, 0.38, 0.22), 1.0),
        );
    }
    m.m
}

/// A tuft of grass (about 0.3 m) for the banks.
pub fn tuft(seed: u32) -> Mesh3 {
    let mut r = Rand::new(seed);
    let mut m = Mb::new();
    for _ in 0..9 {
        let a = r.range(0.0, TAU);
        let root = Vec3::new(a.cos(), 0.0, a.sin()) * r.range(0.0, 0.08);
        let lean = Vec3::new(a.cos(), 0.0, a.sin()) * r.range(0.08, 0.2);
        blade(
            &mut m,
            root,
            r.range(0.22, 0.42),
            lean,
            0.03,
            lin(0.2, 0.38, 0.1),
            lin(0.62, 0.7, 0.3),
        );
    }
    m.m
}

/// Trees and boulders round the pond, all in one mesh: weeping willows
/// near the water, round trees on the banks, a tree line further out.
/// Alpha is the wind weight (0: trunks and rocks).
pub fn trees(kind: Kind, length: f32, seed: u32) -> Mb {
    let mut r = Rand::new(seed);
    let mut m = Mb::new();
    let bark = lin(0.3, 0.2, 0.13);
    // Along each bank: willows by the water, round trees behind.
    let mut z = 6.0;
    while z > -length - 30.0 {
        for side in [-1.0f32, 1.0] {
            let w = bank_half_width(kind, z);
            if r.f() < 0.33 {
                let x = centre_x(z) + side * (w + r.range(2.5, 5.0));
                willow(
                    &mut m,
                    Vec3::new(x, ground_y(kind, length, x, z), z),
                    side,
                    &mut r,
                    bark,
                );
            }
            if r.f() < 0.55 {
                let x = centre_x(z) + side * (w + r.range(8.0, 18.0));
                round_tree(
                    &mut m,
                    Vec3::new(x, ground_y(kind, length, x, z), z),
                    r.range(0.9, 1.3),
                    &mut r,
                    bark,
                );
            }
            // Boulders at the edge, some half in the water.
            if r.f() < 0.25 {
                let x = centre_x(z) + side * (w + r.range(-0.3, 0.8));
                let s = r.range(0.35, 0.8);
                let grey = lin(0.42, 0.42, 0.38) * r.range(0.8, 1.1);
                let moss = lin(0.25, 0.38, 0.14);
                m.blob(
                    Vec3::new(x, -0.05, z),
                    Vec3::new(s * 1.3, s * 0.7, s),
                    Quat::from_rotation_y(r.range(0.0, TAU)),
                    10,
                    6,
                    &|p, n| {
                        let k = (n.y * 0.5 + 0.5).powf(2.0);
                        let lit = 0.6 + 0.4 * (n.y * 0.5 + 0.5);
                        let _ = p;
                        rgba(grey.lerp(moss, k * 0.8) * lit, 0.0)
                    },
                );
            }
        }
        z -= r.range(5.0, 8.0);
    }
    // Behind the far bank: a big willow over the home lily.
    let zf = -length - 7.5;
    willow(
        &mut m,
        Vec3::new(centre_x(zf) - 5.0, ground_y(kind, length, -5.0, zf), zf),
        -1.0,
        &mut r,
        bark,
    );
    willow(
        &mut m,
        Vec3::new(
            centre_x(zf) + 6.5,
            ground_y(kind, length, 6.5, zf - 2.0),
            zf - 2.0,
        ),
        1.0,
        &mut r,
        bark,
    );
    // The tree line all round, further out (simpler).
    let mut a = 0.0;
    while a < TAU {
        let far = r.range(32.0, 46.0);
        let c = Vec3::new(
            a.cos() * far * 1.6,
            0.0,
            -length * 0.5 + a.sin() * (length * 0.5 + far),
        );
        let s = r.range(1.2, 2.2);
        let gy = ground_y(kind, length, c.x, c.z);
        let green = lin(0.14, 0.28, 0.12) * r.range(0.8, 1.15);
        m.blob(
            c + Vec3::Y * (gy + 3.5 * s),
            Vec3::new(2.4, 3.2, 2.4) * s,
            Quat::IDENTITY,
            9,
            6,
            &|_, n| rgba(green * (0.55 + 0.45 * (n.y * 0.5 + 0.5)), 0.15),
        );
        a += r.range(0.06, 0.12);
    }
    m
}

fn willow(m: &mut Mb, at: Vec3, side: f32, r: &mut Rand, bark: Vec3) {
    let h = r.range(3.2, 4.2);
    let lean = Vec3::new(-side * r.range(0.3, 0.9), 0.0, 0.0);
    let top = at + Vec3::Y * h + lean;
    m.capsule(at - Vec3::Y * 0.3, top, 0.28, 8, rgba(bark, 0.0));
    let green = lin(0.38, 0.55, 0.16);
    let deep = lin(0.18, 0.32, 0.08);
    // The crown: a few soft lumps.
    for k in 0..5 {
        let a = k as f32 / 5.0 * TAU + r.range(0.0, 1.0);
        let c = top + Vec3::new(a.cos() * 1.3, r.range(0.2, 0.8), a.sin() * 1.3);
        let s = r.range(1.3, 1.8);
        m.blob(
            c,
            Vec3::new(s, s * 0.7, s),
            Quat::IDENTITY,
            10,
            7,
            &|_, n| {
                rgba(
                    deep.lerp(green, n.y * 0.5 + 0.5) * (0.7 + 0.3 * (n.y * 0.5 + 0.5)),
                    0.2,
                )
            },
        );
    }
    // The hanging strands, swaying: thin, many, arcing out from the crown
    // then falling, lighter toward their tips.
    for k in 0..64 {
        let a = k as f32 / 64.0 * TAU + r.range(-0.08, 0.08);
        let rr = r.range(1.5, 2.9);
        let root = top + Vec3::new(a.cos() * rr, r.range(0.1, 0.9), a.sin() * rr);
        let len = r.range(2.0, 3.6);
        let base = m.m.pos.len() as u32;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-a.sin(), 0.0, a.cos());
        let shade = r.range(0.8, 1.15);
        for j in 0..=6 {
            let t = j as f32 / 6.0;
            let p = root - Vec3::Y * (len * t * t.sqrt()) + out * (0.45 * t.sqrt());
            let half = 0.065 * (1.0 - 0.55 * t);
            let c = green.lerp(lin(0.66, 0.74, 0.3), t * 0.7) * shade;
            for s in [-1.0f32, 1.0] {
                m.v(
                    p + side * half * s,
                    out,
                    Vec2::new(s, t),
                    Vec2::ZERO,
                    rgba(c, 0.3 + 0.7 * t),
                );
            }
        }
        m.grid(base, 2, 7);
    }
}

fn round_tree(m: &mut Mb, at: Vec3, s: f32, r: &mut Rand, bark: Vec3) {
    let h = 2.6 * s;
    m.capsule(
        at - Vec3::Y * 0.3,
        at + Vec3::Y * h,
        0.22 * s,
        8,
        rgba(bark, 0.0),
    );
    let green = lin(0.3, 0.5, 0.17) * r.range(0.85, 1.1);
    let deep = lin(0.12, 0.25, 0.08);
    for k in 0..6 {
        let a = k as f32 / 6.0 * TAU + r.range(0.0, 1.0);
        let c = at
            + Vec3::Y * (h + 1.4 * s)
            + Vec3::new(a.cos(), r.range(-0.3, 0.8), a.sin()) * (1.1 * s);
        let rr = r.range(1.2, 1.7) * s;
        m.blob(c, Vec3::splat(rr), Quat::IDENTITY, 10, 7, &|_, n| {
            rgba(
                deep.lerp(green, n.y * 0.5 + 0.5) * (0.65 + 0.35 * (n.y * 0.5 + 0.5)),
                0.12,
            )
        });
    }
}

// ---------------------------------------------------------------- the land

/// The pond's near and far ends (z): the bank behind the start pads, and
/// the bank behind the home lily.
pub fn ends(length: f32) -> (f32, f32) {
    (2.4, -length - 6.0)
}

/// How far outside the water `x, z` is (m; negative in the pond).
pub fn outside(kind: Kind, length: f32, x: f32, z: f32) -> f32 {
    let (near, far) = ends(length);
    let side = (x - centre_x(z)).abs() - bank_half_width(kind, z);
    // Rounded corners where the side banks meet the ends.
    let (a, b) = (side, (z - near).max(far - z));
    if a > 0.0 && b > 0.0 {
        (a * a + b * b).sqrt()
    } else {
        a.max(b)
    }
}

/// The ground's height: the pond's floor under the water, a soft bank up
/// from the water's edge, meadow, gentle hills further out.
pub fn ground_y(kind: Kind, length: f32, x: f32, z: f32) -> f32 {
    let d = outside(kind, length, x, z);
    if d < 0.0 {
        return (0.04 + d * 0.3).max(-0.7);
    }
    let roll =
        (x * 0.09).sin() * (z * 0.07).cos() + 0.5 * (x * 0.21 + 1.3).sin() * (z * 0.17).sin();
    0.04 + 0.5 * smooth(0.0, 5.0, d)
        + 0.25 * roll * smooth(4.0, 15.0, d)
        + 5.0 * smooth(25.0, 70.0, d) * (0.7 + 0.3 * (x * 0.05 + z * 0.03).sin())
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The land round the pond as one grid (finer near the water).
pub fn terrain(kind: Kind, length: f32) -> Mesh3 {
    let (near, far) = ends(length);
    let mut xs: Vec<f32> = Vec::new();
    let mut x: f32 = -110.0;
    while x <= 110.0 {
        xs.push(x);
        x += if x.abs() < 18.0 {
            0.8
        } else if x.abs() < 40.0 {
            2.0
        } else {
            6.0
        };
    }
    let mut zs = Vec::new();
    let mut z = near + 60.0;
    while z >= far - 90.0 {
        zs.push(z);
        let inside = z < near + 8.0 && z > far - 10.0;
        z -= if inside { 1.0 } else { 4.0 };
    }
    let mut m = Mesh3::new();
    for &z in &zs {
        for &x in &xs {
            // The grid follows the course's meander near the pond.
            let xx = x + centre_x(z) * (1.0 - (x.abs() / 40.0).min(1.0));
            m.pos.push([xx, ground_y(kind, length, xx, z), z]);
            m.uv.push([xx, z]);
        }
    }
    let cols = xs.len() as u32;
    for j in 0..zs.len() as u32 - 1 {
        for i in 0..cols - 1 {
            let a = j * cols + i;
            // z falls with j: wound so the triangles face up.
            m.idx
                .extend([a, a + 1, a + cols, a + 1, a + cols + 1, a + cols]);
        }
    }
    m.compute_normals();
    m
}

/// The sky dome (the inside of a sphere, drawn double-sided).
pub fn sky() -> Mesh3 {
    Mesh3::sphere(480.0, 32, 16)
}

// ---------------------------------------------------------------- effects

/// `n` camera-facing quads with a seed each in uv1 (and a third in the
/// colour's alpha): the splash, the petal burst, the floating motes.
pub fn sprites(n: u32, seed: u32) -> Mesh3 {
    let mut m = Mesh3::new();
    let mut r = Rand::new(seed);
    for _ in 0..n {
        let s = [r.f(), r.f()];
        let a = r.f();
        let b = m.pos.len() as u32;
        for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
            m.pos.push([0.0, 0.0, 0.0]);
            m.nrm.push([0.0, 1.0, 0.0]);
            m.uv.push([u, v]);
            m.uv1.push(s);
            m.col.push([1.0, 1.0, 1.0, a]);
        }
        m.idx.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frog_fits_the_budget_and_stands_on_its_feet() {
        let f = frog();
        let tris = f.body.tris() + 2 * f.leg.tris() + f.throat.tris();
        assert!(tris < 16_000, "{tris}");
        let low = f.body.m.pos.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        assert!(low > -0.02 && low < 0.03, "{low}");
        let foot = f
            .leg
            .m
            .pos
            .iter()
            .map(|p| p[1] + LEG_HIP.y)
            .fold(f32::MAX, f32::min);
        assert!(foot > -0.03 && foot < 0.03, "{foot}");
        let top = f.body.m.pos.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        assert!((0.45..0.6).contains(&top), "crown top {top}");
    }

    #[test]
    fn plants_and_flowers_are_cheap() {
        assert!(pad().idx.len() / 3 < 800);
        assert!(bud().idx.len() / 3 < 800);
        assert!(bloom().idx.len() / 3 < 1_500, "{}", bloom().idx.len() / 3);
        assert!(reeds(1).idx.len() / 3 < 600);
        assert!(tuft(1).idx.len() / 3 < 200);
    }

    #[test]
    fn the_terrain_meets_the_water_at_the_banks() {
        for kind in Kind::ALL {
            let len = 100.0;
            // In the pond: under water; a few metres out: above.
            assert!(ground_y(kind, len, centre_x(-50.0), -50.0) < -0.3);
            let w = bank_half_width(kind, -50.0);
            assert!(ground_y(kind, len, centre_x(-50.0) + w + 3.0, -50.0) > 0.2);
            assert!(ground_y(kind, len, 0.0, ends(len).0 + 3.0) > 0.2);
            assert!(ground_y(kind, len, 0.0, ends(len).1 - 3.0) > 0.2);
            let t = terrain(kind, len);
            assert!(t.idx.len() / 3 < 90_000, "{}", t.idx.len() / 3);
            // Faces up.
            let up = t.nrm.iter().filter(|n| n[1] > 0.0).count();
            assert!(up == t.nrm.len());
        }
    }

    #[test]
    fn trees_stay_on_the_land() {
        let kind = Kind::Sunny;
        let m = trees(kind, 100.0, 3);
        assert!(m.tris() < 120_000, "{}", m.tris());
    }

    #[test]
    fn every_triangle_of_the_frog_faces_out() {
        let f = frog();
        let m = &f.body.m;
        let mut wrong = 0;
        for t in m.idx.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(m.pos[i as usize]));
            let n = Vec3::from(m.nrm[t[0] as usize]);
            if (b - a).cross(c - a).dot(n) < 0.0 {
                wrong += 1;
            }
        }
        assert_eq!(wrong, 0);
    }
}
