//! The art, all built in code on the title screen, once:
//! - the zombie in parts (the body with its head, sleepy and awake; an
//!   upper arm, a forearm with its mitten hand, a leg with its shoe; the
//!   droopy and the perky party hat; the band leader's cap and his tuba),
//!   dressed by the zombie shader in each one's own colours;
//! - the town: the houses' walls (their windows, bricks and shop fronts are
//!   the façade shader's) and roofs, the cornices and chimneys, the ground,
//!   the fountain, the bandstand, street lamps, string lights' wires and
//!   bulbs, bunting, trees, benches, the bakery's awning and sign, the
//!   rooftop's parapet and props, the launch tubes, the church tower;
//! - quads and sprites for glows, mist, confetti and fireworks.
//!
//! Vertex colours are linear; their alpha is a class the game's shaders
//! read (shaders.rs). The zombie faces +Z (towards the players) with +Y
//! up; its parts hang from their joints along -Y.

use std::f32::consts::{PI, TAU};
use std::sync::atomic::{AtomicU32, Ordering};

use dadtainment_sdk::Vec2;
use dadtainment_sdk::scene3d::{Mesh3, Quat, Vec3};

use crate::party::Rand;
use crate::town::{self, House, Roof, Strand, Style};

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

/// The vertex classes (the alpha the shaders read).
pub mod class {
    // The zombie.
    pub const SKIN: f32 = 1.0;
    pub const LID: f32 = 0.92;
    pub const JACKET: f32 = 0.84;
    pub const SHIRT: f32 = 0.76;
    pub const TROUSERS: f32 = 0.68;
    pub const SHOE: f32 = 0.6;
    pub const EYE: f32 = 0.52;
    pub const PUPIL: f32 = 0.44;
    pub const MOUTH: f32 = 0.36;
    pub const HAIR: f32 = 0.28;
    pub const HAT: f32 = 0.2;
    pub const TRIM: f32 = 0.12;
    pub const BOW: f32 = 0.04;
    // Props.
    pub const STONE: f32 = 1.0;
    pub const IRON: f32 = 0.9;
    pub const GLASS: f32 = 0.8;
    pub const WOOD: f32 = 0.7;
    pub const CLOTH: f32 = 0.6;
    pub const PAINT: f32 = 0.5;
    pub const BRASS: f32 = 0.4;
    pub const SLATE: f32 = 0.3;
    pub const LEAF: f32 = 0.2;
    pub const COPPER: f32 = 0.1;
    pub const WATER: f32 = 0.02;
    // Façades: their style.
    pub const PLASTER: f32 = 1.0;
    pub const BRICK: f32 = 0.75;
    pub const SHOPS: f32 = 0.5;
    pub const BAKERY: f32 = 0.25;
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
    pub fn grid(&mut self, base: u32, cols: u32, rows: u32) {
        for j in 0..rows - 1 {
            for i in 0..cols - 1 {
                let a = base + j * cols + i;
                self.tri_out(a, a + 1, a + cols);
                self.tri_out(a + 1, a + cols + 1, a + cols);
            }
        }
    }

    /// An ellipsoid at `c` with radii `r`, turned by `rot`; `paint` gives
    /// each vertex its colour from its position and normal.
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
                    Vec2::new(i as f32 / seg as f32, j as f32 / rings as f32),
                    Vec2::new(wp.z, 0.0),
                    col,
                );
            }
        }
        self.grid(base, seg + 1, rings + 1);
    }

    /// A tube from `a` to `b` of radius `ra` at a, `rb` at b (rounded ends
    /// from two blobs).
    pub fn tube(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, seg: u32, col: [f32; 4]) {
        let axis = b - a;
        let len = axis.length();
        let rot = Quat::from_rotation_arc(Vec3::Y, axis / len.max(1e-5));
        let base = self.m.pos.len() as u32;
        for k in 0..2 {
            let r = if k == 0 { ra } else { rb };
            for i in 0..=seg {
                let th = i as f32 / seg as f32 * TAU;
                let n = rot * Vec3::new(th.cos(), 0.0, th.sin());
                let p = a + axis * k as f32 + n * r;
                self.v(
                    p,
                    n,
                    Vec2::new(i as f32 / seg as f32, k as f32),
                    Vec2::new(p.z, 0.0),
                    col,
                );
            }
        }
        self.grid(base, seg + 1, 2);
        let paint = move |_: Vec3, _: Vec3| col;
        self.blob(a, Vec3::splat(ra), Quat::IDENTITY, seg, seg / 2, &paint);
        self.blob(b, Vec3::splat(rb), Quat::IDENTITY, seg, seg / 2, &paint);
    }

    /// An open cylinder from `a` to `b` (radius `ra` at a, `rb` at b),
    /// without the tube's rounded ends: for thin parts whose ends don't
    /// show (arms, rails, threads, candles), at a fraction of the cost.
    pub fn rod(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, seg: u32, col: [f32; 4]) {
        let axis = b - a;
        let rot = Quat::from_rotation_arc(Vec3::Y, axis / axis.length().max(1e-5));
        let base = self.m.pos.len() as u32;
        for k in 0..2 {
            let r = if k == 0 { ra } else { rb };
            for i in 0..=seg {
                let th = i as f32 / seg as f32 * TAU;
                let n = rot * Vec3::new(th.cos(), 0.0, th.sin());
                self.v(
                    a + axis * k as f32 + n * r,
                    n,
                    Vec2::new(i as f32 / seg as f32, k as f32),
                    Vec2::ZERO,
                    col,
                );
            }
        }
        self.grid(base, seg + 1, 2);
    }

    /// A surface of revolution about +Y at `c`: `profile` is (radius,
    /// height) from the bottom up; uv is (angle 0..1, profile 0..1).
    pub fn lathe(&mut self, c: Vec3, profile: &[(f32, f32)], seg: u32, col: [f32; 4]) {
        let base = self.m.pos.len() as u32;
        let n = profile.len();
        for (j, &(r, y)) in profile.iter().enumerate() {
            // The profile's own slope gives the normal.
            let (pa, pb) = (profile[j.saturating_sub(1)], profile[(j + 1).min(n - 1)]);
            let (dr, dy) = (pb.0 - pa.0, pb.1 - pa.1);
            for i in 0..=seg {
                let th = i as f32 / seg as f32 * TAU;
                let d = Vec3::new(th.cos(), 0.0, th.sin());
                let nrm = (d * dy - Vec3::Y * dr).normalize_or(Vec3::Y);
                let p = c + d * r + Vec3::Y * y;
                self.v(
                    p,
                    nrm,
                    Vec2::new(i as f32 / seg as f32, j as f32 / (n - 1).max(1) as f32),
                    Vec2::new(0.0, 0.0),
                    col,
                );
            }
        }
        self.grid(base, seg + 1, n as u32);
    }

    /// A flat quad (corners in order round it), facing `n`; uv from `uv`.
    pub fn quad(&mut self, p: [Vec3; 4], n: Vec3, uv: [Vec2; 4], uv1: Vec2, col: [f32; 4]) {
        let i: Vec<u32> = (0..4).map(|k| self.v(p[k], n, uv[k], uv1, col)).collect();
        self.tri_out(i[0], i[1], i[2]);
        self.tri_out(i[0], i[2], i[3]);
    }

    /// A box from `lo` to `hi`, uvs in metres on each face.
    pub fn cuboid(&mut self, lo: Vec3, hi: Vec3, uv1: Vec2, col: [f32; 4]) {
        let s = hi - lo;
        for (n, u, v) in [
            (Vec3::X, Vec3::Z, Vec3::Y),
            (-Vec3::X, Vec3::Z, Vec3::Y),
            (Vec3::Z, Vec3::X, Vec3::Y),
            (-Vec3::Z, Vec3::X, Vec3::Y),
            (Vec3::Y, Vec3::X, Vec3::Z),
            (-Vec3::Y, Vec3::X, Vec3::Z),
        ] {
            let c = (lo + hi) * 0.5 + n * (s * 0.5);
            let (hu, hv) = (u * (s * 0.5), v * (s * 0.5));
            let (lu, lv) = ((s * u).length(), (s * v).length());
            let p = [c - hu - hv, c + hu - hv, c + hu + hv, c - hu + hv];
            let uv = [
                Vec2::new(0.0, 0.0),
                Vec2::new(lu, 0.0),
                Vec2::new(lu, lv),
                Vec2::new(0.0, lv),
            ];
            self.quad(p, n, uv, uv1, col);
        }
    }

    pub fn append(&mut self, other: &Mb) {
        let base = self.m.pos.len() as u32;
        self.m.pos.extend(&other.m.pos);
        self.m.nrm.extend(&other.m.nrm);
        self.m.uv.extend(&other.m.uv);
        self.m.uv1.extend(&other.m.uv1);
        self.m.col.extend(&other.m.col);
        self.m.idx.extend(other.m.idx.iter().map(|i| i + base));
    }
}

fn rgba(c: Vec3, a: f32) -> [f32; 4] {
    [c.x, c.y, c.z, a]
}

/// A zombie vertex colour: baked shading in red, the cheeks' blush mask in
/// green, the class in alpha.
fn zc(ao: f32, blush: f32, class: f32) -> [f32; 4] {
    [ao, blush, 0.0, class]
}

pub fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// ---------------------------------------------------------------- the zombie

/// Where the parts join the body (the body's origin is between the hips,
/// 0.86 m up; the shoulders and the head top are from there).
pub const HIP_HEIGHT: f32 = 0.86;
pub const SHOULDER: Vec3 = Vec3::new(0.215, 0.45, -0.01);
pub const HIP_JOINT: Vec3 = Vec3::new(0.095, 0.0, 0.0);
pub const UPPER_ARM: f32 = 0.27;
pub const FOREARM: f32 = 0.25;
/// The head turns about the neck here, and its middle is here.
pub const NECK: Vec3 = Vec3::new(0.0, 0.58, 0.0);
pub const HEAD: Vec3 = Vec3::new(0.0, 0.74, 0.035);
/// Where the hat sits, from the head's middle.
pub const HAT_ON: Vec3 = Vec3::new(0.012, 0.14, -0.01);

