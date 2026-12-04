//! The look: the mechs at dusk over a city (the game's original art
//! direction). Everything is built in code on the title screen, once:
//! - hard-surface mech parts: bevelled, tapered plates and pistons, with the
//!   material class in the vertex alpha (paint, bare metal, dark joints,
//!   glow) so a whole part is one mesh and a whole mech one material;
//! - building floors in three looks (intact, cracked, holed) per footprint,
//!   a roofed top floor, a whole-building stand-in per height (the far
//!   level of detail), rubble piles;
//! - the old works (the mill and its grain silo): the silo's stages (three looks each, the top one with
//!   the cone roof), its footing and remains; the mill's roof bays
//!   (three looks, either side), caved-in bays, the chimney standing and
//!   fallen;
//! - street props, debris chunks, a dust puff, the ground and the sky.
//!
//! Vertex colours are linear; their alpha is a class the game's shaders
//! read (see the WGSL below).

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use dadtainment_sdk::Vec2;
use dadtainment_sdk::scene3d::{Mat3, Mesh3, Quat, Vec3};

use crate::city::{
    CHIMNEY_H, FLOOR_H, HALL_BAYS, HALL_HALF, HALL_TOOTH_H, HALL_WALL_H, Rand, SILO_R,
};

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

/// Vertex classes (the alpha the shaders read).
pub mod class {
    /// Mechs: painted plates, bare metal, dark joints, glow.
    pub const PAINT: f32 = 1.0;
    pub const METAL: f32 = 0.75;
    pub const DARK: f32 = 0.5;
    pub const GLOW: f32 = 0.0;
    /// Buildings: a wall with windows, a plain surface, the dark inside.
    pub const FACADE: f32 = 1.0;
    pub const PLAIN: f32 = 0.6;
    pub const INSIDE: f32 = 0.3;
}

// ---------------------------------------------------------------- builder

/// A mesh being built: every vertex has a uv (metres, from its position:
/// panel lines and windows line up across parts) and a colour.
#[derive(Default, Clone)]
pub struct Mb {
    pub m: Mesh3,
}

impl Mb {
    pub fn new() -> Mb {
        Mb::default()
    }

    pub fn tris(&self) -> usize {
        self.m.idx.len() / 3
    }

    fn v(&mut self, p: Vec3, n: Vec3, col: Vec3, a: f32) -> u32 {
        let an = n.abs();
        let uv = if an.y > an.x && an.y > an.z {
            Vec2::new(p.x, p.z)
        } else if an.x > an.z {
            Vec2::new(p.z, p.y)
        } else {
            Vec2::new(p.x, p.y)
        };
        self.m.pos.push(p.to_array());
        self.m.nrm.push(n.to_array());
        self.m.uv.push(uv.to_array());
        self.m.col.push([col.x, col.y, col.z, a]);
        (self.m.pos.len() - 1) as u32
    }

    /// A bevelled box (rounded edges of radius `r`, one ring each side of
    /// 45 degrees), centred at `c`, turned by `rot`; `taper` scales the
    /// top (+y) face's x and z. Shades a little darker underneath (baked
    /// occlusion) and lighter on the bevels (edge wear).
    pub fn bbox(&mut self, c: Vec3, size: Vec3, rot: Quat, r: f32, col: Vec3, a: f32, taper: Vec2) {
        let h = size * 0.5;
        let r = r.min(h.min_element() * 0.9).max(0.0);
        let inner = h - Vec3::splat(r);
        let coords = |hh: f32| {
            if r > 1e-4 {
                vec![-hh, -hh + r, hh - r, hh]
            } else {
                vec![-hh, hh]
            }
        };
        let faces = [
            (0usize, 1.0f32, 2usize, 1usize),
            (0, -1.0, 2, 1),
            (1, 1.0, 0, 2),
            (1, -1.0, 0, 2),
            (2, 1.0, 0, 1),
            (2, -1.0, 0, 1),
        ];
        for &(k, s, ia, ib) in &faces {
            let ca = coords(h[ia]);
            let cb = coords(h[ib]);
            let base = self.m.pos.len() as u32;
            for &vb in &cb {
                for &va in &ca {
                    let mut p = Vec3::ZERO;
                    p[k] = s * h[k];
                    p[ia] = va;
                    p[ib] = vb;
                    let cl = p.clamp(-inner, inner);
                    let d = p - cl;
                    let n0 = if d.length_squared() > 1e-10 {
                        d.normalize()
                    } else {
                        let mut n = Vec3::ZERO;
                        n[k] = s;
                        n
                    };
                    let q = cl + n0 * r;
                    let t = ((q.y + h.y) / (2.0 * h.y).max(1e-3)).clamp(0.0, 1.0);
                    let sx = 1.0 + (taper.x - 1.0) * t;
                    let sz = 1.0 + (taper.y - 1.0) * t;
                    let qt = Vec3::new(q.x * sx, q.y, q.z * sz);
                    // The normal through the taper's inverse-transpose Jacobian.
                    let hy2 = (2.0 * h.y).max(1e-3);
                    let jac = Mat3::from_cols(
                        Vec3::new(sx, 0.0, 0.0),
                        Vec3::new(
                            q.x * (taper.x - 1.0) / hy2,
                            1.0,
                            q.z * (taper.y - 1.0) / hy2,
                        ),
                        Vec3::new(0.0, 0.0, sz),
                    );
                    let n = (jac.inverse().transpose() * n0).normalize();
                    let edge = ((1.0 - n0.abs().max_element()) / 0.29).clamp(0.0, 1.0);
                    let shade = (0.72 + 0.28 * t) * (1.0 + 0.18 * edge);
                    self.v(c + rot * qt, rot * n, col * shade, a);
                }
            }
            let (na, nb) = (ca.len() as u32, cb.len() as u32);
            for j in 0..nb - 1 {
                for i in 0..na - 1 {
                    let v0 = base + j * na + i;
                    self.tri_out(v0, v0 + 1, v0 + na);
                    self.tri_out(v0 + 1, v0 + na + 1, v0 + na);
                }
            }
        }
    }

    /// A plain sharp box (cheap: buildings, far things).
    pub fn cube(&mut self, c: Vec3, size: Vec3, rot: Quat, col: Vec3, a: f32) {
        self.bbox(c, size, rot, 0.0, col, a, Vec2::ONE);
    }