/// Which look the zombies wear (the `zlook` start option): 0 the party
/// zombie in its bow tie (this file); 1 the classic shambler, 2 ragged
/// townsfolk, 3 the frightful one (zlooks.rs). Set once at the start.
static ZLOOK: AtomicU32 = AtomicU32::new(0);

pub fn set_zlook(look: u32) {
    ZLOOK.store(look.min(crate::zlooks::LOOKS - 1), Ordering::Relaxed);
}

pub fn zlook() -> u32 {
    ZLOOK.load(Ordering::Relaxed)
}

/// The head's tilt: sleepy, it droops forward and to one side.
pub fn head_tilt(awake: bool) -> Quat {
    head_tilt_for(zlook(), awake)
}

/// The head's tilt in a look. The other looks hunch (zombie.rs), so their
/// heads lift back against it and cock to one side, the face still to
/// the front.
pub fn head_tilt_for(look: u32, awake: bool) -> Quat {
    match (look, awake) {
        (0, true) => Quat::from_rotation_x(-0.04),
        (0, false) => Quat::from_rotation_x(0.22) * Quat::from_rotation_z(0.13),
        (_, true) => Quat::from_rotation_x(-0.12),
        (_, false) => Quat::from_rotation_x(-0.1) * Quat::from_rotation_z(0.2),
    }
}

/// Where the hat sits, from the head's middle, in this look.
pub fn hat_on() -> Vec3 {
    if zlook() == 0 {
        HAT_ON
    } else {
        crate::zlooks::HAT_ON
    }
}

/// The body: hips, a pear of a torso in a jacket, the shirt's front and a
/// crooked bow tie, the neck and the head with its face, sleepy (eyes half
/// shut, a groaning "o") or awake (eyes open, a big smile, rosy cheeks).
pub fn body(awake: bool) -> Mesh3 {
    let mut m = Mb::new();
    let ao = |p: Vec3, n: Vec3| 0.72 + 0.2 * n.y.max(0.0) + 0.08 * smooth(-0.1, 0.5, p.y);
    let paint = |class: f32| move |p: Vec3, n: Vec3| zc(ao(p, n), 0.0, class);
    // Hips and torso (slumped a little).
    m.blob(
        Vec3::new(0.0, 0.03, 0.0),
        Vec3::new(0.175, 0.12, 0.13),
        Quat::IDENTITY,
        18,
        10,
        &paint(class::TROUSERS),
    );
    m.blob(
        Vec3::new(0.0, 0.17, 0.025),
        Vec3::new(0.19, 0.19, 0.16),
        Quat::IDENTITY,
        20,
        12,
        &paint(class::JACKET),
    );
    m.blob(
        Vec3::new(0.0, 0.36, -0.005),
        Vec3::new(0.205, 0.17, 0.135),
        Quat::from_rotation_x(0.12),
        20,
        12,
        &paint(class::JACKET),
    );
    // The shoulders, and the shirt's front in the jacket's opening.
    for s in [-1.0f32, 1.0] {
        m.blob(
            Vec3::new(s * 0.185, 0.43, -0.01),
            Vec3::new(0.085, 0.07, 0.085),
            Quat::IDENTITY,
            12,
            8,
            &paint(class::JACKET),
        );
    }
    m.blob(
        Vec3::new(0.0, 0.33, 0.115),
        Vec3::new(0.07, 0.15, 0.04),
        Quat::from_rotation_x(-0.1),
        12,
        8,
        &paint(class::SHIRT),
    );
    // Buttons on the jacket.
    for y in [0.12, 0.2] {
        m.blob(
            Vec3::new(0.06, y, 0.18),
            Vec3::splat(0.014),
            Quat::IDENTITY,
            8,
            4,
            &paint(class::TRIM),
        );
    }
    // The bow tie, crooked.
    let bow_rot = Quat::from_rotation_z(if awake { 0.05 } else { 0.32 });
    for s in [-1.0f32, 1.0] {
        let c = Vec3::new(0.0, 0.475, 0.12) + bow_rot * Vec3::new(s * 0.042, 0.0, 0.0);
        m.blob(
            c,
            Vec3::new(0.042, 0.03, 0.02),
            bow_rot * Quat::from_rotation_z(s * 0.25),
            10,
            6,
            &paint(class::BOW),
        );
    }
    m.blob(
        Vec3::new(0.0, 0.475, 0.13),
        Vec3::splat(0.018),
        Quat::IDENTITY,
        8,
        6,
        &paint(class::BOW),
    );
    // The neck.
    m.tube(
        Vec3::new(0.0, 0.47, 0.0),
        NECK + Vec3::new(0.0, 0.04, 0.02),
        0.056,
        0.05,
        12,
        zc(0.8, 0.0, class::SKIN),
    );
    // The head and its face, turned by the head's tilt about the neck.
    let tilt = head_tilt(awake);
    let at = |p: Vec3| NECK + tilt * (HEAD + p - NECK);
    let rot = |q: Quat| tilt * q;
    let cheeks = [
        Vec3::new(-0.085, -0.035, 0.105),
        Vec3::new(0.085, -0.035, 0.105),
    ];
    let head_paint = move |p: Vec3, n: Vec3| {
        let local = tilt.inverse() * (p - NECK) + NECK - HEAD;
        let blush = if awake {
            cheeks
                .iter()
                .map(|c| 1.0 - smooth(0.02, 0.055, local.distance(*c)))
                .fold(0.0, f32::max)
        } else {
            0.0
        };
        zc(0.78 + 0.22 * n.y.max(0.0).sqrt(), blush, class::SKIN)
    };
    m.blob(
        at(Vec3::ZERO),
        Vec3::new(0.148, 0.162, 0.145),
        rot(Quat::IDENTITY),
        24,
        16,
        &head_paint,
    );
    // A soft jaw and the nose.
    m.blob(
        at(Vec3::new(0.0, -0.075, 0.035)),
        Vec3::new(0.12, 0.085, 0.11),
        rot(Quat::IDENTITY),
        16,
        10,
        &head_paint,
    );
    m.blob(
        at(Vec3::new(0.0, -0.005, 0.15)),
        Vec3::new(0.03, 0.028, 0.034),
        rot(Quat::from_rotation_x(-0.3)),
        10,
        8,
        &head_paint,
    );
    for s in [-1.0f32, 1.0] {
        // Ears.
        m.blob(
            at(Vec3::new(s * 0.145, 0.0, -0.01)),
            Vec3::new(0.028, 0.048, 0.03),
            rot(Quat::IDENTITY),
            10,
            8,
            &head_paint,
        );
        // Eyes: the whites, the pupils (looking up a little when awake).
        let eye = Vec3::new(s * 0.056, 0.03, 0.117);
        m.blob(
            at(eye),
            Vec3::new(0.042, 0.047, 0.03),
            rot(Quat::IDENTITY),
            12,
            10,
            &paint(class::EYE),
        );
        let (py, pr) = if awake {
            (0.034, 0.021)
        } else {
            (0.018, 0.016)
        };
        m.blob(
            at(Vec3::new(s * 0.052, py, 0.143)),
            Vec3::new(pr, pr, 0.008),
            rot(Quat::IDENTITY),
            10,
            6,
            &paint(class::PUPIL),
        );
        if awake {
            // A sparkle in each eye.
            m.blob(
                at(Vec3::new(s * 0.052 + 0.007, py + 0.008, 0.151)),
                Vec3::splat(0.005),
                rot(Quat::IDENTITY),
                6,
                4,
                &paint(class::EYE),
            );
        }
        // Lids: half shut, or up high.
        let (lc, lr) = if awake {
            (
                Vec3::new(s * 0.056, 0.078, 0.112),
                Vec3::new(0.046, 0.018, 0.03),
            )
        } else {
            (
                Vec3::new(s * 0.056, 0.046, 0.12),
                Vec3::new(0.047, 0.031, 0.034),
            )
        };
        m.blob(at(lc), lr, rot(Quat::IDENTITY), 12, 8, &paint(class::LID));
        // Brows: droopy, or raised in a happy arch.
        let (b0, b1) = if awake {
            (
                Vec3::new(s * 0.022, 0.108, 0.128),
                Vec3::new(s * 0.088, 0.114, 0.116),
            )
        } else {
            (
                Vec3::new(s * 0.024, 0.088, 0.13),
                Vec3::new(s * 0.09, 0.07, 0.118),
            )
        };
        m.tube(at(b0), at(b1), 0.009, 0.007, 6, zc(0.9, 0.0, class::HAIR));
    }
    // The mouth: a sleepy groan, or a big smile.
    if awake {
        for k in -5..=5 {
            let x = k as f32 * 0.0115;
            m.blob(
                at(Vec3::new(x, -0.078 + x * x * 7.0, 0.136 - x.abs() * 0.35)),
                Vec3::new(0.011, 0.012, 0.008),
                rot(Quat::IDENTITY),
                8,
                6,
                &paint(class::MOUTH),
            );
        }
    } else {
        m.blob(
            at(Vec3::new(0.0, -0.08, 0.13)),
            Vec3::new(0.026, 0.021, 0.014),
            rot(Quat::IDENTITY),
            10,
            8,
            &paint(class::MOUTH),
        );
    }
    // Tufts of hair at the back and sides (the hat sits on top).
    for (x, y, z, r) in [
        (0.0, 0.03, -0.12, 0.09),
        (-0.11, 0.04, -0.06, 0.05),
        (0.11, 0.05, -0.07, 0.05),
        (0.05, 0.12, -0.06, 0.05),
    ] {
        m.blob(
            at(Vec3::new(x, y, z)),
            Vec3::new(r, r * 0.7, r * 0.8),
            rot(Quat::IDENTITY),
            10,
            6,
            &paint(class::HAIR),
        );
    }
    m.m
}

/// An upper arm (a sleeve) from the shoulder down -Y.
pub fn upper_arm() -> Mesh3 {
    let mut m = Mb::new();
    m.tube(
        Vec3::ZERO,
        Vec3::new(0.0, -UPPER_ARM, 0.0),
        0.058,
        0.05,
        12,
        zc(0.85, 0.0, class::JACKET),
    );
    m.m
}

/// A forearm from the elbow down -Y: the sleeve, the shirt's cuff and a
/// mitten of a hand, its palm facing +Z and its thumb to +X.
pub fn forearm() -> Mesh3 {
    let mut m = Mb::new();
    m.tube(
        Vec3::ZERO,
        Vec3::new(0.0, -0.19, 0.0),
        0.05,
        0.046,
        12,
        zc(0.85, 0.0, class::JACKET),
    );
    m.blob(
        Vec3::new(0.0, -0.205, 0.0),
        Vec3::new(0.046, 0.022, 0.046),
        Quat::IDENTITY,
        10,
        6,
        &|_, _| zc(0.9, 0.0, class::SHIRT),
    );
    let skin = |_: Vec3, n: Vec3| zc(0.78 + 0.2 * n.z.abs(), 0.0, class::SKIN);
    m.blob(
        Vec3::new(0.0, -FOREARM - 0.045, 0.0),
        Vec3::new(0.052, 0.07, 0.03),
        Quat::IDENTITY,
        14,
        10,
        &skin,
    );
    // Finger tips, and the thumb.
    for k in 0..4 {
        let x = (k as f32 - 1.5) * 0.024;
        m.blob(
            Vec3::new(x, -FOREARM - 0.112 + (x.abs() * 0.4), 0.0),
            Vec3::new(0.013, 0.026, 0.017),
            Quat::IDENTITY,
            8,
            6,
            &skin,
        );
    }
    m.blob(
        Vec3::new(0.05, -FOREARM - 0.03, 0.012),
        Vec3::new(0.016, 0.032, 0.017),
        Quat::from_rotation_z(0.6),
        8,
        6,
        &skin,
    );
    m.m
}

/// The same part mirrored left to right (the other side's arm).
pub fn mirrored(src: &Mesh3) -> Mesh3 {
    let mut m = src.clone();
    for p in &mut m.pos {
        p[0] = -p[0];
    }
    for n in &mut m.nrm {
        n[0] = -n[0];
    }
    for t in m.idx.chunks_exact_mut(3) {
        t.swap(1, 2);
    }
    m
}

/// A leg from the hip down -Y: the trousers and a big old shoe.
pub fn leg() -> Mesh3 {
    let mut m = Mb::new();
    m.tube(
        Vec3::ZERO,
        Vec3::new(0.0, -0.72, 0.01),
        0.075,
        0.06,
        12,
        zc(0.8, 0.0, class::TROUSERS),
    );
    m.blob(
        Vec3::new(0.0, -0.8, 0.055),
        Vec3::new(0.068, 0.055, 0.125),
        Quat::IDENTITY,
        14,
        8,
        &|_, n| zc(0.75 + 0.25 * n.y.max(0.0), 0.0, class::SHOE),
    );
    m.m
}

/// A party hat: a striped cone with a pompom, perky or drooping over.
/// Its base sits on the head (the origin); uv.x goes round it, uv.y up.
pub fn hat(droopy: bool) -> Mesh3 {
    let mut m = Mb::new();
    let (seg, rings) = (16u32, 10u32);
    let (r0, h) = (0.078, 0.27);
    // The cone's axis: straight up, or bending over to one side.
    let axis = |t: f32| -> Vec3 {
        if droopy {
            let a = t * t * 1.6;
            Vec3::new(a.sin() * h * 0.62, (a.sin() / a.max(1e-3)) * h * t, 0.0)
                + Vec3::new(0.0, 0.0, 0.0)
        } else {
            Vec3::new(0.0, h * t, 0.0)
        }
    };
    let base = m.m.pos.len() as u32;
    for j in 0..=rings {
        let t = j as f32 / rings as f32;
        let c = axis(t);
        let tangent = (axis((t + 0.01).min(1.0)) - axis((t - 0.01).max(0.0))).normalize_or(Vec3::Y);
        let side = tangent.cross(Vec3::Z).normalize_or(Vec3::X);
        let fwd = side.cross(tangent);
        let r = r0 * (1.0 - t) + 0.004;
        for i in 0..=seg {
            let a = i as f32 / seg as f32 * TAU;
            let d = side * a.cos() + fwd * a.sin();
            let n = (d + tangent * (r0 / h)).normalize();
            m.v(
                c + d * r,
                n,
                Vec2::new(i as f32 / seg as f32, t),
                Vec2::ZERO,
                zc(0.85 + 0.15 * n.y.max(0.0), 0.0, class::HAT),
            );
        }
    }
    m.grid(base, seg + 1, rings + 1);
    // The pompom on the tip, and a fluffy trim round the base.
    m.blob(
        axis(1.0),
        Vec3::splat(0.036),
        Quat::IDENTITY,
        10,
        8,
        &|_, _| zc(1.0, 0.0, class::TRIM),
    );
    for k in 0..10 {
        let a = k as f32 / 10.0 * TAU;
        m.blob(
            Vec3::new(a.cos() * r0, 0.006, a.sin() * r0),
            Vec3::new(0.022, 0.017, 0.022),
            Quat::IDENTITY,
            6,
            4,
            &|_, _| zc(0.95, 0.0, class::TRIM),
        );
    }
    m.m
}

/// The band leader's cap: a drum of a hat with a peak and a gold badge.
pub fn band_cap() -> Mesh3 {
    let mut m = Mb::new();
    m.lathe(
        Vec3::ZERO,
        &[
            (0.0, 0.0),
            (0.118, 0.0),
            (0.124, 0.02),
            (0.13, 0.11),
            (0.125, 0.125),
            (0.0, 0.13),
        ],
        18,
        zc(0.9, 0.0, class::HAT),
    );
    m.lathe(
        Vec3::new(0.0, 0.0, 0.0),
        &[(0.126, 0.012), (0.128, 0.035)],
        18,
        zc(1.0, 0.0, class::TRIM),
    );
    m.blob(
        Vec3::new(0.0, -0.005, 0.12),
        Vec3::new(0.11, 0.012, 0.07),
        Quat::from_rotation_x(0.25),
        12,
        4,
        &|_, _| zc(0.6, 0.0, class::SHOE),
    );
    m.blob(
        Vec3::new(0.0, 0.07, 0.128),
        Vec3::new(0.026, 0.026, 0.01),
        Quat::IDENTITY,
        10,
        6,
        &|_, _| zc(1.0, 0.0, class::BOW),
    );
    m.m
}

/// The tuba (brass, for a standard metallic material): the bell up over
/// the shoulder, the coiled body, the valves, the mouthpiece. Held in
/// front of the belly; origin there.
pub fn tuba() -> Mesh3 {
    let mut m = Mb::new();
    let c = [1.0, 1.0, 1.0, 1.0];
    // The coil: a fat ring in front of the belly.
    let n = 18;
    for k in 0..n {
        let a0 = k as f32 / n as f32 * TAU;
        let a1 = (k + 1) as f32 / n as f32 * TAU;
        let p = |a: f32| Vec3::new(a.cos() * 0.13, a.sin() * 0.16 + 0.02, 0.08);
        m.tube(p(a0), p(a1), 0.045, 0.045, 10, c);
    }
    // Up to the bell, which opens over the right shoulder.
    m.tube(
        Vec3::new(0.12, 0.08, 0.08),
        Vec3::new(0.16, 0.35, 0.03),
        0.05,
        0.075,
        12,
        c,
    );
    m.lathe(
        Vec3::new(0.16, 0.33, 0.03),
        &[
            (0.075, 0.0),
            (0.1, 0.08),
            (0.15, 0.15),
            (0.22, 0.2),
            (0.215, 0.205),
            (0.12, 0.19),
        ],
        20,
        c,
    );
    // Valves and the mouthpiece.
    for k in 0..3 {
        m.tube(
            Vec3::new(-0.04 + k as f32 * 0.035, 0.0, 0.14),
            Vec3::new(-0.04 + k as f32 * 0.035, 0.12, 0.14),
            0.016,
            0.016,
            8,
            c,
        );
    }
    m.tube(
        Vec3::new(-0.08, 0.12, 0.08),
        Vec3::new(-0.04, 0.32, 0.02),
        0.018,
        0.012,
        8,
        c,
    );
    m.m
}