    /// A triangle wound to face along its vertices' normals.
    fn tri_out(&mut self, a: u32, b: u32, c: u32) {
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

    /// A cylinder from `a` along `axis` (unit) for `len`, capped.
    pub fn cyl(&mut self, a: Vec3, axis: Vec3, r: f32, len: f32, seg: u32, col: Vec3, alpha: f32) {
        let rot = Quat::from_rotation_arc(Vec3::Y, axis.normalize());
        let base = self.m.pos.len() as u32;
        for i in 0..=seg {
            let t = i as f32 / seg as f32 * TAU;
            let n = Vec3::new(t.cos(), 0.0, t.sin());
            self.v(a + rot * (n * r), rot * n, col * 0.8, alpha);
            self.v(a + rot * (n * r + Vec3::Y * len), rot * n, col, alpha);
        }
        for i in 0..seg {
            let v = base + i * 2;
            self.tri_out(v, v + 1, v + 2);
            self.tri_out(v + 1, v + 3, v + 2);
        }
        for (y, ny) in [(0.0, -1.0), (len, 1.0)] {
            let n = rot * Vec3::new(0.0, ny, 0.0);
            let c = self.v(a + rot * Vec3::new(0.0, y, 0.0), n, col, alpha);
            let first = self.m.pos.len() as u32;
            for i in 0..seg {
                let t = i as f32 / seg as f32 * TAU;
                self.v(
                    a + rot * Vec3::new(t.cos() * r, y, t.sin() * r),
                    n,
                    col,
                    alpha,
                );
            }
            for i in 0..seg {
                self.tri_out(c, first + i, first + (i + 1) % seg);
            }
        }
    }

    /// A low-poly lumpy ball (tree crowns, rubble).
    pub fn blob(&mut self, c: Vec3, r: Vec3, seed: u32, col: Vec3, alpha: f32) {
        let mut m = Mesh3::sphere(1.0, 8, 5);
        let mut rnd = Rand::new(seed);
        // Weld-free jitter: the same direction gets the same push.
        for p in m.pos.iter_mut() {
            let v = Vec3::from(*p);
            let k = 1.0 + 0.18 * ((v.x * 3.1 + v.y * 5.3 + v.z * 2.7 + seed as f32).sin());
            *p = (v * k * r).to_array();
        }
        m.compute_normals();
        let _ = rnd.u();
        let base = self.m.pos.len() as u32;
        for (p, n) in m.pos.iter().zip(&m.nrm) {
            let (p, n) = (Vec3::from(*p), Vec3::from(*n));
            let shade = 0.7 + 0.3 * (n.y * 0.5 + 0.5);
            self.v(c + p, n, col * shade, alpha);
        }
        for t in m.idx.chunks(3) {
            self.m.tri(base + t[0], base + t[1], base + t[2]);
        }
    }
}

// ---------------------------------------------------------------- palette

pub struct MechColors {
    pub paint: Vec3,
    pub paint2: Vec3,
    pub metal: Vec3,
    pub dark: Vec3,
    pub trim: Vec3,
    pub glow: Vec3,
}

/// The mech's look: gunmetal and ivory plates, the pilot's colour as
/// trim, cyan reactor glow.
pub fn mech_colors(trim: Vec3) -> MechColors {
    MechColors {
        paint: lin(0.36, 0.40, 0.47),
        paint2: lin(0.86, 0.84, 0.78),
        metal: lin(0.70, 0.70, 0.72),
        dark: lin(0.10, 0.10, 0.12),
        trim,
        glow: Vec3::new(1.5, 7.0, 10.0),
    }
}

// ---------------------------------------------------------------- the mech

/// The mech's proportions in metres (~16 m tall): the mech's original
/// 36 m layout at 0.45.
pub struct Dims {
    pub hip_w: f32,
    pub thigh: f32,
    pub shin: f32,
    pub foot_h: f32,
    pub waist: f32,
    pub torso: f32,
    pub shoulder_w: f32,
    pub upper: f32,
}

pub const DIMS: Dims = Dims {
    hip_w: 3.2,
    thigh: 4.0,
    shin: 3.8,
    foot_h: 0.9,
    waist: 0.9,
    torso: 4.7,
    shoulder_w: 6.3,
    upper: 3.6,
};

/// The rigid parts (each one mesh, one node).
pub const PARTS: usize = 13;
pub const PELVIS: usize = 0;
pub const CHEST: usize = 1;
pub const HEAD: usize = 2;
pub const UPPER_L: usize = 3;
pub const FORE_L: usize = 4;
pub const UPPER_R: usize = 5;
pub const FORE_R: usize = 6;
pub const THIGH_L: usize = 7;
pub const SHIN_L: usize = 8;
pub const FOOT_L: usize = 9;
pub const THIGH_R: usize = 10;
pub const SHIN_R: usize = 11;
pub const FOOT_R: usize = 12;

/// The 13 part meshes of one mech in its pilot's trim colour. Each part's
/// origin is its joint: limbs hang along -y from it, the chest rises along
/// +y from the waist, +z is the mech's back (what the camera sees most).
pub fn mech_parts(trim: Vec3) -> Vec<Mb> {
    use class::*;
    let c = mech_colors(trim);
    let s = 0.45; // the original layout, scaled
    let one = Vec2::ONE;
    let id = Quat::IDENTITY;
    let rx = Quat::from_rotation_x;
    let rz = Quat::from_rotation_z;
    let v = |x: f32, y: f32, z: f32| Vec3::new(x, y, z) * s;
    let bev = |size: Vec3| (size.min_element() * 0.12).min(0.22);
    let mut p: Vec<Mb> = (0..PARTS).map(|_| Mb::new()).collect();
    let plate = |m: &mut Mb, size: Vec3, at: Vec3, rot: Quat, col: Vec3, a: f32, taper: Vec2| {
        let sz = size * s;
        m.bbox(at, sz, rot, bev(sz), col, a, taper);
    };

    // pelvis
    plate(
        &mut p[PELVIS],
        Vec3::new(7.4, 3.4, 5.2),
        v(0.0, 0.3, 0.0),
        id,
        c.paint,
        PAINT,
        Vec2::new(1.15, 1.0),
    );
    plate(
        &mut p[PELVIS],
        Vec3::new(8.8, 0.9, 5.8),
        v(0.0, 1.9, 0.0),
        id,
        c.dark,
        DARK,
        one,
    );
    plate(
        &mut p[PELVIS],
        Vec3::new(5.0, 3.2, 1.0),
        v(0.0, -0.4, 3.0),
        rx(0.25),
        c.paint2,
        PAINT,
        Vec2::new(1.2, 1.0),
    );
    plate(
        &mut p[PELVIS],
        Vec3::new(1.2, 2.4, 0.6),
        v(0.0, -0.2, 3.6),
        rx(0.25),
        c.trim,
        PAINT,
        one,
    );
    for sx in [-1.0f32, 1.0] {
        plate(
            &mut p[PELVIS],
            Vec3::new(1.6, 4.0, 4.6),
            v(sx * 4.6, -0.6, 0.0),
            rz(sx * 0.12),
            c.paint,
            PAINT,
            Vec2::new(0.8, 1.0),
        );
    }

    // chest (origin at the waist, +y up, +z the back)
    let ch = &mut p[CHEST];
    ch.cyl(
        v(0.0, -0.1, 0.0),
        Vec3::Y,
        2.6 * s,
        3.4 * s,
        12,
        c.dark,
        DARK,
    );
    for (i, y) in [1.0f32, 2.4, 3.6].iter().enumerate() {
        plate(
            ch,
            Vec3::new(6.4 - i as f32 * 0.3, 0.9, 4.8),
            v(0.0, *y, 0.0),
            id,
            c.metal,
            METAL,
            Vec2::new(1.05, 1.0),
        );
    }
    plate(
        ch,
        Vec3::new(10.0, 6.6, 7.0),
        v(0.0, 7.4, -0.2),
        id,
        c.paint,
        PAINT,
        Vec2::new(1.22, 1.06),
    );
    plate(
        ch,
        Vec3::new(9.4, 1.8, 6.4),
        v(0.0, 11.0, -0.3),
        id,
        c.paint2,
        PAINT,
        Vec2::new(0.78, 0.85),
    );
    plate(
        ch,
        Vec3::new(5.0, 3.4, 1.2),
        v(0.0, 7.6, -3.9),
        id,
        c.paint2,
        PAINT,
        Vec2::new(1.2, 1.0),
    );
    for sx in [-1.0f32, 1.0] {
        ch.cyl(
            v(sx * 4.7, 8.6, -0.2),
            Vec3::X * sx,
            2.2 * s,
            2.6 * s,
            12,
            c.dark,
            DARK,
        );
        plate(
            ch,
            Vec3::new(3.2, 1.0, 7.6),
            v(sx * 3.6, 10.4, -0.2),
            rz(sx * -0.18),
            c.trim,
            PAINT,
            Vec2::new(0.9, 1.0),
        );
        // back: fins, thrusters, glowing vents, exhaust pipes
        plate(
            ch,
            Vec3::new(0.7, 5.6, 3.0),
            v(sx * 4.6, 8.4, 5.0),
            rz(sx * 0.1),
            c.paint2,
            PAINT,
            Vec2::new(1.0, 0.6),
        );
        let noz = v(sx * 2.4, 4.6, 5.6);
        ch.cyl(
            noz,
            Vec3::new(0.0, -1.0, 0.35).normalize(),
            1.1 * s,
            2.2 * s,
            12,
            c.metal,
            METAL,
        );
        ch.cyl(
            noz + Vec3::new(0.0, -2.2, 0.77) * s,
            Vec3::new(0.0, -1.0, 0.35).normalize(),
            0.75 * s,
            0.1,
            12,
            c.glow,
            GLOW,
        );
        plate(
            ch,
            Vec3::new(0.35, 3.6, 0.3),
            v(sx * 1.6, 8.6, 6.3),
            id,
            c.glow,
            GLOW,
            one,
        );
        plate(
            ch,
            Vec3::new(0.35, 3.0, 0.3),
            v(sx * 2.7, 8.4, 6.3),
            id,
            c.glow,
            GLOW,
            one,
        );
        ch.cyl(
            v(sx * 3.6, 9.6, 3.0),
            Vec3::new(0.0, 0.93, 0.36).normalize(),
            0.35 * s,
            3.6 * s,
            8,
            c.metal,
            METAL,
        );
    }
    plate(
        ch,
        Vec3::new(8.0, 6.6, 2.6),
        v(0.0, 7.6, 4.3),
        id,
        c.dark,
        DARK,
        Vec2::new(1.1, 1.0),
    );
    plate(
        ch,
        Vec3::new(6.6, 4.8, 1.0),
        v(0.0, 8.0, 5.8),
        id,
        c.paint,
        PAINT,
        Vec2::new(1.15, 1.0),
    );
    plate(
        ch,
        Vec3::new(1.2, 7.4, 1.6),
        v(0.0, 7.4, 6.2),
        id,
        c.trim,
        PAINT,
        Vec2::new(0.8, 1.0),
    );
    for (x, y) in [
        (-2.4f32, 5.0f32),
        (2.2, 4.8),
        (-1.2, 10.4),
        (1.4, 10.6),
        (0.0, 4.4),
    ] {
        plate(
            ch,
            Vec3::new(1.0, 0.7, 0.4),
            v(x, y, 6.6),
            id,
            c.dark,
            DARK,
            one,
        );
    }

    // head (origin at the neck)
    let hd = &mut p[HEAD];
    hd.cyl(
        v(0.0, -0.4, 0.0),
        Vec3::Y,
        1.4 * s,
        2.0 * s,
        10,
        c.metal,
        METAL,
    );
    plate(
        hd,
        Vec3::new(4.0, 3.4, 4.4),
        v(0.0, 2.6, 0.1),
        id,
        c.paint2,
        PAINT,
        Vec2::new(0.82, 0.88),
    );
    plate(
        hd,
        Vec3::new(0.7, 1.4, 4.8),
        v(0.0, 4.5, 0.3),
        id,
        c.trim,
        PAINT,
        Vec2::new(1.0, 0.7),
    );
    plate(
        hd,
        Vec3::new(4.3, 0.7, 2.2),
        v(0.0, 2.7, -1.4),
        id,
        c.glow,
        GLOW,
        one,
    );
    plate(
        hd,
        Vec3::new(2.8, 1.6, 1.0),
        v(0.0, 2.2, 2.3),
        id,
        c.dark,
        DARK,
        one,
    );
    for sx in [-1.0f32, 1.0] {
        hd.cyl(
            v(sx * 1.75, 2.4, 0.3),
            Vec3::X * sx,
            0.9 * s,
            0.8 * s,
            10,
            c.dark,
            DARK,
        );
        hd.cyl(
            v(sx * 1.2, 4.2, 1.2),
            Vec3::new(sx * 0.35, 1.0, 0.3).normalize(),
            0.1,
            2.8 * s,
            5,
            c.metal,
            METAL,
        );
    }

    // arms
    for (upper, fore, sx) in [(UPPER_L, FORE_L, -1.0f32), (UPPER_R, FORE_R, 1.0)] {
        let ua = &mut p[upper];
        plate(
            ua,
            Vec3::new(6.2, 4.4, 7.0),
            v(sx * 0.9, 0.9, 0.0),
            rz(sx * -0.15),
            c.paint,
            PAINT,
            Vec2::new(0.78, 0.88),
        );
        plate(
            ua,
            Vec3::new(6.6, 1.1, 7.4),
            v(sx * 1.1, -1.2, 0.0),
            rz(sx * -0.15),
            c.trim,
            PAINT,
            Vec2::new(0.96, 0.98),
        );
        plate(
            ua,
            Vec3::new(5.6, 1.4, 6.0),
            v(sx * 1.2, -2.3, 0.0),
            rz(sx * -0.15),
            c.paint2,
            PAINT,
            Vec2::new(1.05, 1.0),
        );
        plate(
            ua,
            Vec3::new(1.0, 1.6, 5.2),
            v(sx * 0.6, 3.6, 0.0),
            id,
            c.paint2,
            PAINT,
            Vec2::new(1.0, 0.7),
        );
        ua.cyl(
            v(0.0, -1.3, 0.0),
            Vec3::NEG_Y,
            1.5 * s,
            6.2 * s,
            10,
            c.metal,
            METAL,
        );
        plate(
            ua,
            Vec3::new(3.4, 3.6, 3.6),
            v(0.0, -4.0, -0.4),
            id,
            c.paint,
            PAINT,
            Vec2::new(1.1, 1.1),
        );
        ua.cyl(
            v(sx * 0.4, -2.0, 2.0),
            Vec3::NEG_Y,
            0.42 * s,
            5.4 * s,
            6,
            c.metal,
            METAL,
        );
        ua.cyl(
            v(sx * 0.4, -2.0, 2.0),
            Vec3::NEG_Y,
            0.62 * s,
            2.4 * s,
            6,
            c.dark,
            DARK,
        );
        ua.cyl(
            v(-1.7, -8.0, 0.0),
            Vec3::X,
            2.0 * s,
            3.4 * s,
            10,
            c.dark,
            DARK,
        );
        let fa = &mut p[fore];
        plate(
            fa,
            Vec3::new(4.4, 5.8, 4.6),
            v(0.0, -3.8, 0.0),
            id,
            c.paint,
            PAINT,
            Vec2::new(0.8, 0.82),
        );
        plate(
            fa,
            Vec3::new(4.7, 1.0, 4.9),
            v(0.0, -5.6, 0.0),
            id,
            c.paint2,
            PAINT,
            one,
        );
        plate(
            fa,
            Vec3::new(1.0, 4.4, 1.0),
            v(0.0, -3.6, 2.5),
            id,
            c.trim,
            PAINT,
            Vec2::new(0.6, 1.0),
        );
        plate(
            fa,
            Vec3::new(1.2, 3.6, 1.6),
            v(sx * 2.4, -3.8, 0.0),
            id,
            c.dark,
            DARK,
            Vec2::new(0.6, 0.8),
        );
        fa.cyl(
            v(0.0, -7.5, 0.0),
            Vec3::Y,
            1.75 * s,
            1.0 * s,
            10,
            c.metal,
            METAL,
        );
        // the fist: palm, knuckle guard, fingers curled, thumb
        plate(
            fa,
            Vec3::new(3.2, 2.6, 2.4),
            v(0.0, -8.9, 0.0),
            id,
            c.dark,
            DARK,
            Vec2::new(0.95, 1.0),
        );
        plate(
            fa,
            Vec3::new(3.4, 1.0, 2.7),
            v(0.0, -10.0, 0.1),
            id,
            c.paint,
            PAINT,
            one,
        );
        for f in 0..4 {
            plate(
                fa,
                Vec3::new(0.66, 1.4, 1.0),
                v(-1.15 + f as f32 * 0.77, -10.8, -0.5),
                rx(-0.6),
                c.dark,
                DARK,
                one,
            );
        }
        plate(
            fa,
            Vec3::new(0.8, 1.6, 0.9),
            v(-sx * 1.8, -9.0, -0.7),
            rz(sx * 0.4),
            c.dark,
            DARK,
            one,
        );
    }

    // legs
    for (th, sh, ft) in [(THIGH_L, SHIN_L, FOOT_L), (THIGH_R, SHIN_R, FOOT_R)] {
        let t = &mut p[th];
        t.cyl(
            v(-1.5, 0.0, 0.0),
            Vec3::X,
            2.1 * s,
            3.0 * s,
            10,
            c.dark,
            DARK,
        );
        plate(
            t,
            Vec3::new(4.2, 7.0, 4.8),
            v(0.0, -4.4, 0.0),
            id,
            c.paint,
            PAINT,
            Vec2::new(1.18, 1.1),
        );
        plate(
            t,
            Vec3::new(3.0, 4.6, 0.9),
            v(0.0, -4.6, 2.6),
            id,
            c.dark,
            DARK,
            Vec2::new(1.1, 1.0),
        );
        t.cyl(
            v(1.2, -2.2, 3.2),
            Vec3::NEG_Y,
            0.4 * s,
            5.0 * s,
            6,
            c.metal,
            METAL,
        );
        plate(
            t,
            Vec3::new(3.6, 2.6, 1.6),
            v(0.0, -8.8, -2.3),
            rx(0.2),
            c.paint2,
            PAINT,
            Vec2::new(0.8, 1.0),
        );
        let n = &mut p[sh];
        n.cyl(
            v(-1.8, 0.0, 0.0),
            Vec3::X,
            1.9 * s,
            3.6 * s,
            10,
            c.dark,
            DARK,
        );
        plate(
            n,
            Vec3::new(4.8, 7.8, 5.6),
            v(0.0, -4.6, 0.2),
            id,
            c.paint,
            PAINT,
            Vec2::new(0.82, 0.8),
        );
        plate(
            n,
            Vec3::new(2.8, 4.2, 1.4),
            v(0.0, -4.0, 3.2),
            id,
            c.dark,
            DARK,
            Vec2::new(0.8, 1.0),
        );
        plate(
            n,
            Vec3::new(1.6, 0.3, 0.3),
            v(0.0, -3.0, 4.0),
            id,
            c.glow,
            GLOW,
            one,
        );
        plate(
            n,
            Vec3::new(1.6, 0.3, 0.3),
            v(0.0, -3.8, 4.0),
            id,
            c.glow,
            GLOW,
            one,
        );
        plate(
            n,
            Vec3::new(5.1, 0.9, 5.9),
            v(0.0, -7.6, 0.2),
            id,
            c.trim,
            PAINT,
            one,
        );
        let f = &mut p[ft];
        plate(
            f,
            Vec3::new(5.2, 2.2, 8.6),
            v(0.0, -1.0, -1.4),
            id,
            c.dark,
            DARK,
            Vec2::new(0.8, 0.85),
        );
        plate(
            f,
            Vec3::new(5.0, 1.6, 2.6),
            v(0.0, -1.2, -5.4),
            rx(0.15),
            c.paint2,
            PAINT,
            one,
        );
        plate(
            f,
            Vec3::new(3.4, 1.6, 2.2),
            v(0.0, -1.1, 3.2),
            id,
            c.paint,
            PAINT,
            Vec2::new(0.8, 1.0),
        );
    }
    p
}

// ---------------------------------------------------------------- buildings

/// Footprints (half sizes, square): the three lot sizes (the largest is
/// also the new building on either old works' lot).
pub const FOOTPRINTS: [f32; 3] = [7.0, 8.0, 9.0];

pub fn footprint_index(half: f32) -> usize {
    FOOTPRINTS
        .iter()
        .position(|&h| (h - half).abs() < 0.01)
        .unwrap_or(0)
}

const WALL_T: f32 = 0.5;

/// One wall of a floor (the face whose outward normal is `n`, on a
/// footprint of half size `half`), with rectangular gaps (u0, v0, u1, v1
/// in metres along the wall from its left end and up from the floor).
fn wall(m: &mut Mb, half: f32, n: Vec3, gaps: &[[f32; 4]], col: Vec3) {
    let w = half * 2.0;
    let along = Vec3::Y.cross(n);
    // Split the wall into cells by the gaps' edges; keep the cells not in a gap.
    let mut us = vec![0.0, w];
    let mut vs = vec![0.0, FLOOR_H];
    for g in gaps {
        us.extend([g[0], g[2]]);
        vs.extend([g[1], g[3]]);
    }
    us.sort_by(f32::total_cmp);
    us.dedup();
    vs.sort_by(f32::total_cmp);
    vs.dedup();
    for i in 0..us.len() - 1 {
        for j in 0..vs.len() - 1 {
            let (u0, u1, v0, v1) = (us[i], us[i + 1], vs[j], vs[j + 1]);
            let (cu, cv) = ((u0 + u1) * 0.5, (v0 + v1) * 0.5);
            if gaps
                .iter()
                .any(|g| cu > g[0] && cu < g[2] && cv > g[1] && cv < g[3])
            {
                continue;
            }
            let c = n * (half - WALL_T * 0.5) + along * (cu - half) + Vec3::Y * cv;
            let rot = Quat::from_rotation_arc(Vec3::Z, n);
            m.cube(
                c,
                Vec3::new(u1 - u0, v1 - v0, WALL_T),
                rot,
                col,
                class::FACADE,
            );
        }
    }
}

/// A floor of a building on footprint `half`: walls, a ledge at its foot,
/// the dark inside; cracked or holed on its +z face (the floor's node is
/// turned to face the hit); the top floor has the roof.
pub fn floor(half: f32, look: crate::city::Look, top: bool, seed: u32) -> Mb {
    use crate::city::Look;
    let mut m = Mb::new();
    let wallc = Vec3::splat(0.9);
    let dark = Vec3::splat(0.06);
    let w = half * 2.0;
    let mut r = Rand::new(seed);
    // The inside: seen through holes (and it keeps the floor from being
    // see-through).
    m.cube(
        Vec3::new(0.0, FLOOR_H * 0.5, 0.0),
        Vec3::new(w - 1.6, FLOOR_H - 0.2, w - 1.6),
        Quat::IDENTITY,
        dark,
        class::INSIDE,
    );
    let faces = [Vec3::Z, Vec3::X, Vec3::NEG_Z, Vec3::NEG_X];
    for (i, n) in faces.into_iter().enumerate() {
        let gaps: Vec<[f32; 4]> = match (look, i) {
            (Look::Cracked, 0) => vec![[w * 0.62, FLOOR_H - 1.3, w * 0.9, FLOOR_H]],
            (Look::Cracked, 1) => vec![[0.0, FLOOR_H - 0.9, w * 0.22, FLOOR_H]],
            (Look::Holed, 0) => vec![
                [w * 0.28, 0.9, w * 0.72, FLOOR_H - 0.5],
                [w * 0.8, FLOOR_H - 1.6, w, FLOOR_H],
            ],
            (Look::Holed, 1) => vec![[0.0, FLOOR_H - 1.8, w * 0.35, FLOOR_H]],
            _ => vec![],
        };
        wall(&mut m, half, n, &gaps, wallc);
    }
    // The ledge (a band at the floor's foot) and corner pilasters.
    m.cube(
        Vec3::new(0.0, 0.2, 0.0),
        Vec3::new(w + 0.5, 0.4, w + 0.5),
        Quat::IDENTITY,
        Vec3::splat(0.75),
        class::PLAIN,
    );
    for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        m.cube(
            Vec3::new(x * (half - 0.1), FLOOR_H * 0.5, z * (half - 0.1)),
            Vec3::new(0.9, FLOOR_H, 0.9),
            Quat::IDENTITY,
            Vec3::splat(0.8),
            class::PLAIN,
        );
    }
    // Cracks: dark zig-zags on the hit face (and its neighbour).
    if look != Look::Intact {
        let n_cracks = if look == Look::Holed { 5 } else { 3 };
        for k in 0..n_cracks {
            let face = if k % 3 == 2 { Vec3::X } else { Vec3::Z };
            let along = Vec3::Y.cross(face);
            let mut p = Vec2::new(r.r(-half * 0.8, half * 0.8), r.r(0.6, FLOOR_H - 0.6));
            for _ in 0..4 {
                let step = Vec2::new(
                    r.r(-1.2, 1.2),
                    r.r(0.5, 1.0) * if r.u() < 0.5 { 1.0 } else { -1.0 },
                );
                let q = (p + step).clamp(
                    Vec2::new(-half + 0.5, 0.2),
                    Vec2::new(half - 0.5, FLOOR_H - 0.2),
                );
                let mid = (p + q) * 0.5;
                let len = (q - p).length();
                let ang = (q - p).y.atan2((q - p).x);
                let c = face * (half + 0.03) + along * mid.x + Vec3::Y * mid.y;
                let rot = Quat::from_rotation_arc(Vec3::Z, face) * Quat::from_rotation_z(ang);
                m.cube(c, Vec3::new(len, 0.14, 0.08), rot, dark, class::INSIDE);
                p = q;
            }
        }
    }
    // Holed: twisted rebar at the hole's edge.
    if look == Look::Holed {
        for k in 0..6 {
            let x = -half * 0.44 + k as f32 * half * 0.17;
            let base = Vec3::new(x, FLOOR_H - 0.5, half - 0.2);
            m.cyl(
                base,
                Vec3::new(r.r(-0.3, 0.3), -1.0, r.r(0.2, 0.8)).normalize(),
                0.08,
                r.r(0.6, 1.4),
                4,
                Vec3::splat(0.25),
                class::PLAIN,
            );
        }
    }
    if top {
        roof(&mut m, half, FLOOR_H, &mut r);
    }
    m
}