/// The mariachi leader's guitarrón (the big bass guitar, one wood
/// material): its deep rounded body held across the belly, the neck up to
/// the left, the head with its pegs, the strings. Origin as the tuba's.
pub fn guitarron() -> Mesh3 {
    let mut m = Mb::new();
    let c = [1.0, 1.0, 1.0, 1.0];
    let lean = Quat::from_rotation_z(0.55);
    let paint = move |_: Vec3, _: Vec3| c;
    // The body: a wide flat front, a deep bulging back.
    m.blob(
        Vec3::new(0.0, -0.02, 0.06),
        Vec3::new(0.25, 0.27, 0.035),
        lean,
        22,
        10,
        &paint,
    );
    m.blob(
        Vec3::new(0.0, -0.02, 0.02),
        Vec3::new(0.24, 0.26, 0.09),
        lean,
        22,
        12,
        &paint,
    );
    // The neck up to the left, and the head with its pegs.
    let up = lean * Vec3::Y;
    let neck0 = Vec3::new(0.0, -0.02, 0.07) + up * 0.24;
    let neck1 = neck0 + up * 0.4;
    m.tube(neck0, neck1, 0.032, 0.026, 8, c);
    m.blob(
        neck1 + up * 0.07,
        Vec3::new(0.045, 0.08, 0.018),
        lean,
        10,
        6,
        &paint,
    );
    for k in 0..3 {
        for s in [-1.0f32, 1.0] {
            let p = neck1 + up * (0.03 + k as f32 * 0.04) + lean * Vec3::X * (s * 0.05);
            m.tube(p, p + lean * Vec3::X * (s * 0.025), 0.007, 0.007, 4, c);
        }
    }
    // The bridge and the strings.
    let bridge = Vec3::new(0.0, -0.02, 0.1) - up * 0.13;
    m.blob(bridge, Vec3::new(0.07, 0.014, 0.01), lean, 8, 4, &paint);
    for k in 0..6 {
        let off = lean * Vec3::X * ((k as f32 - 2.5) * 0.011);
        m.tube(
            bridge + off,
            neck1 + off * 0.6 + Vec3::Z * 0.03,
            0.0018,
            0.0018,
            3,
            c,
        );
    }
    m.m
}

/// The ghosts' band leader's violin and bow (the props shader's classes),
/// in the body's frame (the leader's own left is +X): the violin under the
/// chin on the left shoulder, its neck out to the left hand; the bow from
/// the right hand across the strings.
pub fn violin() -> Mesh3 {
    let mut m = Mb::new();
    let wood = rgba(lin(0.55, 0.22, 0.06), class::WOOD);
    let dark = rgba(lin(0.03, 0.025, 0.02), class::IRON);
    let hair = rgba(lin(0.92, 0.9, 0.84), class::PAINT);
    let chin = Vec3::new(0.07, 0.56, 0.08);
    let hand = Vec3::new(0.172, 0.451, 0.374);
    let dir = (hand - chin).normalize();
    let rot = Quat::from_rotation_arc(Vec3::Z, dir);
    let paint = move |_: Vec3, _: Vec3| wood;
    // The body: a lower and an upper bout, a waist between.
    m.blob(
        chin + dir * 0.06,
        Vec3::new(0.085, 0.032, 0.075),
        rot,
        16,
        8,
        &paint,
    );
    m.blob(
        chin + dir * 0.165,
        Vec3::new(0.07, 0.03, 0.065),
        rot,
        16,
        8,
        &paint,
    );
    // The neck and fingerboard out to the hand, the scroll.
    m.tube(chin + dir * 0.2, hand + dir * 0.02, 0.016, 0.014, 6, dark);
    m.blob(
        hand + dir * 0.055,
        Vec3::new(0.022, 0.03, 0.035),
        rot,
        8,
        6,
        &paint,
    );
    // The bow: from the right hand, across the strings near the bridge.
    let grip = Vec3::new(-0.061, 0.305, 0.286);
    let bridge = chin + dir * 0.09 + rot * Vec3::Y * 0.045;
    let b = (bridge - grip).normalize();
    let (b0, b1) = (grip - b * 0.06, grip + b * 0.56);
    m.tube(b0, b1, 0.007, 0.005, 5, dark);
    let off = rot * Vec3::Y * 0.018;
    m.tube(
        b0 + b * 0.04 + off,
        b1 - b * 0.02 + off,
        0.004,
        0.004,
        4,
        hair,
    );
    m.m
}

/// The mummies' band leader's harp (painted wood and gold), held upright
/// in front, the strings between the hands: the sound box rising to the
/// right, the pillar on the left with its lotus top, the curved neck
/// across the top.
pub fn harp() -> Mesh3 {
    let mut m = Mb::new();
    let wood = rgba(lin(0.42, 0.22, 0.1), class::WOOD);
    let gold = rgba(lin(0.95, 0.72, 0.22), class::BRASS);
    let blue = rgba(lin(0.08, 0.22, 0.62), class::PAINT);
    let string = rgba(lin(0.95, 0.9, 0.75), class::PAINT);
    let z = 0.38;
    let foot = Vec3::new(0.02, -0.12, z);
    let top_box = Vec3::new(0.24, 0.72, z);
    let top_pillar = Vec3::new(-0.24, 0.62, z);
    m.tube(foot, top_box, 0.065, 0.028, 10, wood);
    for k in 0..4 {
        let t = 0.18 + k as f32 * 0.2;
        let p = foot.lerp(top_box, t);
        m.tube(
            p - (top_box - foot).normalize() * 0.012,
            p + (top_box - foot).normalize() * 0.012,
            0.068 - 0.04 * t,
            0.068 - 0.04 * t,
            10,
            gold,
        );
    }
    m.tube(foot, top_pillar, 0.026, 0.024, 8, blue);
    m.blob(
        top_pillar + Vec3::Y * 0.03,
        Vec3::new(0.05, 0.06, 0.05),
        Quat::IDENTITY,
        10,
        6,
        &move |_, _| gold,
    );
    m.blob(
        foot,
        Vec3::new(0.07, 0.04, 0.07),
        Quat::IDENTITY,
        10,
        6,
        &move |_, _| gold,
    );
    // The neck: a gentle arch from the pillar over to the box.
    let neck =
        |t: f32| top_pillar.lerp(top_box, t) + Vec3::Y * (0.16 * (t * std::f32::consts::PI).sin());
    for k in 0..8 {
        m.tube(
            neck(k as f32 / 8.0),
            neck((k + 1) as f32 / 8.0),
            0.026,
            0.026,
            6,
            gold,
        );
    }
    // The strings: from the box up to the neck.
    for k in 0..7 {
        let t = 0.3 + k as f32 * 0.1;
        let a = foot.lerp(top_box, t);
        let u = ((a.x - top_pillar.x) / (top_box.x - top_pillar.x)).clamp(0.02, 0.98);
        let b = neck(u);
        m.tube(a, Vec3::new(a.x, b.y - 0.02, z), 0.004, 0.004, 3, string);
    }
    m.m
}

/// The monsters' band leader's little portative organ, held at the chest:
/// a wooden case with its keyboard towards the hands, a row of gold pipes
/// on top, the red bellows behind.
pub fn organ() -> Mesh3 {
    let mut m = Mb::new();
    let wood = rgba(lin(0.3, 0.14, 0.07), class::WOOD);
    let gold = rgba(lin(0.95, 0.74, 0.3), class::BRASS);
    let ivory = rgba(lin(0.92, 0.88, 0.78), class::PAINT);
    let dark = rgba(lin(0.03, 0.02, 0.02), class::IRON);
    let red = rgba(lin(0.55, 0.05, 0.08), class::CLOTH);
    m.cuboid(
        Vec3::new(-0.22, 0.1, 0.24),
        Vec3::new(0.22, 0.25, 0.46),
        Vec2::ZERO,
        wood,
    );
    m.cuboid(
        Vec3::new(-0.2, 0.25, 0.38),
        Vec3::new(0.2, 0.27, 0.47),
        Vec2::ZERO,
        ivory,
    );
    for k in 0..7 {
        let x = -0.17 + k as f32 * 0.055;
        if k % 3 != 2 {
            m.cuboid(
                Vec3::new(x + 0.02, 0.27, 0.42),
                Vec3::new(x + 0.04, 0.285, 0.47),
                Vec2::ZERO,
                dark,
            );
        }
    }
    for k in 0..9 {
        let x = -0.18 + k as f32 * 0.045;
        let h = 0.2 + 0.3 * (1.0 - k as f32 / 8.0).powf(0.8);
        let base = Vec3::new(x, 0.25, 0.31);
        m.tube(base, base + Vec3::Y * h, 0.018, 0.018, 8, gold);
        m.blob(
            base + Vec3::new(0.0, 0.06, 0.016),
            Vec3::new(0.01, 0.012, 0.004),
            Quat::IDENTITY,
            6,
            3,
            &move |_, _| dark,
        );
    }
    m.cuboid(
        Vec3::new(-0.16, 0.12, 0.17),
        Vec3::new(0.16, 0.24, 0.24),
        Vec2::ZERO,
        red,
    );
    m.m
}

// ---------------------------------------------------------------- the town

/// Façade vertex: uv is (metres along the wall, metres up), uv1 is (the
/// house's seed 0..1, its wall height), the colour its wall colour and
/// the alpha its style.
fn style_class(s: Style) -> f32 {
    match s {
        Style::Plaster => class::PLASTER,
        Style::Brick => class::BRICK,
        Style::Shops => class::SHOPS,
        Style::Bakery => class::BAKERY,
    }
}

/// The houses' walls (the façade shader) and their roofs, cornices and
/// chimneys (the props shader), with the church tower.
pub fn houses(houses: &[House]) -> (Mesh3, Mesh3) {
    let mut walls = Mb::new();
    let mut tops = Mb::new();
    let mut r = Rand::new(5);
    for h in houses {
        let (x0, z0, x1, z1) = (h.min.0, h.min.1, h.max.0, h.max.1);
        let y = h.height;
        let seed = (h.seed % 997) as f32 / 997.0;
        let col = rgba(h.wall, style_class(h.style));
        let uv1 = Vec2::new(seed, y);
        // Four walls, uv along each from its left end as seen outside.
        let corners = [
            Vec3::new(x0, 0.0, z1),
            Vec3::new(x1, 0.0, z1),
            Vec3::new(x1, 0.0, z0),
            Vec3::new(x0, 0.0, z0),
        ];
        for k in 0..4 {
            let (a, b) = (corners[k], corners[(k + 1) % 4]);
            let len = a.distance(b);
            let n = (b - a).cross(Vec3::Y).normalize();
            walls.quad(
                [a, b, b + Vec3::Y * y, a + Vec3::Y * y],
                n,
                [
                    Vec2::new(0.0, 0.0),
                    Vec2::new(len, 0.0),
                    Vec2::new(len, y),
                    Vec2::new(0.0, y),
                ],
                uv1,
                col,
            );
        }
        // A cornice round the top, and a plinth.
        let stone = rgba(h.wall * 0.8 + Vec3::splat(0.06), class::STONE);
        tops.cuboid(
            Vec3::new(x0 - 0.18, y - 0.3, z0 - 0.18),
            Vec3::new(x1 + 0.18, y, z1 + 0.18),
            Vec2::ZERO,
            stone,
        );
        let plinth = rgba(Vec3::splat(0.16), class::STONE);
        tops.cuboid(
            Vec3::new(x0 - 0.06, 0.0, z0 - 0.06),
            Vec3::new(x1 + 0.06, 0.45, z1 + 0.06),
            Vec2::ZERO,
            plinth,
        );
        let slate = rgba(lin(0.24, 0.24, 0.28), class::SLATE);
        match h.roof {
            Roof::Flat => {
                // A flat roof behind a low parapet.
                let top = rgba(lin(0.2, 0.2, 0.22), class::STONE);
                tops.quad(
                    [
                        Vec3::new(x0, y, z1),
                        Vec3::new(x1, y, z1),
                        Vec3::new(x1, y, z0),
                        Vec3::new(x0, y, z0),
                    ],
                    Vec3::Y,
                    [
                        Vec2::ZERO,
                        Vec2::new(x1 - x0, 0.0),
                        Vec2::new(x1 - x0, z1 - z0),
                        Vec2::new(0.0, z1 - z0),
                    ],
                    Vec2::ZERO,
                    top,
                );
            }
            Roof::AlongX | Roof::AlongZ => {
                // A gable: the slopes (slate), the gable ends (wall).
                let along_x = h.roof == Roof::AlongX;
                let (half, run) = if along_x {
                    ((z1 - z0) * 0.5, x1 - x0)
                } else {
                    ((x1 - x0) * 0.5, z1 - z0)
                };
                let rise = half * 0.75;
                let o = 0.3;
                let ridge = |t: f32| {
                    if along_x {
                        Vec3::new(x0 + t * run, y + rise, (z0 + z1) * 0.5)
                    } else {
                        Vec3::new((x0 + x1) * 0.5, y + rise, z0 + t * run)
                    }
                };
                for s in [-1.0f32, 1.0] {
                    let side = if along_x { Vec3::Z * s } else { Vec3::X * s };
                    let along = if along_x { Vec3::X } else { Vec3::Z };
                    let eave = |t: f32| ridge(t) + side * (half + o) - Vec3::Y * (rise + o * 0.75);
                    let (r0, r1) = (ridge(0.0) - along * o, ridge(1.0) + along * o);
                    let (e0, e1) = (eave(0.0) - along * o, eave(1.0) + along * o);
                    let n = (side * rise + Vec3::Y * half).normalize();
                    let slope = (half + o).hypot(rise + o * 0.75);
                    tops.quad(
                        [e0, e1, r1, r0],
                        n,
                        [
                            Vec2::new(0.0, 0.0),
                            Vec2::new(run + 2.0 * o, 0.0),
                            Vec2::new(run + 2.0 * o, slope),
                            Vec2::new(0.0, slope),
                        ],
                        Vec2::ZERO,
                        slate,
                    );
                    // Gable end triangles (as walls, above the windows).
                    let t = if s < 0.0 { 0.0 } else { 1.0 };
                    let base = ridge(t) - Vec3::Y * rise;
                    let (pa, pb) = (base - side * half, base + side * half);
                    let gn = along * if t == 0.0 { -1.0 } else { 1.0 };
                    let ia = walls.v(pa, gn, Vec2::new(0.0, y), uv1, col);
                    let ib = walls.v(pb, gn, Vec2::new(2.0 * half, y), uv1, col);
                    let ic = walls.v(ridge(t), gn, Vec2::new(half, y + rise), uv1, col);
                    walls.tri_out(ia, ib, ic);
                }
            }
        }
        // Chimneys on most roofs.
        if r.f() < 0.75 {
            let cx = x0 + (x1 - x0) * r.range(0.2, 0.8);
            let cz = z0 + (z1 - z0) * r.range(0.25, 0.75);
            let top = y + if h.roof == Roof::Flat {
                1.4
            } else {
                (x1 - x0).min(z1 - z0) * 0.375 + 0.8
            };
            let brick = rgba(lin(0.42, 0.26, 0.22), class::STONE);
            tops.cuboid(
                Vec3::new(cx - 0.35, y - 0.5, cz - 0.3),
                Vec3::new(cx + 0.35, top, cz + 0.3),
                Vec2::ZERO,
                brick,
            );
            tops.cuboid(
                Vec3::new(cx - 0.42, top, cz - 0.37),
                Vec3::new(cx + 0.42, top + 0.12, cz + 0.37),
                Vec2::ZERO,
                stone,
            );
        }
    }
    // The church tower and its spire, a lit clock face on the town's side.
    let (c, hw, th, sh) = town::TOWER;
    let tower = House {
        min: (c.x - hw, c.z - hw),
        max: (c.x + hw, c.z + hw),
        height: th,
        wall: lin(0.62, 0.58, 0.52),
        style: Style::Brick,
        roof: Roof::Flat,
        seed: 3,
    };
    let (w2, t2) = houses_one(&tower);
    walls.append(&w2);
    tops.append(&t2);
    let apex = c + Vec3::Y * (th + sh);
    let slate = rgba(lin(0.22, 0.24, 0.26), class::COPPER);
    let cs = [
        Vec3::new(-hw - 0.3, th, hw + 0.3),
        Vec3::new(hw + 0.3, th, hw + 0.3),
        Vec3::new(hw + 0.3, th, -hw - 0.3),
        Vec3::new(-hw - 0.3, th, -hw - 0.3),
    ];
    for k in 0..4 {
        let (a, b) = (c + cs[k], c + cs[(k + 1) % 4]);
        let n = (b - a).cross(apex - a).normalize();
        let ia = tops.v(a, n, Vec2::ZERO, Vec2::ZERO, slate);
        let ib = tops.v(b, n, Vec2::new(1.0, 0.0), Vec2::ZERO, slate);
        let ic = tops.v(apex, n, Vec2::new(0.5, sh), Vec2::ZERO, slate);
        tops.tri_out(ia, ib, ic);
    }
    let clock = c + Vec3::new(0.0, th - 4.0, hw + 0.05);
    disc(
        &mut tops,
        clock,
        Vec3::Z,
        1.3,
        rgba(lin(1.0, 0.85, 0.55), class::GLASS),
    );
    disc(
        &mut tops,
        clock - Vec3::Z * 0.02,
        Vec3::Z,
        1.5,
        rgba(lin(0.75, 0.6, 0.3), class::BRASS),
    );
    (walls.m, tops.m)
}

/// One house's walls and its cornice (the church tower).
fn houses_one(h: &House) -> (Mb, Mb) {
    let mut walls = Mb::new();
    let mut tops = Mb::new();
    let (x0, z0, x1, z1) = (h.min.0, h.min.1, h.max.0, h.max.1);
    let col = rgba(h.wall, style_class(h.style));
    let uv1 = Vec2::new((h.seed % 997) as f32 / 997.0, h.height);
    let corners = [
        Vec3::new(x0, 0.0, z1),
        Vec3::new(x1, 0.0, z1),
        Vec3::new(x1, 0.0, z0),
        Vec3::new(x0, 0.0, z0),
    ];
    for k in 0..4 {
        let (a, b) = (corners[k], corners[(k + 1) % 4]);
        let len = a.distance(b);
        let n = (b - a).cross(Vec3::Y).normalize();
        let y = h.height;
        walls.quad(
            [a, b, b + Vec3::Y * y, a + Vec3::Y * y],
            n,
            [
                Vec2::new(0.0, 0.0),
                Vec2::new(len, 0.0),
                Vec2::new(len, y),
                Vec2::new(0.0, y),
            ],
            uv1,
            col,
        );
    }
    let stone = rgba(h.wall * 0.8, class::STONE);
    tops.cuboid(
        Vec3::new(x0 - 0.25, h.height - 0.5, z0 - 0.25),
        Vec3::new(x1 + 0.25, h.height, z1 + 0.25),
        Vec2::ZERO,
        stone,
    );
    (walls, tops)
}

/// A flat disc facing `n`.
fn disc(m: &mut Mb, c: Vec3, n: Vec3, r: f32, col: [f32; 4]) {
    let u = n.any_orthonormal_vector();
    let v = n.cross(u);
    let mid = m.v(c, n, Vec2::splat(0.5), Vec2::ZERO, col);
    let seg = 24;
    let ring: Vec<u32> = (0..seg)
        .map(|k| {
            let a = k as f32 / seg as f32 * TAU;
            m.v(
                c + (u * a.cos() + v * a.sin()) * r,
                n,
                Vec2::new(0.5 + a.cos() * 0.5, 0.5 + a.sin() * 0.5),
                Vec2::ZERO,
                col,
            )
        })
        .collect();
    for k in 0..seg {
        m.tri_out(mid, ring[k], ring[(k + 1) % seg]);
    }
}