/// A roof on top of a building at height `y`: slab, parapet, rooftop plant
/// (a water tank, vents).
fn roof(m: &mut Mb, half: f32, y: f32, r: &mut Rand) {
    let w = half * 2.0;
    m.cube(
        Vec3::new(0.0, y + 0.15, 0.0),
        Vec3::new(w, 0.3, w),
        Quat::IDENTITY,
        Vec3::splat(0.55),
        class::PLAIN,
    );
    for n in [Vec3::Z, Vec3::X, Vec3::NEG_Z, Vec3::NEG_X] {
        let along = Vec3::Y.cross(n).abs();
        m.cube(
            n * (half - 0.2) + Vec3::Y * (y + 0.7),
            along * w + n.abs() * 0.4 + Vec3::Y * 1.0,
            Quat::IDENTITY,
            Vec3::splat(0.85),
            class::PLAIN,
        );
    }
    let tank = Vec3::new(
        r.r(-half * 0.4, half * 0.4),
        y + 0.3,
        r.r(-half * 0.4, half * 0.4),
    );
    m.cyl(tank, Vec3::Y, 1.4, 2.4, 10, Vec3::splat(0.45), class::PLAIN);
    for _ in 0..3 {
        let s = Vec3::new(r.r(1.0, 2.2), r.r(0.8, 1.4), r.r(1.0, 2.2));
        m.cube(
            Vec3::new(
                r.r(-half * 0.6, half * 0.6),
                y + 0.3 + s.y * 0.5,
                r.r(-half * 0.6, half * 0.6),
            ),
            s,
            Quat::IDENTITY,
            Vec3::splat(0.6),
            class::PLAIN,
        );
    }
}

/// The far stand-in: a whole intact building of `floors` floors as a few
/// boxes (windows come from the shader), with its roof.
pub fn whole(half: f32, floors: usize, seed: u32) -> Mb {
    let mut m = Mb::new();
    let w = half * 2.0;
    let h = floors as f32 * FLOOR_H;
    m.cube(
        Vec3::new(0.0, h * 0.5, 0.0),
        Vec3::new(w, h, w),
        Quat::IDENTITY,
        Vec3::splat(0.9),
        class::FACADE,
    );
    for f in 0..floors {
        m.cube(
            Vec3::new(0.0, f as f32 * FLOOR_H + 0.2, 0.0),
            Vec3::new(w + 0.5, 0.4, w + 0.5),
            Quat::IDENTITY,
            Vec3::splat(0.75),
            class::PLAIN,
        );
    }
    roof(&mut m, half, h, &mut Rand::new(seed));
    m
}

/// What's left when a building has come down: a heap of chunks.
pub fn rubble(half: f32, seed: u32) -> Mb {
    let mut m = Mb::new();
    let mut r = Rand::new(seed);
    m.blob(
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(half * 0.9, half * 0.32, half * 0.9),
        seed,
        Vec3::splat(0.55),
        class::PLAIN,
    );
    for _ in 0..22 {
        let s = Vec3::new(r.r(1.0, 2.8), r.r(0.6, 1.6), r.r(1.0, 2.8));
        let a = r.r(0.0, TAU);
        let d = r.r(0.0, half * 0.8);
        let y = (half * 0.3) * (1.0 - d / half) + 0.3;
        let rot = Quat::from_rotation_y(r.r(0.0, PI)) * Quat::from_rotation_x(r.r(-0.4, 0.4));
        m.cube(
            Vec3::new(a.cos() * d, y, a.sin() * d),
            s,
            rot,
            Vec3::splat(r.r(0.5, 0.85)),
            class::PLAIN,
        );
    }
    for _ in 0..8 {
        let a = r.r(0.0, TAU);
        m.cyl(
            Vec3::new(a.cos() * half * 0.4, half * 0.2, a.sin() * half * 0.4),
            Vec3::new(r.r(-1.0, 1.0), 0.6, r.r(-1.0, 1.0)).normalize(),
            0.08,
            r.r(1.0, 2.5),
            4,
            Vec3::splat(0.25),
            class::PLAIN,
        );
    }
    m
}

/// A chunk of concrete for the debris pool (unit size).
pub fn chunk() -> Mb {
    let mut m = Mb::new();
    m.bbox(
        Vec3::ZERO,
        Vec3::new(1.0, 0.7, 0.85),
        Quat::from_rotation_y(0.3),
        0.12,
        lin(0.62, 0.6, 0.58),
        class::PLAIN,
        Vec2::new(0.8, 0.9),
    );
    m.cube(
        Vec3::new(0.2, 0.3, 0.1),
        Vec3::new(0.5, 0.3, 0.4),
        Quat::from_rotation_z(0.4),
        lin(0.5, 0.48, 0.46),
        class::PLAIN,
    );
    m
}

// ---------------------------------------------------------------- the old works: the mill and its grain silo

/// The old works' material classes (WORKS_WGSL reads the vertex alpha).
pub mod wclass {
    /// Weathered poured concrete (the silo).
    pub const CONCRETE: f32 = 1.0;
    pub const BRICK: f32 = 0.9;
    /// Painted iron (ladders, girders, window bars).
    pub const IRON: f32 = 0.75;
    /// Stone, slate, timber, grain.
    pub const STONE: f32 = 0.6;
    /// Old small-paned glass.
    pub const GLASS: f32 = 0.42;
    pub const INSIDE: f32 = 0.2;
}

/// The old works' colours: weathered concrete and soot brick (not the
/// blocks' grey), dark iron, spilt grain.
pub struct WorksColors {
    pub concrete: Vec3,
    pub concrete_dark: Vec3,
    pub rebar: Vec3,
    pub grain: Vec3,
    pub frame_dark: Vec3,
    pub brick: Vec3,
    pub brick_light: Vec3,
    /// Brick for flying debris: browner and duller than the walls, so a
    /// chunk in the dusk light never reads as an ember.
    pub brick_debris: Vec3,
    pub stone: Vec3,
    pub slate: Vec3,
    pub glass: Vec3,
    pub inside: Vec3,
    pub timber: Vec3,
}

pub fn works_colors() -> WorksColors {
    WorksColors {
        concrete: lin(0.72, 0.70, 0.66),
        concrete_dark: lin(0.52, 0.51, 0.49),
        rebar: lin(0.24, 0.24, 0.26),
        grain: lin(0.86, 0.72, 0.44),
        frame_dark: lin(0.22, 0.24, 0.26),
        brick: lin(0.60, 0.30, 0.22),
        brick_light: lin(0.86, 0.78, 0.62),
        brick_debris: lin(0.42, 0.32, 0.29),
        stone: lin(0.72, 0.68, 0.61),
        slate: lin(0.33, 0.34, 0.38),
        glass: lin(0.2, 0.22, 0.25),
        inside: Vec3::splat(0.03),
        timber: lin(0.36, 0.24, 0.16),
    }
}