/// The ground: one big plane (the ground shader draws the cobbles, the
/// pavements, the park's grass and paths, and the wet).
pub fn ground() -> Mesh3 {
    let mut m = Mb::new();
    let (x0, x1, z0, z1) = (-90.0f32, 90.0, -200.0, 45.0);
    let (nx, nz) = (12u32, 20u32);
    let base = m.m.pos.len() as u32;
    for j in 0..=nz {
        for i in 0..=nx {
            let p = Vec3::new(
                x0 + (x1 - x0) * i as f32 / nx as f32,
                0.0,
                z1 + (z0 - z1) * j as f32 / nz as f32,
            );
            m.v(p, Vec3::Y, Vec2::new(p.x, p.z), Vec2::ZERO, [1.0; 4]);
        }
    }
    m.grid(base, nx + 1, nz + 1);
    m.m
}

/// A flat roof deck (the rooftop's, and its neighbour's): the ground
/// shader in its roof mode.
pub fn deck(min: (f32, f32), max: (f32, f32), y: f32) -> Mesh3 {
    let mut m = Mb::new();
    let (x0, z0, x1, z1) = (min.0, min.1, max.0, max.1);
    m.quad(
        [
            Vec3::new(x0, y, z1),
            Vec3::new(x1, y, z1),
            Vec3::new(x1, y, z0),
            Vec3::new(x0, y, z0),
        ],
        Vec3::Y,
        [
            Vec2::new(x0, z1),
            Vec2::new(x1, z1),
            Vec2::new(x1, z0),
            Vec2::new(x0, z0),
        ],
        Vec2::ZERO,
        [1.0; 4],
    );
    m.m
}

/// The square's fountain: a round stone basin of still water, a pedestal
/// and an upper bowl.
pub fn fountain() -> Mesh3 {
    let mut m = Mb::new();
    let stone = rgba(lin(0.62, 0.6, 0.56), class::STONE);
    let c = town::FOUNTAIN;
    m.lathe(
        c,
        &[
            (2.45, 0.0),
            (2.5, 0.05),
            (2.5, 0.5),
            (2.62, 0.56),
            (2.62, 0.64),
            (2.3, 0.66),
            (2.25, 0.4),
            (0.0, 0.4),
        ],
        40,
        stone,
    );
    disc(
        &mut m,
        c + Vec3::Y * 0.5,
        Vec3::Y,
        2.26,
        rgba(lin(0.02, 0.03, 0.04), class::WATER),
    );
    m.lathe(
        c,
        &[
            (0.45, 0.4),
            (0.32, 0.6),
            (0.24, 1.0),
            (0.3, 1.2),
            (0.95, 1.38),
            (1.0, 1.46),
            (0.85, 1.5),
            (0.25, 1.48),
            (0.18, 1.8),
            (0.26, 1.95),
            (0.1, 2.1),
            (0.0, 2.15),
        ],
        28,
        stone,
    );
    disc(
        &mut m,
        c + Vec3::Y * 1.44,
        Vec3::Y,
        0.86,
        rgba(lin(0.02, 0.03, 0.04), class::WATER),
    );
    m.m
}

/// The park's bandstand: an octagonal stone base with steps towards the
/// players, white columns and railings, a green copper roof, a finial.
pub fn bandstand() -> Mesh3 {
    let mut m = Mb::new();
    let c = town::BANDSTAND;
    let r = town::BANDSTAND_R;
    let stone = rgba(lin(0.6, 0.57, 0.52), class::STONE);
    let white = rgba(lin(0.9, 0.88, 0.82), class::PAINT);
    let oct = |k: usize, rr: f32, y: f32| {
        let a = (k as f32 + 0.5) / 8.0 * TAU;
        c + Vec3::new(a.cos() * rr, y, a.sin() * rr)
    };
    // The base: an eight-sided drum.
    for k in 0..8 {
        let (a, b) = (oct(k, r, 0.0), oct(k + 1, r, 0.0));
        let n = ((a + b) * 0.5 - c).with_y(0.0).normalize();
        m.quad(
            [a, b, b + Vec3::Y * 0.9, a + Vec3::Y * 0.9],
            n,
            [
                Vec2::ZERO,
                Vec2::new(1.0, 0.0),
                Vec2::new(1.0, 0.9),
                Vec2::new(0.0, 0.9),
            ],
            Vec2::ZERO,
            stone,
        );
        let top = c + Vec3::Y * 0.9;
        let (ia, ib, ic) = (
            m.v(a + Vec3::Y * 0.9, Vec3::Y, Vec2::ZERO, Vec2::ZERO, stone),
            m.v(b + Vec3::Y * 0.9, Vec3::Y, Vec2::ZERO, Vec2::ZERO, stone),
            m.v(top, Vec3::Y, Vec2::ZERO, Vec2::ZERO, stone),
        );
        m.tri_out(ia, ib, ic);
    }
    // Steps up on the players' side (+z).
    for s in 0..3 {
        let y = 0.3 * (s + 1) as f32;
        let d = r + 0.9 - 0.3 * s as f32;
        m.cuboid(
            c + Vec3::new(-1.3, 0.0, r - 0.4),
            c + Vec3::new(1.3, y, d),
            Vec2::ZERO,
            stone,
        );
    }
    // Columns, railings (not across the steps), the eave's trim.
    for k in 0..8 {
        let p = oct(k, r - 0.35, 0.9);
        m.tube(p, p + Vec3::Y * 3.05, 0.09, 0.08, 10, white);
        let q = oct(k + 1, r - 0.35, 0.9);
        let front = ((p + q) * 0.5 - c).z > r * 0.7;
        if !front {
            for y in [0.35, 0.95] {
                m.tube(p + Vec3::Y * y, q + Vec3::Y * y, 0.035, 0.035, 6, white);
            }
            for t in 1..6 {
                let b = p.lerp(q, t as f32 / 6.0);
                m.tube(b, b + Vec3::Y * 0.95, 0.018, 0.018, 4, white);
            }
        }
    }
    let eave = 4.0;
    m.lathe(
        c,
        &[
            (r + 0.25, eave - 0.05),
            (r + 0.25, eave + 0.2),
            (r - 0.2, eave + 0.2),
        ],
        8,
        white,
    );
    // The roof: an eight-sided cone, flaring, with a finial.
    m.lathe(
        c,
        &[
            (r + 0.45, eave + 0.15),
            (r * 0.7, eave + 0.95),
            (r * 0.35, eave + 1.75),
            (0.18, eave + 2.35),
            (0.0, eave + 2.45),
        ],
        8,
        rgba(lin(0.3, 0.55, 0.48), class::COPPER),
    );
    m.lathe(
        c,
        &[
            (0.12, eave + 2.3),
            (0.16, eave + 2.55),
            (0.06, eave + 2.95),
            (0.0, eave + 3.05),
        ],
        10,
        rgba(lin(0.9, 0.7, 0.3), class::BRASS),
    );
    m.m
}

/// A street lamp: an iron post with a fluted base, a lantern of glass
/// (its glow is the props shader's) under a little roof. Origin at its
/// foot; 3.9 m tall.
pub fn lamp_post() -> Mesh3 {
    let mut m = Mb::new();
    let iron = rgba(lin(0.06, 0.08, 0.07), class::IRON);
    m.lathe(
        Vec3::ZERO,
        &[
            (0.2, 0.0),
            (0.2, 0.18),
            (0.13, 0.3),
            (0.11, 0.7),
            (0.075, 0.8),
            (0.065, 3.1),
            (0.11, 3.2),
            (0.0, 3.22),
        ],
        10,
        iron,
    );
    // The lantern: six panes of glass.
    let (y0, y1) = (3.25, 3.72);
    for k in 0..6 {
        let a0 = k as f32 / 6.0 * TAU;
        let a1 = (k + 1) as f32 / 6.0 * TAU;
        let p = |a: f32, y: f32, r: f32| Vec3::new(a.cos() * r, y, a.sin() * r);
        let n = Vec3::new(((a0 + a1) * 0.5).cos(), 0.0, ((a0 + a1) * 0.5).sin());
        m.quad(
            [
                p(a0, y0, 0.12),
                p(a1, y0, 0.12),
                p(a1, y1, 0.17),
                p(a0, y1, 0.17),
            ],
            n,
            [
                Vec2::new(0.0, 0.0),
                Vec2::new(1.0, 0.0),
                Vec2::new(1.0, 1.0),
                Vec2::new(0.0, 1.0),
            ],
            Vec2::ZERO,
            rgba(lin(1.0, 0.82, 0.55), class::GLASS),
        );
        m.tube(p(a0, y0, 0.12), p(a0, y1, 0.17), 0.012, 0.012, 4, iron);
    }
    m.lathe(
        Vec3::ZERO,
        &[(0.0, y0 - 0.02), (0.14, y0 - 0.02), (0.14, y0)],
        6,
        iron,
    );
    m.lathe(
        Vec3::ZERO,
        &[
            (0.2, y1),
            (0.22, y1 + 0.03),
            (0.06, y1 + 0.2),
            (0.03, y1 + 0.3),
            (0.0, y1 + 0.32),
        ],
        6,
        iron,
    );
    m.m
}

/// A string light's bulb (the bulb shader colours and lights it).
pub fn bulb() -> Mesh3 {
    Mesh3::sphere(0.055, 8, 6)
}

/// The string lights' wires (thin dark tubes), and the bunting: little
/// triangular flags in party colours hanging off some strands, swaying.
/// What hangs off the string lights' strands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Flags {
    /// Triangles of party bunting.
    Bunting,
    /// Papel picado (the Day of the Dead).
    Papel,
    /// Little bats swaying (the monsters' castle).
    Bats,
    None,
}