/// A turn about the vertical taking +z to `n` (in the ground plane; it
/// keeps up as up, unlike an arc for the opposite way).
fn facing(n: Vec3) -> Quat {
    Quat::from_rotation_y(n.x.atan2(n.z))
}

/// An angle folded into -PI..PI.
fn wrap(a: f32) -> f32 {
    if a > PI { a - TAU } else { a }
}

/// A unit direction in the ground plane at angle `a` (0: +z, the side a
/// hit's damage is built on).
fn around(a: f32) -> Vec3 {
    Vec3::new(a.sin(), 0.0, a.cos())
}

impl Mb {
    /// A vertex with its own uv (metres along a curved surface).
    fn vu(&mut self, p: Vec3, n: Vec3, uv: Vec2, col: Vec3, a: f32) -> u32 {
        self.m.pos.push(p.to_array());
        self.m.nrm.push(n.to_array());
        self.m.uv.push(uv.to_array());
        self.m.col.push([col.x, col.y, col.z, a]);
        (self.m.pos.len() - 1) as u32
    }

    /// A flat triangle facing `n`.
    fn flat_tri(&mut self, p: [Vec3; 3], n: Vec3, col: Vec3, a: f32) {
        let i = p.map(|q| self.v(q, n, col, a));
        self.tri_out(i[0], i[1], i[2]);
    }

    /// A box from `a` to `b` (a strut, a girder) `t` thick.
    fn strut(&mut self, a: Vec3, b: Vec3, t: f32, col: Vec3, cls: f32) {
        let d = b - a;
        let len = d.length();
        if len < 1e-4 {
            return;
        }
        self.cube(
            (a + b) * 0.5,
            Vec3::new(t, len, t),
            Quat::from_rotation_arc(Vec3::Y, d / len),
            col,
            cls,
        );
    }

    /// A round shell through `rows` (heights), `seg` segments round, its
    /// radius per vertex from `r(angle, y)`, facing out (or in), with the
    /// cells for which `skip(angle, y)` left open; uv in metres round it.
    #[allow(clippy::too_many_arguments)]
    fn shell(
        &mut self,
        rows: &[f32],
        seg: u32,
        r: impl Fn(f32, f32) -> f32,
        skip: impl Fn(f32, f32) -> bool,
        col: Vec3,
        a: f32,
        inward: bool,
    ) {
        let base = self.m.pos.len() as u32;
        let cols = seg + 1;
        let (lo, hi) = (rows[0], rows[rows.len() - 1]);
        for &y in rows {
            for i in 0..=seg {
                let ang = i as f32 / seg as f32 * TAU;
                let d = around(ang);
                let rr = r(ang, y);
                let shade = 0.8 + 0.2 * ((y - lo) / (hi - lo).max(0.01));
                self.vu(
                    d * rr + Vec3::Y * y,
                    if inward { -d } else { d },
                    Vec2::new(ang * rr, y),
                    col * shade,
                    a,
                );
            }
        }
        for j in 0..rows.len() as u32 - 1 {
            for i in 0..seg {
                let ang = (i as f32 + 0.5) / seg as f32 * TAU;
                if skip(ang, (rows[j as usize] + rows[j as usize + 1]) * 0.5) {
                    continue;
                }
                let v0 = base + j * cols + i;
                self.tri_out(v0, v0 + 1, v0 + cols);
                self.tri_out(v0 + 1, v0 + cols + 1, v0 + cols);
            }
        }
    }

    /// A flat ring (annulus) at height `y` between radii `r0` and `r1`,
    /// facing up.
    fn annulus(&mut self, y: f32, r0: f32, r1: f32, seg: u32, col: Vec3, a: f32) {
        let base = self.m.pos.len() as u32;
        for i in 0..=seg {
            let d = around(i as f32 / seg as f32 * TAU);
            self.v(d * r0 + Vec3::Y * y, Vec3::Y, col, a);
            self.v(d * r1 + Vec3::Y * y, Vec3::Y, col, a);
        }
        for i in 0..seg {
            let v = base + i * 2;
            self.tri_out(v, v + 1, v + 2);
            self.tri_out(v + 1, v + 3, v + 2);
        }
    }
}

/// The radius of the silo's stage `i` (0 at the bottom): each one a little
/// narrower than the one below, so it slides down into it.
pub fn stage_radius(i: usize) -> f32 {
    BOTTOM_STAGE_R - 0.4 * i as f32
}

/// The bottom stage's radius.
const BOTTOM_STAGE_R: f32 = SILO_R - 1.9;

/// Where the service ladder runs up the silo (an angle; 0: +z).
const LADDER_AT: f32 = 1.9;

/// One of the silo's stages (one floor tall, origin at its foot): a drum of
/// weathered concrete with a collar round its top and a length of the
/// service ladder; the top stage carries the cone roof, its head house and
/// a railing round the roof's edge. Cracked and spalled, or broken open
/// with the rebar showing, on +z.
pub fn silo_stage(i: usize, look: crate::city::Look, seed: u32) -> Mb {
    use crate::city::Look;
    use wclass::*;
    let c = works_colors();
    let mut m = Mb::new();
    let r = stage_radius(i);
    let h = FLOOR_H;
    let mut rnd = Rand::new(seed);
    let near = |ang: f32, w: f32| (1.0 - wrap(ang).abs() / w).max(0.0);
    let spall = match look {
        Look::Intact => 0.0,
        Look::Cracked => 0.3,
        Look::Holed => 0.45,
    };
    let holed = look == Look::Holed;
    let rows = [0.0, 1.0, 2.0, 3.0, h - 0.35];
    let radius = |ang: f32, y: f32| {
        r - if y > 0.5 && y < h - 0.5 {
            spall * near(ang, 0.6)
        } else {
            0.0
        }
    };
    m.shell(
        &rows,
        32,
        radius,
        |ang, y| holed && wrap(ang).abs() < 0.3 && y > 1.0 && y < 3.0,
        c.concrete,
        CONCRETE,
        false,
    );
    if holed {
        // The dark inside, seen through the break, and rebar sticking out.
        m.shell(
            &[0.1, h - 0.2],
            32,
            |_, _| r - 0.4,
            |_, _| false,
            c.inside,
            INSIDE,
            true,
        );
        for _ in 0..10 {
            let ang = rnd.r(-0.32, 0.32);
            let y = if rnd.u() < 0.5 {
                rnd.r(0.9, 1.2)
            } else {
                rnd.r(2.8, 3.1)
            };
            let p = around(ang) * r + Vec3::Y * y;
            m.strut(
                p,
                p + around(ang + rnd.r(-0.4, 0.4)) * rnd.r(0.4, 1.0) + Vec3::Y * rnd.r(-0.5, 0.5),
                0.07,
                c.rebar,
                IRON,
            );
        }
    }
    if look != Look::Intact {
        // Cracks across the concrete, and chunks knocked out of it.
        for _ in 0..if holed { 6 } else { 4 } {
            let mut a = rnd.r(-0.5, 0.5);
            let mut y = rnd.r(0.6, h - 0.8);
            for _ in 0..4 {
                let (a2, y2) = (
                    a + rnd.r(-0.12, 0.12),
                    (y + rnd.r(0.4, 0.8) * if rnd.u() < 0.5 { 1.0 } else { -1.0 })
                        .clamp(0.3, h - 0.5),
                );
                let (p, q) = (
                    around(a) * (radius(a, y) + 0.03) + Vec3::Y * y,
                    around(a2) * (radius(a2, y2) + 0.03) + Vec3::Y * y2,
                );
                m.strut(p, q, 0.12, Vec3::splat(0.04), INSIDE);
                (a, y) = (a2, y2);
            }
        }
        for _ in 0..5 {
            let a = rnd.r(-0.55, 0.55);
            m.cube(
                around(a) * (radius(a, 2.0) - 0.05) + Vec3::Y * rnd.r(0.7, h - 0.8),
                Vec3::new(rnd.r(0.5, 1.0), rnd.r(0.3, 0.6), 0.2),
                Quat::from_rotation_y(a),
                c.concrete_dark,
                CONCRETE,
            );
        }
    }
    // The collar: a ring proud of the drum, its top covering the gap to the
    // stage above.
    m.cyl(
        Vec3::Y * (h - 0.4),
        Vec3::Y,
        r + 0.2,
        0.4,
        32,
        c.concrete_dark,
        CONCRETE,
    );
    // This stage's length of the service ladder (rails, rungs, a hoop).
    let d = around(LADDER_AT);
    let side = Vec3::new(LADDER_AT.cos(), 0.0, -LADDER_AT.sin());
    let out = r + 0.55;
    for s in [-0.35f32, 0.35] {
        let base = d * out + side * s;
        m.strut(base, base + Vec3::Y * h, 0.09, c.rebar, IRON);
    }
    for k in 0..8 {
        let y = 0.25 + k as f32 * 0.5;
        m.strut(
            d * out - side * 0.35 + Vec3::Y * y,
            d * out + side * 0.35 + Vec3::Y * y,
            0.06,
            c.rebar,
            IRON,
        );
    }
    for s in [-1.0f32, 1.0] {
        m.strut(
            d * (r + 0.1) + side * s * 0.35 + Vec3::Y * (h - 0.6),
            d * out + side * s * 0.35 + Vec3::Y * (h - 0.6),
            0.07,
            c.rebar,
            IRON,
        );
    }
    if i == crate::city::SILO_STAGES - 1 {
        // The cone roof, its little head house, a railing round its edge.
        let rise = 4.2;
        let base = m.m.pos.len() as u32;
        let seg = 32u32;
        let (r0, r1) = (r + 0.35, 1.3);
        let slope = (rise / (r0 - r1)).atan();
        for (k, (rr, y)) in [(r0, h), (r1, h + rise)].into_iter().enumerate() {
            for i in 0..=seg {
                let ang = i as f32 / seg as f32 * TAU;
                let dd = around(ang);
                let n = (dd * slope.sin() + Vec3::Y * slope.cos()).normalize();
                m.vu(
                    dd * rr + Vec3::Y * y,
                    n,
                    Vec2::new(ang * r0, (k as f32) * 6.0),
                    c.concrete_dark * (0.85 + 0.15 * k as f32),
                    CONCRETE,
                );
            }
        }
        for i in 0..seg {
            let v0 = base + i;
            m.tri_out(v0, v0 + 1, v0 + seg + 1);
            m.tri_out(v0 + 1, v0 + seg + 2, v0 + seg + 1);
        }
        m.bbox(
            Vec3::new(0.0, h + rise + 1.0, 0.0),
            Vec3::new(2.8, 2.2, 2.6),
            Quat::from_rotation_y(0.3),
            0.08,
            c.concrete,
            CONCRETE,
            Vec2::ONE,
        );
        m.bbox(
            Vec3::new(0.0, h + rise + 2.25, 0.0),
            Vec3::new(3.2, 0.3, 3.0),
            Quat::from_rotation_y(0.3),
            0.05,
            c.slate,
            STONE,
            Vec2::ONE,
        );
        m.cube(
            Quat::from_rotation_y(0.3) * Vec3::new(0.0, h + rise + 0.8, 1.32),
            Vec3::new(0.9, 1.6, 0.06),
            Quat::from_rotation_y(0.3),
            c.timber,
            STONE,
        );
        for k in 0..16 {
            let dk = around(k as f32 / 16.0 * TAU);
            let d1 = around((k + 1) as f32 / 16.0 * TAU);
            m.strut(
                dk * (r - 0.2) + Vec3::Y * (h + 0.1),
                dk * (r - 0.2) + Vec3::Y * (h + 1.2),
                0.1,
                c.rebar,
                IRON,
            );
            m.strut(
                dk * (r - 0.2) + Vec3::Y * (h + 1.2),
                d1 * (r - 0.2) + Vec3::Y * (h + 1.2),
                0.1,
                c.rebar,
                IRON,
            );
        }
    }
    m
}

/// The silo's footing: a low round concrete plinth the stages sink down
/// into (it stays until the lot is cleared).
pub fn silo_base() -> Mb {
    use wclass::*;
    let c = works_colors();
    let mut m = Mb::new();
    let (r0, r1, h) = (stage_radius(0) + 0.3, stage_radius(0) + 1.5, 1.0);
    m.shell(
        &[0.0, h],
        40,
        |_, _| r1,
        |_, _| false,
        c.concrete_dark,
        CONCRETE,
        false,
    );
    m.shell(
        &[0.0, h],
        40,
        |_, _| r0,
        |_, _| false,
        c.concrete_dark,
        CONCRETE,
        true,
    );
    m.annulus(h, r0 - 0.1, r1 + 0.1, 40, c.concrete, CONCRETE);
    m.annulus(0.05, 0.0, r0, 24, c.inside * 2.0, INSIDE);
    m
}

/// What's left of the silo: its cone roof sitting low in the footing,
/// broken concrete round it, heaps of spilt grain, the ladder lying.
pub fn silo_remains(seed: u32) -> Mb {
    use wclass::*;
    let c = works_colors();
    let mut m = Mb::new();
    let mut r = Rand::new(seed);
    let rl = stage_radius(crate::city::SILO_STAGES - 1);
    m.shell(
        &[0.0, 0.6],
        32,
        |_, _| rl,
        |_, _| false,
        c.concrete_dark,
        CONCRETE,
        false,
    );
    // The cone, flattened, with its head house knocked askew.
    let base = m.m.pos.len() as u32;
    for (k, (rr, y)) in [(rl + 0.3, 0.6), (1.2, 2.4)].into_iter().enumerate() {
        for i in 0..=32u32 {
            let ang = i as f32 / 32.0 * TAU;
            m.vu(
                around(ang) * rr + Vec3::Y * y,
                (around(ang) * 0.2 + Vec3::Y).normalize(),
                Vec2::new(ang * rl, k as f32 * 6.0),
                c.concrete_dark,
                CONCRETE,
            );
        }
    }
    for i in 0..32u32 {
        m.tri_out(base + i, base + i + 1, base + i + 33);
        m.tri_out(base + i + 1, base + i + 34, base + i + 33);
    }
    m.bbox(
        Vec3::new(0.6, 3.0, 0.4),
        Vec3::new(2.8, 2.0, 2.6),
        Quat::from_rotation_z(0.25) * Quat::from_rotation_y(0.7),
        0.08,
        c.concrete,
        CONCRETE,
        Vec2::ONE,
    );
    for _ in 0..14 {
        let a = r.r(0.0, TAU);
        let d = r.r(SILO_R - 3.0, SILO_R + 3.0);
        let rot = Quat::from_rotation_y(r.r(0.0, TAU)) * Quat::from_rotation_x(r.r(-0.5, 0.5));
        m.cube(
            around(a) * d + Vec3::Y * 0.6,
            Vec3::new(r.r(1.0, 2.4), r.r(0.5, 1.1), r.r(0.8, 1.8)),
            rot,
            if r.u() < 0.5 {
                c.concrete
            } else {
                c.concrete_dark
            },
            CONCRETE,
        );
    }
    for _ in 0..6 {
        let a = r.r(0.0, TAU);
        m.blob(
            around(a) * r.r(SILO_R - 1.0, SILO_R + 2.5),
            Vec3::new(2.4, 0.9, 2.4),
            r.pick(90) as u32,
            c.grain,
            STONE,
        );
    }
    let a = LADDER_AT + 0.3;
    let p = around(a) * (SILO_R + 3.0) + Vec3::Y * 0.3;
    let dir = around(a + 1.4);
    for s in [-0.35f32, 0.35] {
        m.strut(
            p - dir * 5.0 + around(a) * s,
            p + dir * 5.0 + around(a) * s,
            0.1,
            c.rebar,
            IRON,
        );
    }
    m
}

/// The width of one of the mill's roof bays.
pub fn bay_width() -> f32 {
    2.0 * HALL_HALF.x / HALL_BAYS as f32
}

/// One brick wall, `t` thick, in the plane through `c` facing `n` (in the
/// ground plane), `w` wide and `h` tall from y 0, with rectangular openings
/// (u0, v0, u1, v1 in metres from its left end and from the ground).
#[allow(clippy::too_many_arguments)]
fn brick_wall(m: &mut Mb, c: Vec3, n: Vec3, w: f32, h: f32, t: f32, gaps: &[[f32; 4]], col: Vec3) {
    let along = Vec3::Y.cross(n);
    let rot = facing(n);
    let mut us = vec![0.0, w];
    let mut vs = vec![0.0, h];
    for g in gaps {
        us.extend([g[0], g[2]]);
        vs.extend([g[1], g[3]]);
    }
    us.sort_by(f32::total_cmp);
    us.dedup();
    vs.sort_by(f32::total_cmp);
    vs.dedup();
    for i in 0..us.len() - 1 {
        for j in 0..vs.len() - 1 {
            let (u0, u1, v0, v1) = (us[i], us[i + 1], vs[j], vs[j + 1]);
            let (cu, cv) = ((u0 + u1) * 0.5, (v0 + v1) * 0.5);
            if u1 - u0 < 1e-3
                || v1 - v0 < 1e-3
                || gaps
                    .iter()
                    .any(|g| cu > g[0] && cu < g[2] && cv > g[1] && cv < g[3])
            {
                continue;
            }
            m.cube(
                c + along * (cu - w * 0.5) + Vec3::Y * cv,
                Vec3::new(u1 - u0, v1 - v0, t),
                rot,
                col,
                wclass::BRICK,
            );
        }
    }
}

/// Dark zig-zag cracks on a wall face through `c` facing `n`.
fn cracks(m: &mut Mb, r: &mut Rand, c: Vec3, n: Vec3, w: f32, h: f32, count: usize) {
    let along = Vec3::Y.cross(n);
    for _ in 0..count {
        let mut p = Vec2::new(r.r(-w * 0.4, w * 0.4), r.r(1.0, h - 1.0));
        for _ in 0..4 {
            let step = Vec2::new(
                r.r(-1.0, 1.0),
                r.r(0.5, 1.0) * if r.u() < 0.5 { 1.0 } else { -1.0 },
            );
            let q = (p + step).clamp(
                Vec2::new(-w * 0.5 + 0.3, 0.3),
                Vec2::new(w * 0.5 - 0.3, h - 0.3),
            );
            let mid = (p + q) * 0.5;
            let ang = (q - p).y.atan2((q - p).x);
            let rot = facing(n) * Quat::from_rotation_z(ang);
            m.cube(
                c + n * 0.03 + along * mid.x + Vec3::Y * mid.y,
                Vec3::new((q - p).length(), 0.14, 0.08),
                rot,
                Vec3::splat(0.04),
                wclass::INSIDE,
            );
            p = q;
        }
    }
}

/// One of the mill's roof bays (origin at its middle, on the ground):
/// brick side walls with a tall small-paned window each, piers and a
/// stone cornice, and one tooth of the sawtooth roof: a slate slope rising
/// to +x and a glazed upright face. `ends`: 1 closes its -x end (a big
/// doorway), 2 its +x end. Cracked or holed on the `side` long face (+1:
/// +z, -1: -z).
pub fn hall_bay(look: crate::city::Look, ends: u8, side: f32, seed: u32) -> Mb {
    use crate::city::Look;
    use wclass::*;
    let c = works_colors();
    let mut m = Mb::new();
    let mut r = Rand::new(seed);
    let w = bay_width();
    let zh = HALL_HALF.y;
    let (wh, th) = (HALL_WALL_H, HALL_TOOTH_H);
    // The dark inside (seen through holes and broken panes).
    m.cube(
        Vec3::new(0.0, wh * 0.5, 0.0),
        Vec3::new(w, wh - 0.2, 2.0 * zh - 1.2),
        Quat::IDENTITY,
        c.inside,
        INSIDE,
    );
    for s in [1.0f32, -1.0] {
        let n = Vec3::Z * s;
        let hit = s == side && look != Look::Intact;
        let holed = hit && look == Look::Holed;
        // The wall runs along x; seen from outside, its left end is -x on
        // +z and +x on -z.
        let u = |x: f32| if s > 0.0 { x + w * 0.5 } else { w * 0.5 - x };
        let (hx, hy) = if holed { (2.7, 0.0) } else { (2.0, 1.5) };
        let win = [u(-hx).min(u(hx)), hy, u(-hx).max(u(hx)), 6.3];
        let wall_c = n * (zh - 0.25);
        brick_wall(&mut m, wall_c, n, w, wh, 0.5, &[win], c.brick);
        // Half piers at the bay's edges (the next bay brings the other half),
        // the plinth and the cornice.
        for x in [-w * 0.5 + 0.22, w * 0.5 - 0.22] {
            m.cube(
                Vec3::new(x, wh * 0.5, s * (zh + 0.05)),
                Vec3::new(0.45, wh, 0.6),
                Quat::IDENTITY,
                c.brick * 0.9,
                BRICK,
            );
        }
        m.cube(
            Vec3::new(0.0, 0.3, s * (zh + 0.05)),
            Vec3::new(w, 0.6, 0.6),
            Quat::IDENTITY,
            c.stone * 0.8,
            STONE,
        );
        m.cube(
            Vec3::new(0.0, wh - 0.2, s * (zh + 0.1)),
            Vec3::new(w, 0.45, 0.7),
            Quat::IDENTITY,
            c.stone,
            STONE,
        );
        if !holed {
            // The window: small panes, glazing bars, a stone sill and an
            // arched lintel with its keystone (some panes broken when hit).
            let gz = s * (zh - 0.45);
            if hit {
                m.cube(
                    Vec3::new(0.0, 3.9, gz - s * 0.1),
                    Vec3::new(4.0, 4.8, 0.1),
                    Quat::IDENTITY,
                    c.inside,
                    INSIDE,
                );
                m.cube(
                    Vec3::new(1.0, 2.6, gz),
                    Vec3::new(2.0, 2.2, 0.1),
                    Quat::IDENTITY,
                    c.glass,
                    GLASS,
                );
            } else {
                m.cube(
                    Vec3::new(0.0, 3.9, gz),
                    Vec3::new(4.0, 4.8, 0.1),
                    Quat::IDENTITY,
                    c.glass,
                    GLASS,
                );
            }
            for x in [-0.7f32, 0.7] {
                m.cube(
                    Vec3::new(x, 3.9, gz + s * 0.06),
                    Vec3::new(0.14, 4.8, 0.12),
                    Quat::IDENTITY,
                    c.frame_dark,
                    IRON,
                );
            }
            m.cube(
                Vec3::new(0.0, 3.9, gz + s * 0.06),
                Vec3::new(4.0, 0.14, 0.12),
                Quat::IDENTITY,
                c.frame_dark,
                IRON,
            );
            m.cube(
                Vec3::new(0.0, 1.35, s * (zh + 0.1)),
                Vec3::new(4.6, 0.3, 0.7),
                Quat::IDENTITY,
                c.stone,
                STONE,
            );
            m.cube(
                Vec3::new(0.0, 6.55, s * (zh + 0.08)),
                Vec3::new(4.8, 0.5, 0.65),
                Quat::IDENTITY,
                c.stone * 0.9,
                STONE,
            );
            m.cube(
                Vec3::new(0.0, 6.65, s * (zh + 0.15)),
                Vec3::new(0.7, 0.8, 0.7),
                Quat::IDENTITY,
                c.stone,
                STONE,
            );
        } else {
            // A broken hole: jagged brick round its edge, the roof truss
            // showing inside.
            for _ in 0..9 {
                let x = if r.u() < 0.5 {
                    r.r(-2.9, -2.4)
                } else {
                    r.r(2.4, 2.9)
                };
                m.cube(
                    Vec3::new(x, r.r(0.4, 6.0), s * (zh - 0.25)),
                    Vec3::new(r.r(0.5, 1.0), r.r(0.35, 0.6), 0.55),
                    Quat::from_rotation_z(r.r(-0.4, 0.4)),
                    c.brick,
                    BRICK,
                );
            }
            for _ in 0..5 {
                m.cube(
                    Vec3::new(r.r(-2.4, 2.4), r.r(6.0, 6.5), s * (zh - 0.25)),
                    Vec3::new(r.r(0.6, 1.1), 0.4, 0.55),
                    Quat::from_rotation_z(r.r(-0.3, 0.3)),
                    c.brick,
                    BRICK,
                );
            }
            m.strut(
                Vec3::new(-w * 0.45, wh - 0.4, s * (zh - 1.0)),
                Vec3::new(w * 0.2, wh - 2.2, s * (zh - 2.5)),
                0.3,
                c.frame_dark,
                IRON,
            );
        }
        if hit {
            cracks(
                &mut m,
                &mut r,
                wall_c + n * 0.25,
                n,
                w,
                wh,
                if holed { 4 } else { 3 },
            );
        }
        // The sawtooth's gable: the brick triangle under the roof slope.
        let (x0, x1) = (-w * 0.5, w * 0.5);
        let z = s * (zh - 0.02);
        m.flat_tri(
            [
                Vec3::new(x0, wh, z),
                Vec3::new(x1, wh, z),
                Vec3::new(x1, wh + th, z),
            ],
            n,
            c.brick * 0.95,
            BRICK,
        );
    }
    // The roof slope: slate strips rising to +x (one missing when cracked;
    // the ones over the hole sagging when holed).
    let len = (w * w + th * th).sqrt();
    let ang = th.atan2(w);
    let strips = 4;
    let sw = (2.0 * zh + 0.6) / strips as f32;
    for k in 0..strips {
        let zc = -zh - 0.3 + sw * (k as f32 + 0.5);
        let on_side = zc * side > 0.0;
        if look == Look::Cracked && on_side && zc.abs() > zh * 0.4 {
            continue;
        }
        let sag = if look == Look::Holed && on_side {
            0.2
        } else {
            0.0
        };
        let rot = Quat::from_rotation_z(ang - sag);
        m.cube(
            Vec3::new(0.0, wh + th * 0.5 + 0.15 - sag * 2.0, zc),
            Vec3::new(len + 0.3, 0.3, sw - 0.06),
            rot,
            c.slate,
            STONE,
        );
    }
    // Iron ridge cap along the top of the slope.
    m.cube(
        Vec3::new(w * 0.5 - 0.1, wh + th + 0.15, 0.0),
        Vec3::new(0.35, 0.3, 2.0 * zh + 0.6),
        Quat::IDENTITY,
        c.frame_dark,
        IRON,
    );
    // The upright glazed face at +x, with its bars.
    m.cube(
        Vec3::new(w * 0.5 - 0.15, wh + th * 0.5, 0.0),
        Vec3::new(0.12, th - 0.2, 2.0 * zh - 0.2),
        Quat::IDENTITY,
        c.glass,
        GLASS,
    );
    let bars = 8;
    for k in 0..=bars {
        let z = -zh + 0.1 + (2.0 * zh - 0.2) * k as f32 / bars as f32;
        m.cube(
            Vec3::new(w * 0.5 - 0.08, wh + th * 0.5, z),
            Vec3::new(0.16, th, 0.18),
            Quat::IDENTITY,
            c.frame_dark,
            IRON,
        );
    }
    m.cube(
        Vec3::new(w * 0.5 - 0.08, wh + 0.1, 0.0),
        Vec3::new(0.3, 0.3, 2.0 * zh),
        Quat::IDENTITY,
        c.stone,
        STONE,
    );
    // The end walls.
    if ends & 1 != 0 {
        let x = -w * 0.5 + 0.25;
        brick_wall(
            &mut m,
            Vec3::new(x, 0.0, 0.0),
            Vec3::NEG_X,
            2.0 * zh,
            wh,
            0.5,
            &[[zh - 3.2, 0.0, zh + 3.2, 5.2]],
            c.brick,
        );
        m.cube(
            Vec3::new(x + 0.1, 2.6, 0.0),
            Vec3::new(0.2, 5.2, 6.4),
            Quat::IDENTITY,
            c.timber,
            STONE,
        );
        for z in [-1.6f32, 0.0, 1.6] {
            m.cube(
                Vec3::new(x - 0.05, 2.6, z),
                Vec3::new(0.12, 5.2, 0.16),
                Quat::IDENTITY,
                c.timber * 0.6,
                STONE,
            );
        }
        m.cube(
            Vec3::new(x - 0.1, 5.5, 0.0),
            Vec3::new(0.6, 0.6, 7.2),
            Quat::IDENTITY,
            c.stone,
            STONE,
        );
        m.cube(
            Vec3::new(x - 0.05, wh - 0.2, 0.0),
            Vec3::new(0.7, 0.45, 2.0 * zh + 0.2),
            Quat::IDENTITY,
            c.stone,
            STONE,
        );
        m.cube(
            Vec3::new(x - 0.05, 0.3, 0.0),
            Vec3::new(0.6, 0.6, 2.0 * zh + 0.2),
            Quat::IDENTITY,
            c.stone * 0.8,
            STONE,
        );
    }
    if ends & 2 != 0 {
        let x = w * 0.5 - 0.25;
        brick_wall(
            &mut m,
            Vec3::new(x, 0.0, 0.0),
            Vec3::X,
            2.0 * zh,
            wh,
            0.5,
            &[
                [zh - 5.0, 2.0, zh - 2.6, 5.6],
                [zh + 2.6, 2.0, zh + 5.0, 5.6],
            ],
            c.brick,
        );
        for z in [-3.8f32, 3.8] {
            m.cube(
                Vec3::new(x + 0.05, 3.8, z),
                Vec3::new(0.1, 3.6, 2.4),
                Quat::IDENTITY,
                c.glass,
                GLASS,
            );
        }
        m.cube(
            Vec3::new(x + 0.05, wh - 0.2, 0.0),
            Vec3::new(0.7, 0.45, 2.0 * zh + 0.2),
            Quat::IDENTITY,
            c.stone,
            STONE,
        );
        m.cube(
            Vec3::new(x + 0.05, 0.3, 0.0),
            Vec3::new(0.6, 0.6, 2.0 * zh + 0.2),
            Quat::IDENTITY,
            c.stone * 0.8,
            STONE,
        );
    }
    m
}