pub fn wires(strands: &[Strand], flags: Flags) -> Mesh3 {
    let papel = flags != Flags::Bunting;
    let mut m = Mb::new();
    let iron = rgba(lin(0.04, 0.04, 0.04), class::IRON);
    let colours = [
        lin(0.9, 0.2, 0.25),
        lin(1.0, 0.75, 0.15),
        lin(0.2, 0.55, 0.95),
        lin(0.3, 0.8, 0.4),
        lin(0.85, 0.4, 0.9),
        lin(1.0, 0.5, 0.2),
    ];
    let papel_colours = [
        lin(0.92, 0.1, 0.5),
        lin(1.0, 0.5, 0.04),
        lin(0.08, 0.62, 0.68),
        lin(0.55, 0.2, 0.88),
        lin(0.98, 0.85, 0.1),
        lin(0.2, 0.7, 0.25),
        lin(0.95, 0.45, 0.6),
        lin(0.85, 0.08, 0.1),
    ];
    for s in strands {
        let n = ((s.b - s.a).length() / 0.6).max(2.0) as usize;
        for k in 0..n {
            let (a, b) = (s.at(k as f32 / n as f32), s.at((k + 1) as f32 / n as f32));
            // Four-sided: cheap and thin.
            let d = (b - a).normalize();
            let u = d.cross(Vec3::Y).normalize_or(Vec3::X) * 0.012;
            let v = d.cross(u).normalize() * 0.012;
            let ia = m.m.pos.len() as u32;
            for p in [a, b] {
                for q in [u, v, -u, -v] {
                    m.v(p + q, q.normalize(), Vec2::ZERO, Vec2::ZERO, iron);
                }
            }
            for i in 0..4u32 {
                let j = (i + 1) % 4;
                m.tri_out(ia + i, ia + j, ia + 4 + i);
                m.tri_out(ia + j, ia + 4 + j, ia + 4 + i);
            }
        }
        if s.flags && flags == Flags::None {
        } else if s.flags && papel {
            // Papel picado: oblongs of tissue paper side by side, cut in
            // lace (the props shader cuts it: uv1.x 2), swaying.
            let count = ((s.b - s.a).length() / 0.4) as usize;
            for k in 0..count {
                let (t0, t1) = (
                    (k as f32 + 0.06) / count as f32,
                    (k as f32 + 0.94) / count as f32,
                );
                let (a, b) = (s.at(t0), s.at(t1));
                let drop = Vec3::Y * 0.46;
                let n = (b - a).cross(-drop).normalize_or(Vec3::Z);
                let bats = flags == Flags::Bats;
                let col = rgba(
                    if bats {
                        lin(0.05, 0.03, 0.07)
                    } else {
                        papel_colours[k % papel_colours.len()]
                    },
                    class::CLOTH,
                );
                let mark = if bats { 3.0 } else { 2.0 };
                let i = [
                    m.v(a, n, Vec2::new(0.0, 0.0), Vec2::new(mark, 0.0), col),
                    m.v(b, n, Vec2::new(1.0, 0.0), Vec2::new(mark, 0.0), col),
                    m.v(b - drop, n, Vec2::new(1.0, 1.0), Vec2::new(mark, 1.0), col),
                    m.v(a - drop, n, Vec2::new(0.0, 1.0), Vec2::new(mark, 1.0), col),
                ];
                m.tri_out(i[0], i[1], i[2]);
                m.tri_out(i[0], i[2], i[3]);
            }
        } else if s.flags {
            let count = ((s.b - s.a).length() / 0.5) as usize;
            for k in 1..count {
                let t = k as f32 / count as f32;
                let (a, b) = (s.at(t - 0.18 / count as f32), s.at(t + 0.18 / count as f32));
                let tip = (a + b) * 0.5 - Vec3::Y * 0.32;
                let n = (b - a).cross(tip - a).normalize_or(Vec3::Z);
                let col = colours[k % colours.len()];
                // Wind weight in uv1.y: the tip sways, the top doesn't.
                let ia = m.v(
                    a,
                    n,
                    Vec2::new(0.0, 0.0),
                    Vec2::new(0.0, 0.0),
                    rgba(col, class::CLOTH),
                );
                let ib = m.v(
                    b,
                    n,
                    Vec2::new(1.0, 0.0),
                    Vec2::new(0.0, 0.0),
                    rgba(col, class::CLOTH),
                );
                let ic = m.v(
                    tip,
                    n,
                    Vec2::new(0.5, 1.0),
                    Vec2::new(0.0, 1.0),
                    rgba(col, class::CLOTH),
                );
                m.tri_out(ia, ib, ic);
            }
        }
    }
    m.m
}

/// The park's trees: a trunk and a few rounded clumps of leaves each,
/// swaying gently (wind weight in uv1.y).
#[allow(dead_code)]
pub fn trees(list: &[(Vec3, f32)]) -> Mesh3 {
    let mut m = Mb::new();
    for t in tree_list(list) {
        m.append(&Mb { m: t });
    }
    m.m
}

/// The same trees, one mesh each (the parade's camera hides the ones it
/// passes close by).
pub fn tree_list(list: &[(Vec3, f32)]) -> Vec<Mesh3> {
    let mut out = Vec::new();
    let mut r = Rand::new(9);
    let bark = rgba(lin(0.18, 0.13, 0.1), class::WOOD);
    for &(at, s) in list {
        let mut m = Mb::new();
        m.tube(
            at,
            at + Vec3::new(0.1, 2.6 * s, 0.05),
            0.2 * s,
            0.13 * s,
            8,
            bark,
        );
        for _ in 0..6 {
            let c = at
                + Vec3::new(
                    r.range(-1.3, 1.3) * s,
                    (3.2 + r.range(0.0, 1.8)) * s,
                    r.range(-1.3, 1.3) * s,
                );
            let rad = Vec3::new(r.range(1.0, 1.5), r.range(0.8, 1.1), r.range(1.0, 1.5)) * s;
            let shade = r.range(0.8, 1.2);
            let leaf = lin(0.16, 0.3, 0.12) * shade;
            let base = m.m.pos.len();
            m.blob(
                c,
                rad,
                Quat::from_rotation_y(r.f() * TAU),
                12,
                8,
                &|p, n| {
                    rgba(
                        leaf * (0.65 + 0.35 * n.y.max(0.0))
                            * (0.8 + 0.2 * ((p.x * 3.1).sin() * (p.z * 2.7).cos())),
                        class::LEAF,
                    )
                },
            );
            for k in base..m.m.pos.len() {
                m.m.uv1[k][1] = ((m.m.pos[k][1] - at.y) / (5.0 * s)).clamp(0.0, 1.0);
            }
        }
        out.push(m.m);
    }
    out
}

/// Park benches: wooden slats on iron ends, facing the bandstand.
pub fn benches() -> Mesh3 {
    let mut m = Mb::new();
    for b in bench_list() {
        m.append(&Mb { m: b });
    }
    m.m
}

/// The park benches, one mesh each (the parade's camera hides the ones it
/// passes close by).
pub fn bench_list() -> Vec<Mesh3> {
    let mut out = Vec::new();
    let wood = rgba(lin(0.36, 0.22, 0.12), class::WOOD);
    let iron = rgba(lin(0.05, 0.06, 0.05), class::IRON);
    for k in 0..6 {
        let a = (k as f32 + 0.0) / 6.0 * TAU;
        let c = town::BANDSTAND + Vec3::new(a.cos() * 9.5, 0.0, a.sin() * 9.5);
        if (c.z - town::BANDSTAND.z) > 6.0 {
            continue;
        }
        let f = (town::BANDSTAND - c).with_y(0.0).normalize();
        let side = f.cross(Vec3::Y);
        let mut part = Mb::new();
        for s in [-0.75f32, 0.75] {
            part.cuboid(
                Vec3::new(s - 0.04, 0.0, -0.25),
                Vec3::new(s + 0.04, 0.45, 0.25),
                Vec2::ZERO,
                iron,
            );
        }
        for i in 0..4 {
            let z = -0.2 + i as f32 * 0.13;
            part.cuboid(
                Vec3::new(-0.9, 0.45, z - 0.05),
                Vec3::new(0.9, 0.49, z + 0.05),
                Vec2::ZERO,
                wood,
            );
        }
        part.cuboid(
            Vec3::new(-0.9, 0.6, -0.3),
            Vec3::new(0.9, 0.85, -0.26),
            Vec2::ZERO,
            wood,
        );
        // Turn it to face the bandstand (its +z towards it).
        for p in part.m.pos.iter_mut() {
            let v = Vec3::from(*p);
            *p = (c + side * v.x + Vec3::Y * v.y + f * v.z).to_array();
        }
        for n in part.m.nrm.iter_mut() {
            let v = Vec3::from(*n);
            *n = (side * v.x + Vec3::Y * v.y + f * v.z).to_array();
        }
        out.push(part.m);
    }
    out
}