/// A bay of the mill once it has caved in: low broken walls, a heap of
/// brick, slates and broken roof glass, a girder or two sticking up.
pub fn hall_caved(seed: u32) -> Mb {
    use wclass::*;
    let c = works_colors();
    let mut m = Mb::new();
    let mut r = Rand::new(seed);
    let w = bay_width();
    let zh = HALL_HALF.y;
    for s in [1.0f32, -1.0] {
        let mut x = -w * 0.5;
        while x < w * 0.5 - 0.1 {
            let seg = r.r(0.8, 1.8).min(w * 0.5 - x);
            let h = r.r(0.6, 2.4);
            m.cube(
                Vec3::new(x + seg * 0.5, h * 0.5, s * (zh - 0.25)),
                Vec3::new(seg, h, 0.5),
                Quat::IDENTITY,
                c.brick,
                BRICK,
            );
            x += seg;
        }
    }
    m.blob(
        Vec3::ZERO,
        Vec3::new(w * 0.6, 1.9, zh * 0.85),
        seed,
        c.brick * 0.8,
        BRICK,
    );
    for _ in 0..10 {
        let rot = Quat::from_rotation_y(r.r(-0.5, 0.5))
            * Quat::from_rotation_z(r.r(-0.6, 0.6))
            * Quat::from_rotation_x(r.r(-0.5, 0.5));
        let glass = r.u() < 0.4;
        m.cube(
            Vec3::new(
                r.r(-w * 0.4, w * 0.4),
                r.r(1.0, 2.2),
                r.r(-zh * 0.8, zh * 0.8),
            ),
            Vec3::new(r.r(2.0, 3.5), 0.22, r.r(1.5, 3.0)),
            rot,
            if glass { c.glass } else { c.slate },
            if glass { GLASS } else { STONE },
        );
    }
    for _ in 0..8 {
        m.cube(
            Vec3::new(r.r(-w * 0.5, w * 0.5), r.r(0.3, 1.2), r.r(-zh, zh)),
            Vec3::splat(r.r(0.6, 1.2)),
            Quat::from_rotation_y(r.r(0.0, PI)) * Quat::from_rotation_x(r.r(-0.4, 0.4)),
            c.brick,
            BRICK,
        );
    }
    for _ in 0..2 {
        let a = Vec3::new(r.r(-w * 0.3, w * 0.3), 0.8, r.r(-zh * 0.6, zh * 0.6));
        m.strut(
            a,
            a + Vec3::new(r.r(-2.0, 2.0), r.r(2.5, 4.0), r.r(-2.0, 2.0)),
            0.3,
            c.frame_dark,
            IRON,
        );
    }
    m
}

/// The mill's brick chimney (origin at its foot, the tipping point): a
/// stone plinth, a tapering shaft with two pale bands, a flared cap.
pub fn chimney(look: crate::city::Look, seed: u32) -> Mb {
    use crate::city::Look;
    use wclass::*;
    let c = works_colors();
    let mut m = Mb::new();
    let mut r = Rand::new(seed);
    let h = CHIMNEY_H;
    m.bbox(
        Vec3::new(0.0, 1.2, 0.0),
        Vec3::new(3.6, 2.4, 3.6),
        Quat::IDENTITY,
        0.06,
        c.stone,
        STONE,
        Vec2::ONE,
    );
    let shaft = h - 3.6;
    m.bbox(
        Vec3::new(0.0, 2.4 + shaft * 0.5, 0.0),
        Vec3::new(2.9, shaft, 2.9),
        Quat::IDENTITY,
        0.05,
        c.brick,
        BRICK,
        Vec2::splat(0.72),
    );
    let width_at = |y: f32| 2.9 * (1.0 - 0.28 * ((y - 2.4) / shaft));
    for y in [h * 0.72, h * 0.8] {
        let wd = width_at(y) + 0.12;
        m.cube(
            Vec3::new(0.0, y, 0.0),
            Vec3::new(wd, 0.7, wd),
            Quat::IDENTITY,
            c.brick_light,
            BRICK,
        );
    }
    let top = 2.4 + shaft;
    let wt = width_at(top);
    m.bbox(
        Vec3::new(0.0, top + 0.5, 0.0),
        Vec3::new(wt + 0.8, 1.0, wt + 0.8),
        Quat::IDENTITY,
        0.08,
        c.stone,
        STONE,
        Vec2::splat(0.9),
    );
    m.cube(
        Vec3::new(0.0, top + 1.05, 0.0),
        Vec3::new(wt - 0.4, 0.12, wt - 0.4),
        Quat::IDENTITY,
        c.inside,
        INSIDE,
    );
    if look != Look::Intact {
        let face = Vec3::new(0.0, 0.0, width_at(10.0) * 0.5);
        cracks(
            &mut m,
            &mut r,
            Vec3::new(0.0, 6.0, 0.0) + face,
            Vec3::Z,
            2.0,
            10.0,
            if look == Look::Holed { 4 } else { 2 },
        );
    }
    if look == Look::Holed {
        for _ in 0..5 {
            let y = r.r(8.0, 12.0);
            m.cube(
                Vec3::new(r.r(-0.8, 0.8), y, width_at(y) * 0.5 + 0.15),
                Vec3::new(r.r(0.5, 0.9), 0.35, 0.5),
                Quat::from_rotation_z(r.r(-0.4, 0.4)),
                c.brick * 0.85,
                BRICK,
            );
        }
    }
    m
}

/// The chimney after tipping over toward -x: its plinth, the shaft broken
/// into lengths lying along the ground, brick heaped at the breaks.
pub fn chimney_fallen(seed: u32) -> Mb {
    use wclass::*;
    let c = works_colors();
    let mut m = Mb::new();
    let mut r = Rand::new(seed);
    m.bbox(
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(3.6, 2.0, 3.6),
        Quat::IDENTITY,
        0.06,
        c.stone,
        STONE,
        Vec2::ONE,
    );
    let pieces = 4;
    let len = (CHIMNEY_H - 3.0) / pieces as f32;
    for k in 0..pieces {
        let x = -2.4 - len * (k as f32 + 0.5) - k as f32 * 0.35;
        let wd = 2.8 * (1.0 - 0.25 * k as f32 / pieces as f32);
        let rot = Quat::from_rotation_y(r.r(-0.12, 0.12)) * Quat::from_rotation_x(r.r(-0.25, 0.25));
        m.cube(
            Vec3::new(x, wd * 0.5, r.r(-0.4, 0.4)),
            Vec3::new(len - 0.3, wd, wd),
            rot,
            c.brick,
            BRICK,
        );
        if k == pieces - 2 {
            m.cube(
                Vec3::new(x + len * 0.2, wd * 0.5, 0.0),
                Vec3::new(0.7, wd + 0.12, wd + 0.12),
                rot,
                c.brick_light,
                BRICK,
            );
        }
        m.blob(
            Vec3::new(x - len * 0.5, 0.2, r.r(-0.6, 0.6)),
            Vec3::new(1.6, 1.0, 2.0),
            r.pick(90) as u32,
            c.brick * 0.85,
            BRICK,
        );
    }
    let end = -2.4 - len * pieces as f32 - 1.2;
    m.bbox(
        Vec3::new(end, 0.9, 0.3),
        Vec3::new(1.0, 1.8, 2.8),
        Quat::from_rotation_y(0.2),
        0.08,
        c.stone,
        STONE,
        Vec2::ONE,
    );
    m
}

/// The way to the next old block: three glowing chevrons flat on the
/// street, pointing along local -z (a mech's forward), the nearest dimmest.
pub fn pointer() -> Mb {
    let mut m = Mb::new();
    for (i, z) in [0.0f32, -3.4, -6.8].into_iter().enumerate() {
        let col = Vec3::new(2.6, 1.9, 0.6) * (0.55 + 0.25 * i as f32);
        for s in [-1.0f32, 1.0] {
            let rot = Quat::from_rotation_y(s * 0.75);
            let c = Vec3::new(s * 1.05, 0.12, z + 0.95);
            m.bbox(
                c,
                Vec3::new(0.7, 0.18, 2.9),
                rot,
                0.06,
                col,
                class::GLOW,
                Vec2::ONE,
            );
        }
    }
    m
}

/// A chunk of brick and concrete for the old works' debris (unit size).
pub fn works_chunk() -> Mb {
    let c = works_colors();
    let mut m = Mb::new();
    m.bbox(
        Vec3::ZERO,
        Vec3::new(1.0, 0.55, 0.7),
        Quat::from_rotation_y(0.4),
        0.08,
        c.brick_debris,
        wclass::BRICK,
        Vec2::new(0.85, 0.9),
    );
    m.bbox(
        Vec3::new(-0.2, 0.3, 0.1),
        Vec3::new(0.6, 0.35, 0.5),
        Quat::from_rotation_z(0.5),
        0.06,
        c.concrete,
        wclass::CONCRETE,
        Vec2::ONE,
    );
    m
}

/// The distant skyline round the district: blocks of towers fading into
/// the dusk (already bright and new: the made-over city beyond).
pub fn skyline(seed: u32) -> Mb {
    let mut m = Mb::new();
    let mut r = Rand::new(seed);
    for i in 0..140 {
        let a = i as f32 / 140.0 * TAU + r.r(-0.02, 0.02);
        let d = r.r(240.0, 420.0);
        let half = r.r(8.0, 16.0);
        let h = r.r(20.0, 90.0) * if r.u() < 0.15 { 1.8 } else { 1.0 };
        let c = Vec3::new(a.cos() * d, h * 0.5, a.sin() * d);
        m.cube(
            c,
            Vec3::new(half * 2.0, h, half * 2.0),
            Quat::from_rotation_y(r.r(0.0, PI)),
            Vec3::splat(r.r(0.7, 1.0)),
            class::FACADE,
        );
    }
    m
}

// ---------------------------------------------------------------- props

/// The street props' colours (cars come in five toy colours, empty and
/// rounded: no one is ever inside).
pub fn car_colors() -> [Vec3; 5] {
    [
        lin(0.95, 0.30, 0.25),
        lin(0.25, 0.55, 0.95),
        lin(1.0, 0.82, 0.2),
        lin(0.3, 0.8, 0.45),
        lin(0.95, 0.95, 0.92),
    ]
}

pub fn car(col: Vec3) -> Mb {
    let mut m = Mb::new();
    m.bbox(
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(2.4, 1.2, 4.6),
        Quat::IDENTITY,
        0.45,
        col,
        class::PAINT,
        Vec2::ONE,
    );
    m.bbox(
        Vec3::new(0.0, 1.95, 0.3),
        Vec3::new(2.1, 1.0, 2.4),
        Quat::IDENTITY,
        0.4,
        col * 1.1,
        class::PAINT,
        Vec2::new(0.85, 0.8),
    );
    // Tinted glass band (dark, a toy's).
    m.bbox(
        Vec3::new(0.0, 1.95, 0.3),
        Vec3::new(2.15, 0.55, 2.2),
        Quat::IDENTITY,
        0.2,
        lin(0.08, 0.1, 0.14),
        class::METAL,
        Vec2::ONE,
    );
    for (x, z) in [(-1.15f32, -1.5f32), (1.15, -1.5), (-1.15, 1.5), (1.15, 1.5)] {
        m.cyl(
            Vec3::new(x - 0.25 * x.signum(), 0.55, z),
            Vec3::X * x.signum(),
            0.55,
            0.5,
            10,
            lin(0.06, 0.06, 0.07),
            class::DARK,
        );
    }
    m
}

pub fn lamp() -> Mb {
    let mut m = Mb::new();
    let grey = lin(0.25, 0.27, 0.3);
    m.cyl(Vec3::ZERO, Vec3::Y, 0.18, 6.5, 6, grey, class::METAL);
    m.cyl(
        Vec3::new(0.0, 6.4, 0.0),
        Vec3::new(0.0, 0.25, 1.0).normalize(),
        0.1,
        1.6,
        4,
        grey,
        class::METAL,
    );
    m.bbox(
        Vec3::new(0.0, 6.7, 1.6),
        Vec3::new(0.5, 0.25, 0.9),
        Quat::IDENTITY,
        0.08,
        Vec3::new(9.0, 6.0, 2.5),
        class::GLOW,
        Vec2::ONE,
    );
    m
}

pub fn tree() -> Mb {
    let mut m = Mb::new();
    m.cyl(
        Vec3::ZERO,
        Vec3::Y,
        0.3,
        3.0,
        6,
        lin(0.32, 0.22, 0.14),
        class::PLAIN,
    );
    for (i, (x, y, z, r)) in [
        (0.0f32, 4.2f32, 0.0f32, 1.9f32),
        (0.9, 3.5, 0.5, 1.3),
        (-0.8, 3.6, -0.4, 1.3),
        (0.1, 5.1, -0.2, 1.2),
    ]
    .into_iter()
    .enumerate()
    {
        m.blob(
            Vec3::new(x, y, z),
            Vec3::splat(r),
            40 + i as u32,
            lin(0.20, 0.42, 0.16) * (0.9 + 0.1 * i as f32),
            class::PLAIN,
        );
    }
    m
}

pub fn billboard() -> Mb {
    let mut m = Mb::new();
    let grey = lin(0.3, 0.3, 0.32);
    for x in [-2.2f32, 2.2] {
        m.cyl(
            Vec3::new(x, 0.0, 0.0),
            Vec3::Y,
            0.2,
            5.0,
            6,
            grey,
            class::METAL,
        );
    }
    m.bbox(
        Vec3::new(0.0, 6.2, 0.0),
        Vec3::new(6.4, 3.0, 0.3),
        Quat::IDENTITY,
        0.08,
        lin(0.98, 0.95, 0.88),
        class::PAINT,
        Vec2::ONE,
    );
    // A cheerful poster: a rising-new-building sign in bands of colour.
    for (i, c) in [
        lin(1.0, 0.45, 0.3),
        lin(1.0, 0.8, 0.25),
        lin(0.3, 0.7, 0.95),
    ]
    .into_iter()
    .enumerate()
    {
        m.bbox(
            Vec3::new(-1.8 + i as f32 * 1.8, 6.0 + i as f32 * 0.25, 0.18),
            Vec3::new(1.3, 1.6 + i as f32 * 0.5, 0.1),
            Quat::IDENTITY,
            0.05,
            c,
            class::PAINT,
            Vec2::ONE,
        );
    }
    m.bbox(
        Vec3::new(0.0, 7.85, 0.2),
        Vec3::new(6.0, 0.15, 0.1),
        Quat::IDENTITY,
        0.0,
        Vec3::new(6.0, 4.0, 1.5),
        class::GLOW,
        Vec2::ONE,
    );
    m
}

/// A dust puff (a camera-facing quad; the shader makes it soft).
pub fn puff_quad() -> Mesh3 {
    Mesh3::quad(1.0, 1.0)
}

/// The ground: one big plane (the shader paints streets and sidewalks).
pub fn ground() -> Mesh3 {
    let mut m = Mesh3::plane(1400.0, 1400.0);
    m.uv = m.pos.iter().map(|p| [p[0], p[2]]).collect();
    m
}

/// The sky dome (inside of a sphere).
pub fn sky() -> Mesh3 {
    Mesh3::sphere(1300.0, 24, 12)
}

/// Turns: snaps a hit side (0 +z, 1 +x, 2 -z, 3 -x) to the floor node's
/// yaw (the cracked/holed face is built on +z).
pub fn side_yaw(side: u8) -> f32 {
    side as f32 * FRAC_PI_2
}

// ---------------------------------------------------------------- shaders

/// The mechs: PBR by vertex class, procedural panel lines on the paint,
/// the reactor glow, and a Fresnel rim in the pilot's colour (param 0).
pub const MECH_WGSL: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    var s = dad_surface(f);
    let a = f.color.a;
    if (a < 0.25) {
        return vec4<f32>(f.color.rgb, 1.0);
    }
    var col = f.color.rgb;
    if (a > 0.9) {
        // Painted plates: panel seams every ~1.7 m, a little wear.
        let g = abs(fract(f.uv / 1.7 + 0.5) - 0.5);
        let seam = smoothstep(0.47, 0.495, max(g.x, g.y));
        let n = dad_noise3(f.world_position * 0.9 + vec3<f32>(f.uv, 0.0));
        col = col * (1.0 - 0.45 * seam) * (0.94 + 0.12 * n);
        s.roughness = 0.42 + 0.2 * n;
        s.metallic = 0.3;
    } else if (a > 0.7) {
        s.roughness = 0.3;
        s.metallic = 1.0;
    } else if (a > 0.55) {
        // Plain dielectric (trees, concrete chunks, posts).
        s.roughness = 0.85;
        s.metallic = 0.0;
    } else {
        s.roughness = 0.55;
        s.metallic = 0.7;
    }
    s.base_color = vec4<f32>(col, 1.0);
    var c = dad_lit(s, f);
    let rim = dad_param(0u);
    let ndv = clamp(dot(f.world_normal, f.view_dir), 0.0, 1.0);
    let up = clamp(f.world_normal.y * 0.5 + 0.6, 0.0, 1.0);
    c = vec4<f32>(c.rgb + rim.rgb * pow(1.0 - ndv, 3.0) * rim.a * up, c.a);
    return c;
}
"#;

/// The see-through fade for a building that stands between a camera and a
/// mech (or right round a camera): the faded copies of the buildings' and
/// old works' materials dissolve it in a fixed screen-space dither (4x4
/// ordered: steady while the camera is still), keeping the share in a
/// param. Only those copies have the `discard`, so every other building
/// draws as before. Main pass only: shadows are untouched.
const FADE_WGSL: &str = r#"
fn mc_fade(f: DadFragment, keep: f32) {
    var m = array<f32, 16>(0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0);
    let x = u32(f.frag_coord.x) % 4u;
    let y = u32(f.frag_coord.y) % 4u;
    if (keep < (m[y * 4u + x] + 0.5) / 16.0) {
        discard;
    }
}
"#;

/// How much of a faded building each fade level keeps (level 0: all of
/// it, the plain material); a fading building steps through them, and at
/// the last it is gone from the main pass (no dot pattern left over the
/// mech; its shadow stays).
pub const FADE_KEEP: [f32; 3] = [0.55, 0.22, 0.0];

/// The buildings' shader, plain or the faded copy (its share kept in
/// param 2's x).
pub fn building_wgsl(faded: bool) -> String {
    if faded {
        format!(
            "{FADE_WGSL}{}",
            BUILDING_WGSL.replace("//MC_FADE", "mc_fade(f, dad_param(2u).x);")
        )
    } else {
        BUILDING_WGSL.to_string()
    }
}

/// The old works' shader, plain or the faded copy (its share kept in
/// param 0's x).
pub fn works_wgsl(faded: bool) -> String {
    if faded {
        format!(
            "{FADE_WGSL}{}",
            WORKS_WGSL.replace("//MC_FADE", "mc_fade(f, dad_param(0u).x);")
        )
    } else {
        WORKS_WGSL.to_string()
    }
}

/// Buildings: walls with a window grid (old: dark glass, some boarded up;
/// new: warm lit windows), plain ledges and roofs, the dark inside. Old
/// (condemned) buildings are lit and then mostly desaturated toward a
/// cool grey, so they read as grey under the warm dusk light and the new
/// ones' colours stand out.
/// Params: 0 the wall colour and how much to desaturate; 1 (share lit,
/// share boarded, glow, seed).
const BUILDING_WGSL: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    //MC_FADE
    var s = dad_surface(f);
    let a = f.color.a;
    let wall = dad_param(0u).rgb;
    let p = dad_param(1u);
    var col = f.color.rgb * wall;
    var emit = vec3<f32>(0.0);
    s.roughness = 0.85;
    if (a < 0.4) {
        col = f.color.rgb;
        s.roughness = 1.0;
    } else if (a > 0.9) {
        let cell = vec2<f32>(f.uv.x / 3.2, f.uv.y / 4.0);
        let fc = fract(cell);
        let id = floor(cell);
        let win = step(0.18, fc.x) * step(fc.x, 0.82) * step(0.28, fc.y) * step(fc.y, 0.82);
        let h = dad_hash13(vec3<f32>(id, p.w + floor(f.world_position.x * 0.07) * 7.0 + floor(f.world_position.z * 0.07) * 13.0));
        let lit = step(1.0 - p.x, h);
        let boarded = step(h, p.y);
        let glass = mix(vec3<f32>(0.03, 0.035, 0.05), vec3<f32>(0.28, 0.18, 0.1), boarded);
        let warm = mix(vec3<f32>(1.0, 0.62, 0.3), vec3<f32>(0.55, 0.75, 1.0), step(0.85, fract(h * 7.3)));
        col = mix(col, glass, win);
        emit = warm * lit * win * (1.0 - boarded) * p.z * (0.6 + 0.4 * fract(h * 3.1));
        s.roughness = mix(0.85, mix(0.15, 0.9, boarded), win);
        // Weathering streaks under the windows.
        let streak = smoothstep(0.0, 0.28, fc.y) * step(0.25, fc.x) * step(fc.x, 0.75) * (1.0 - win);
        col = col * (1.0 - 0.12 * streak * (1.0 - p.x));
    }
    s.base_color = vec4<f32>(col, 1.0);
    s.emissive = emit;
    let c = dad_lit(s, f);
    let grey = dot(c.rgb, vec3<f32>(0.3, 0.55, 0.15)) * vec3<f32>(0.92, 0.96, 1.06);
    return vec4<f32>(mix(c.rgb, grey, dad_param(0u).w), c.a);
}
"#;

/// The ground: asphalt streets with lane markings and crossings, kerbs and
/// light sidewalks round each block (from the world position).
pub const GROUND_WGSL: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    var s = dad_surface(f);
    let pitch = 70.0;
    let half_street = 12.0;
    let q = f.world_position.xz + vec2<f32>(140.0, 140.0);
    let l = q - floor(q / pitch + 0.5) * pitch;
    let d = abs(l);
    let road_x = step(d.x, half_street);
    let road_z = step(d.y, half_street);
    let road = max(road_x, road_z);
    let n = dad_noise3(vec3<f32>(f.world_position.xz * 0.35, 0.0));
    var col = mix(vec3<f32>(0.42, 0.40, 0.40), vec3<f32>(0.06, 0.06, 0.07), road) * (0.9 + 0.2 * n);
    // Kerb: a light line where the road meets the sidewalk.
    let edge = min(abs(d.x - half_street), abs(d.y - half_street));
    col = mix(col, vec3<f32>(0.6, 0.58, 0.55), (1.0 - step(0.35, edge)) * step(min(d.x, d.y), half_street + 0.4));
    // Dashed centre lines and crossing stripes.
    let dash_z = road_x * (1.0 - road_z) * step(d.x, 0.18) * step(0.5, fract(f.world_position.z / 6.0));
    let dash_x = road_z * (1.0 - road_x) * step(d.y, 0.18) * step(0.5, fract(f.world_position.x / 6.0));
    let cross = road_x * road_z * step(half_street - 3.0, max(d.x, d.y)) * step(0.5, fract((f.world_position.x + f.world_position.z) / 1.6));
    col = mix(col, vec3<f32>(0.9, 0.75, 0.25), max(dash_z, dash_x));
    col = mix(col, vec3<f32>(0.8, 0.8, 0.78), cross * 0.8);
    // Outside the district: dark grass and water-front fading out.
    let outside = step(152.0, max(abs(f.world_position.x), abs(f.world_position.z)));
    col = mix(col, vec3<f32>(0.05, 0.08, 0.06), outside);
    s.base_color = vec4<f32>(col, 1.0);
    s.roughness = mix(0.9, 0.55, road);
    return dad_lit(s, f);
}
"#;