/// The bakery's striped awning with its scalloped edge, and its round
/// hanging sign on a bracket.
pub fn bakery() -> Mesh3 {
    let mut m = Mb::new();
    let x = town::STREET_HALF;
    let (z0, z1) = (-45.6, -38.9);
    let cloth = rgba(Vec3::ONE, class::CLOTH);
    let (top, low, out) = (3.6, 2.8, 1.5);
    // Sloping down and out from the wall: its normal is up and out.
    let n = Vec3::new(-(top - low), out, 0.0).normalize();
    m.quad(
        [
            Vec3::new(x, top, z1),
            Vec3::new(x, top, z0),
            Vec3::new(x - out, low, z0),
            Vec3::new(x - out, low, z1),
        ],
        n,
        [
            Vec2::new(0.0, 0.0),
            Vec2::new(z1 - z0, 0.0),
            Vec2::new(z1 - z0, 1.0),
            Vec2::new(0.0, 1.0),
        ],
        Vec2::new(0.0, 0.0),
        cloth,
    );
    // The valance: a scalloped strip hanging off the front edge.
    let seg = 24;
    for k in 0..seg {
        let (t0, t1) = (k as f32 / seg as f32, (k + 1) as f32 / seg as f32);
        let za = z1 + (z0 - z1) * t0;
        let zb = z1 + (z0 - z1) * t1;
        let dip = |t: f32| 0.3 + 0.08 * ((t * seg as f32 / 2.0 * TAU).sin().abs());
        m.quad(
            [
                Vec3::new(x - out, low, za),
                Vec3::new(x - out, low, zb),
                Vec3::new(x - out, low - dip(t1), zb),
                Vec3::new(x - out, low - dip(t0), za),
            ],
            -Vec3::X,
            [
                Vec2::new(t0 * (z1 - z0), 0.0),
                Vec2::new(t1 * (z1 - z0), 0.0),
                Vec2::new(t1 * (z1 - z0), 1.0),
                Vec2::new(t0 * (z1 - z0), 1.0),
            ],
            Vec2::ZERO,
            cloth,
        );
    }
    // The sign: a round board in a brass ring, hung from an iron bracket.
    let iron = rgba(lin(0.05, 0.05, 0.05), class::IRON);
    let at = Vec3::new(x - 1.1, 4.3, -38.3);
    m.tube(
        Vec3::new(x, 4.85, -38.3),
        Vec3::new(x - 1.5, 4.85, -38.3),
        0.03,
        0.03,
        6,
        iron,
    );
    m.tube(
        at + Vec3::Y * 0.55,
        Vec3::new(at.x, 4.85, at.z),
        0.012,
        0.012,
        4,
        iron,
    );
    for s in [-1.0f32, 1.0] {
        disc(
            &mut m,
            at + Vec3::Z * 0.03 * s,
            Vec3::Z * s,
            0.5,
            rgba(lin(0.95, 0.85, 0.6), class::GLASS),
        );
    }
    let ring = 24;
    for k in 0..ring {
        let a0 = k as f32 / ring as f32 * TAU;
        let a1 = (k + 1) as f32 / ring as f32 * TAU;
        m.tube(
            at + Vec3::new(a0.cos() * 0.52, a0.sin() * 0.52, 0.0),
            at + Vec3::new(a1.cos() * 0.52, a1.sin() * 0.52, 0.0),
            0.035,
            0.035,
            6,
            rgba(lin(0.85, 0.65, 0.3), class::BRASS),
        );
    }
    m.m
}

/// The rooftop's furniture: a parapet round the edge, a stair hut and
/// a few planters. (Its chimneys come with the
/// houses.)
pub fn roof_props() -> Mesh3 {
    let mut m = Mb::new();
    let (x0, z0) = town::ROOF_MIN;
    let (x1, z1) = town::ROOF_MAX;
    let y = town::ROOF_Y;
    let stone = rgba(lin(0.5, 0.42, 0.38), class::STONE);
    let cap = rgba(lin(0.62, 0.6, 0.56), class::STONE);
    let t = 0.25;
    for (lo, hi) in [
        (Vec3::new(x0, y, z0), Vec3::new(x1, y + 0.85, z0 + t)),
        (Vec3::new(x0, y, z1 - t), Vec3::new(x1, y + 0.85, z1)),
        (Vec3::new(x0, y, z0), Vec3::new(x0 + t, y + 0.85, z1)),
        (Vec3::new(x1 - t, y, z0), Vec3::new(x1, y + 0.85, z1)),
    ] {
        m.cuboid(lo, hi, Vec2::ZERO, stone);
        m.cuboid(
            lo + Vec3::new(-0.05, 0.85, -0.05),
            Vec3::new(hi.x + 0.05, y + 0.95, hi.z + 0.05),
            Vec2::ZERO,
            cap,
        );
    }
    // The stair hut at the back left (behind the players, out of the
    // camera's way), with a lit door.
    m.cuboid(
        Vec3::new(x0 + 0.3, y, z1 - 2.6),
        Vec3::new(x0 + 3.0, y + 2.5, z1 - 0.3),
        Vec2::ZERO,
        stone,
    );
    m.cuboid(
        Vec3::new(x0 + 0.15, y + 2.5, z1 - 2.75),
        Vec3::new(x0 + 3.15, y + 2.65, z1 - 0.15),
        Vec2::ZERO,
        cap,
    );
    m.quad(
        [
            Vec3::new(x0 + 1.1, y, z1 - 2.62),
            Vec3::new(x0 + 2.1, y, z1 - 2.62),
            Vec3::new(x0 + 2.1, y + 2.0, z1 - 2.62),
            Vec3::new(x0 + 1.1, y + 2.0, z1 - 2.62),
        ],
        -Vec3::Z,
        [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y],
        Vec2::ZERO,
        rgba(lin(1.0, 0.75, 0.45), class::GLASS),
    );
    let wood = rgba(lin(0.3, 0.2, 0.13), class::WOOD);
    // Planters with little shrubs along the side.
    for k in 0..3 {
        let p = Vec3::new(x1 - 0.7, y, z0 + 1.2 + k as f32 * 2.0);
        m.cuboid(
            p + Vec3::new(-0.3, 0.0, -0.4),
            p + Vec3::new(0.3, 0.5, 0.4),
            Vec2::ZERO,
            wood,
        );
        let leaf = lin(0.14, 0.28, 0.1);
        m.blob(
            p + Vec3::Y * 0.7,
            Vec3::new(0.38, 0.3, 0.45),
            Quat::IDENTITY,
            10,
            6,
            &|_, n| rgba(leaf * (0.7 + 0.3 * n.y.max(0.0)), class::LEAF),
        );
    }
    m.m
}
/// The sky dome (the inside of a sphere, drawn double-sided).
pub fn sky() -> Mesh3 {
    Mesh3::sphere(600.0, 32, 16)
}

/// `n` camera-facing quads with a seed each in uv1 (and a third in the
/// colour's alpha): mist, confetti, fireworks, glows.
pub fn sprites(n: u32, seed: u32) -> Mesh3 {
    let mut m = Mesh3::new();
    let mut r = Rand::new(seed);
    for k in 0..n {
        let s = [r.f(), r.f()];
        let a = r.f();
        let b = m.pos.len() as u32;
        for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
            m.pos.push([0.0, 0.0, 0.0]);
            m.nrm.push([0.0, 1.0, 0.0]);
            m.uv.push([u, v]);
            m.uv1.push(s);
            // The colour's red is the sprite's index (0..1), for shaders
            // that lay sprites out in order (a fireworks shell's trail).
            m.col.push([k as f32 / n.max(1) as f32, 1.0, 1.0, a]);
        }
        m.idx.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(m: &Mesh3) -> (Vec3, Vec3) {
        m.pos.iter().fold(
            (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
            |(lo, hi), p| (lo.min(Vec3::from(*p)), hi.max(Vec3::from(*p))),
        )
    }

    #[test]
    fn the_zombie_stands_on_its_feet_and_fits_the_budget() {
        for awake in [false, true] {
            let b = body(awake);
            let (lo, hi) = bounds(&b);
            // The hips at 0.86 m, the head top about 1.75 m up.
            assert!(
                hi.y + HIP_HEIGHT > 1.65 && hi.y + HIP_HEIGHT < 1.85,
                "{}",
                hi.y + HIP_HEIGHT
            );
            assert!(lo.y > -0.2);
            assert!(b.idx.len() / 3 < 9000, "{}", b.idx.len() / 3);
        }
        let (lo, _) = bounds(&leg());
        assert!(
            (lo.y + HIP_HEIGHT).abs() < 0.03,
            "the shoe on the ground: {}",
            lo.y + HIP_HEIGHT
        );
        for m in [
            upper_arm(),
            forearm(),
            leg(),
            hat(true),
            hat(false),
            band_cap(),
        ] {
            assert!(m.idx.len() / 3 < 2500);
        }
    }

    #[test]
    fn the_hands_hang_from_the_elbow_with_the_thumb_out() {
        let f = forearm();
        let (lo, hi) = bounds(&f);
        assert!(lo.y < -FOREARM - 0.1 && hi.y < 0.06);
        assert!(hi.x > -lo.x, "thumb to +x");
        let m = mirrored(&f);
        let (lo2, hi2) = bounds(&m);
        assert!((lo2.x + hi.x).abs() < 1e-5 && (hi2.x + lo.x).abs() < 1e-5);
    }

    #[test]
    fn the_droopy_hat_flops_over_and_the_perky_one_stands() {
        let (_, hi) = bounds(&hat(false));
        let (_, hi2) = bounds(&hat(true));
        assert!(hi.y > 0.28);
        assert!(hi2.y < hi.y - 0.04 && hi2.x > 0.1, "{hi2:?}");
    }

    #[test]
    fn every_house_has_walls_and_the_ground_is_flat() {
        let hs = town::houses();
        let (w, t) = houses(&hs);
        assert!(w.idx.len() / 3 >= hs.len() * 8);
        assert!(!t.idx.is_empty());
        let (lo, hi) = bounds(&ground());
        assert_eq!((lo.y, hi.y), (0.0, 0.0));
        assert!(lo.z < town::PARK_FAR - 30.0 && hi.z > town::SQUARE_NEAR);
    }

    #[test]
    fn props_are_cheap() {
        for m in [
            fountain(),
            bandstand(),
            lamp_post(),
            bakery(),
            roof_props(),
            benches(),
        ] {
            assert!(m.idx.len() / 3 < 20000, "{}", m.idx.len() / 3);
            assert_eq!(m.pos.len(), m.col.len());
            assert_eq!(m.pos.len(), m.uv1.len());
        }
        let strands: Vec<Strand> = (0..4).flat_map(town::strands).collect();
        for flags in [Flags::Bunting, Flags::Papel, Flags::Bats, Flags::None] {
            let w = wires(&strands, flags);
            assert!(w.idx.len() / 3 < 40000);
        }
    }
}