/// The dusk sky: a gradient from purple overhead to orange at the horizon,
/// a hot glow round the sun.
pub const SKY_WGSL: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let dir = normalize(f.world_position - dad_camera_position());
    let h = clamp(dir.y, -0.2, 1.0);
    let top = vec3<f32>(0.035, 0.035, 0.16);
    let mid = vec3<f32>(0.45, 0.13, 0.22);
    let low = vec3<f32>(1.25, 0.42, 0.14);
    var c = mix(low, mid, smoothstep(0.0, 0.18, h));
    c = mix(c, top, smoothstep(0.15, 0.7, h));
    let sun = dad_param(0u).xyz;
    let sd = max(dot(dir, sun), 0.0);
    c = c + vec3<f32>(2.2, 1.0, 0.35) * pow(sd, 18.0) * 0.8 + vec3<f32>(30.0, 14.0, 5.0) * smoothstep(0.9993, 0.9997, sd);
    c = c * (1.0 - smoothstep(0.0, -0.2, h) * 0.6);
    return vec4<f32>(c, 1.0);
}
"#;

/// The old works (the mill and its silo): weathered poured concrete (pour lines, rain streaks,
/// mottling), staggered brick with soot higher up, worn painted iron,
/// stone and slate, old small-paned glass, the dark inside (by the vertex
/// class: art::wclass). The fine patterns fade out where they'd shimmer.
const WORKS_WGSL: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    var s = dad_surface(f);
    let a = f.color.a;
    var col = f.color.rgb;
    let wp = f.world_position;
    // Pattern scales and their size on screen (taken before any branch:
    // derivatives want uniform control flow).
    let bu = f.uv / vec2<f32>(1.5, 0.75);
    let pu = f.uv / vec2<f32>(2.4, 2.0);
    let gu = f.uv / vec2<f32>(0.9, 0.9);
    let fb = max(fwidth(bu.x), fwidth(bu.y));
    let fp = max(fwidth(pu.x), fwidth(pu.y));
    let near_b = 1.0 - smoothstep(0.1, 0.3, fb);
    let near_p = 1.0 - smoothstep(0.1, 0.3, fp);
    let near_g = 1.0 - smoothstep(0.1, 0.3, max(fwidth(gu.x), fwidth(gu.y)));
    let n = dad_noise3(wp * 0.3);
    let n2 = dad_noise3(wp * 1.3 + vec3<f32>(7.0, 3.0, 1.0));
    //MC_FADE
    s.metallic = 0.0;
    s.roughness = 0.85;
    if (a > 0.95) {
        // Pour lines every 1.2 m, a joint every 3 m round, rain streaks
        // running down, a blotchy weathered tone.
        let g = abs(fract(pu * vec2<f32>(0.8, 1.67) + 0.5) - 0.5);
        let joint = smoothstep(0.45, 0.49, max(g.x, g.y)) * near_p;
        let streak = smoothstep(0.5, 0.95, dad_noise3(vec3<f32>(f.uv.x * 1.3, f.uv.y * 0.1, 3.0)));
        let blotch = smoothstep(0.25, 0.85, n * 0.7 + n2 * 0.5);
        col = col * (0.86 + 0.2 * blotch) * (1.0 - 0.25 * joint) * (1.0 - 0.2 * streak);
        s.roughness = 0.95;
    } else if (a > 0.85) {
        let row = floor(bu.y);
        let bx = bu.x + 0.5 * (row - 2.0 * floor(row * 0.5));
        let fc = vec2<f32>(fract(bx), fract(bu.y));
        let mortar = (1.0 - smoothstep(0.03, 0.09, fc.x) * smoothstep(0.05, 0.15, fc.y)) * near_b;
        let tone = dad_hash13(vec3<f32>(floor(bx), row, 4.0));
        col = col * (0.84 + 0.28 * mix(0.5, tone, near_b));
        col = mix(col, vec3<f32>(0.40, 0.36, 0.32), mortar * 0.7);
        let soot = smoothstep(4.0, 24.0, wp.y) * (0.6 + 0.4 * n);
        col = col * (1.0 - 0.3 * soot);
        s.roughness = 0.92;
    } else if (a > 0.7) {
        let chip = smoothstep(0.6, 0.85, n2);
        col = mix(col, vec3<f32>(0.20, 0.16, 0.13), chip * 0.45);
        s.metallic = 0.35;
        s.roughness = 0.5 + 0.3 * chip;
    } else if (a > 0.5) {
        col = col * (0.9 + 0.18 * n2);
        s.roughness = 0.9;
    } else if (a > 0.3) {
        let fc = fract(gu);
        let bar = (1.0 - step(0.08, fc.x) * step(0.08, fc.y)) * near_g;
        let h = dad_hash13(vec3<f32>(floor(gu), 9.0));
        let boarded = step(0.84, h) * near_g;
        col = mix(col * (0.55 + 0.6 * mix(0.5, h, near_g)), vec3<f32>(0.30, 0.20, 0.12), boarded);
        col = mix(col, vec3<f32>(0.10, 0.10, 0.11), bar);
        s.roughness = mix(0.15, 0.85, max(boarded, bar));
    } else {
        s.roughness = 1.0;
    }
    s.base_color = vec4<f32>(col, 1.0);
    return dad_lit(s, f);
}
"#;

/// Dust: a soft round puff, lit a little by the sun's colour.
pub const DUST_WGSL: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p = f.uv * 2.0 - 1.0;
    let r = length(p);
    let n = dad_noise3(vec3<f32>(f.uv * 3.0, f.world_position.x * 0.1 + f.world_position.y * 0.07));
    let a = clamp(1.0 - r - 0.25 * n, 0.0, 1.0);
    let base = dad_param(0u);
    let lit = base.rgb * (0.75 + 0.35 * f.uv.y * -1.0 + 0.35);
    return vec4<f32>(lit, a * a * base.a);
}
"#;

/// Sparkles: an additive glowing star (the rebuild's, the co-op push's).
pub const SPARK_WGSL: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p = abs(f.uv * 2.0 - 1.0);
    let star = max(1.0 - (p.x * 6.0 + p.y), 1.0 - (p.y * 6.0 + p.x));
    let core = max(0.0, 1.0 - length(p) * 1.6);
    let a = clamp(max(star, 0.0) + core, 0.0, 1.0);
    return vec4<f32>(dad_param(0u).rgb * a, 0.0);
}
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::Look;

    #[test]
    fn a_mech_fits_the_phone_budget() {
        let tris: usize = mech_parts(Vec3::X).iter().map(|m| m.tris()).sum();
        assert!(tris < 14_000, "{tris} triangles a mech");
        assert!(mech_parts(Vec3::X).iter().all(|m| m.tris() > 0));
    }

    #[test]
    fn floors_and_stand_ins_are_cheap() {
        for &h in &FOOTPRINTS {
            for look in [Look::Intact, Look::Cracked, Look::Holed] {
                let t = floor(h, look, true, 1).tris();
                assert!(t < 1_000, "floor {h} {look:?}: {t}");
            }
            assert!(whole(h, 10, 1).tris() < 800);
            assert!(rubble(h, 1).tris() < 1_200);
        }
    }

    #[test]
    fn the_old_works_fit_the_budget() {
        // The silo (stages, footing) and the mill (bays, chimney) each stay
        // near what the old six-floor block drew (~6k), and every piece has
        // something in it.
        let looks = [Look::Intact, Look::Cracked, Look::Holed];
        let stages: usize = (0..crate::city::SILO_STAGES)
            .map(|i| {
                looks
                    .iter()
                    .map(|&l| silo_stage(i, l, 1).tris())
                    .max()
                    .unwrap()
            })
            .sum();
        let silo = stages + silo_base().tris();
        assert!(silo < 9_000, "the silo: {silo} triangles");
        let bay = looks
            .iter()
            .flat_map(|&l| {
                [
                    hall_bay(l, 1, 1.0, 1).tris(),
                    hall_bay(l, 2, -1.0, 1).tris(),
                ]
            })
            .max()
            .unwrap();
        let hall = bay * HALL_BAYS + chimney(Look::Holed, 1).tris();
        assert!(hall < 9_000, "the mill: {hall} triangles");
        for m in [
            silo_remains(1),
            hall_caved(1),
            chimney_fallen(1),
            works_chunk(),
        ] {
            assert!(m.tris() > 0 && m.tris() < 2_000, "{}", m.tris());
        }
    }

    #[test]
    fn the_silo_stages_nest_inside_each_other_and_its_footing() {
        // Each stage, collar included, fits inside the one below (it slides
        // down into it); the bottom one fits inside its footing's ring; the
        // ladder stays within the silo's own footprint.
        for i in 1..crate::city::SILO_STAGES {
            assert!(stage_radius(i) + 0.2 < stage_radius(i - 1));
        }
        let reach = |m: &Mb| {
            m.m.pos
                .iter()
                .map(|p| Vec2::new(p[0], p[2]).length())
                .fold(0.0, f32::max)
        };
        for look in [Look::Intact, Look::Cracked, Look::Holed] {
            assert!(reach(&silo_stage(0, look, 1)) < SILO_R, "{look:?}");
        }
        let top = |m: &Mb| m.m.pos.iter().map(|p| p[1]).fold(0.0, f32::max);
        let tall = top(&silo_stage(crate::city::SILO_STAGES - 1, Look::Intact, 1))
            + FLOOR_H * (crate::city::SILO_STAGES - 1) as f32;
        assert!((tall - crate::city::SILO_H).abs() < 2.0, "{tall}");
    }

    #[test]
    fn the_chimney_stands_up_and_lies_along_the_hall() {
        let top = |m: &Mb| m.m.pos.iter().map(|p| p[1]).fold(0.0, f32::max);
        assert!((top(&chimney(Look::Intact, 1)) - CHIMNEY_H).abs() < 1.0);
        let fallen = chimney_fallen(1);
        let far = fallen.m.pos.iter().map(|p| p[0]).fold(0.0, f32::min);
        assert!(
            top(&fallen) < 3.5 && far < -CHIMNEY_H + 3.0,
            "lies along -x: {far}"
        );
        assert!(
            far > -(2.0 * HALL_HALF.x - crate::city::CHIMNEY_INSET),
            "and lands on the mill's lot"
        );
    }

    #[test]
    fn a_holed_floor_has_a_gap_in_its_front_wall() {
        // The middle of the +z face, (0, 2): covered by an outward-facing
        // wall triangle on an intact floor, open on a holed one.
        let covered = |m: &Mb| {
            m.m.idx.chunks(3).any(|t| {
                let p: Vec<Vec3> = t.iter().map(|&i| Vec3::from(m.m.pos[i as usize])).collect();
                let facade = t.iter().all(|&i| m.m.col[i as usize][3] == class::FACADE);
                let front = p.iter().all(|v| v.z > 7.9) && (p[1] - p[0]).cross(p[2] - p[0]).z > 0.0;
                let q = Vec2::new(0.0, 2.0);
                let s = |a: Vec3, b: Vec3| (b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x);
                let (d1, d2, d3) = (s(p[0], p[1]), s(p[1], p[2]), s(p[2], p[0]));
                facade
                    && front
                    && ((d1 >= 0.0 && d2 >= 0.0 && d3 >= 0.0)
                        || (d1 <= 0.0 && d2 <= 0.0 && d3 <= 0.0))
            })
        };
        assert!(covered(&floor(8.0, Look::Intact, false, 1)));
        assert!(covered(&floor(8.0, Look::Cracked, false, 1)));
        assert!(!covered(&floor(8.0, Look::Holed, false, 1)));
    }

    #[test]
    fn every_triangle_faces_out() {
        // A closed bevelled box: its triangles' winding agrees with the
        // normals (front faces drawn, back faces culled).
        let mut m = Mb::new();
        m.bbox(
            Vec3::ZERO,
            Vec3::new(2.0, 3.0, 1.0),
            Quat::from_rotation_y(0.4),
            0.2,
            Vec3::ONE,
            1.0,
            Vec2::new(0.8, 0.9),
        );
        for t in m.m.idx.chunks(3) {
            let p = |i: u32| Vec3::from(m.m.pos[i as usize]);
            let n = (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0]));
            let c = (p(t[0]) + p(t[1]) + p(t[2])) / 3.0;
            if n.length() > 1e-6 {
                assert!(n.dot(c) > -1e-3, "inward triangle at {c:?}");
            }
        }
    }
}
