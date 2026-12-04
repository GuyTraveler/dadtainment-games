//! The Cosy look's animals: original chubby kawaii friends, built once
//! from smooth shapes (no fur): a bean of a body with a flat base (head
//! and body in one, no legs or neck), stubby paws, the species' ears,
//! tail, wings or bill; dot eyes with one sparkle, pink blush, a tiny
//! mouth. Markings are painted per vertex (Pepper's ginger patch, Peanut's
//! caramel and cocoa patches, Biscuit's cream muzzle); faces are flat
//! shapes laid on the surface. The parts wear the pastel toon material
//! (assets/shaders/toon.wgsl) and a soft cocoa outline: each outlined part
//! gets an inverted hull (its copy pushed out along the normals, wound
//! inside out, unlit cocoa), so the outline follows the silhouette and
//! every ear and paw where it lies over the body.
//!
//! The designs follow the approved concept: Biscuit the honey puppy with
//! floppy ears and a blue polka-dot bandana; Pepper the cream kitten with
//! one ginger patch over her left ear (never a grey tabby); Clover the
//! cream lop bunny with long caramel ears; Peanut the wide cream guinea
//! pig with caramel and cocoa patches; Sunny the butter-yellow duckling
//! with a peach bill and a two-feather tuft.
//!
//! Built in the concept's units (its drawing's pixels, y up, z towards the
//! camera) and scaled by `K` into metres; the same rig as the Fluffy
//! animals (pets3d.rs), so the care and the reactions are the same.

use dadtainment_sdk::scene3d::{Quat, Vec3};
use dadtainment_sdk::{Color, Vec2};

use crate::mesh::Part;
use crate::pets3d::{BONES, Bone, Mat, Model, Species, Worn};
use crate::plans::At;

/// Metres per concept unit.
pub const K: f32 = 0.0021;
/// The outline's width (concept units; about the concept's stroke).
pub const OUTLINE: f32 = 2.3;

/// The soft cocoa outline.
pub fn outline_color() -> Color {
    hex(0x6E5450)
}
/// The eyes' dark.
fn ink() -> Color {
    hex(0x3B2B2A)
}
fn blush() -> Color {
    hex(0xFF9FB2)
}

pub fn hex(h: u32) -> Color {
    Color::srgb(
        ((h >> 16) & 255) as f32 / 255.0,
        ((h >> 8) & 255) as f32 / 255.0,
        (h & 255) as f32 / 255.0,
    )
}

fn lin(c: Color) -> [f32; 4] {
    let mut l = c.to_linear_array();
    l[3] = 1.0;
    l
}

fn mixc(a: Color, b: Color, t: f32) -> Color {
    dadtainment_sdk::mix(a, b, t.clamp(0.0, 1.0))
}

fn sstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Inside an ellipse (0 out, 1 in), with a soft edge (wider than a
/// triangle, so it reads as a soft patch, never a stair).
fn inside(p: Vec2, c: Vec2, r: Vec2) -> f32 {
    let e = ((p - c) / r).length();
    sstep(1.14, 0.86, e)
}

// ---- the materials ------------------------------------------------------------------

/// The soft key (towards it): up, to the left, in front, like the
/// concept's highlight.
pub const KEY: [f32; 3] = [-0.48, 0.72, 0.62];

/// The toon shader's params (assets/shaders/toon.wgsl), with the
/// highlight's strength.
pub fn toon_params(highlight: f32) -> [[f32; 4]; 4] {
    [
        [1.0, 1.0, 1.0, 0.0],
        [KEY[0], KEY[1], KEY[2], highlight],
        // The concept's rosy shade (#9A6878) at the edges.
        [0.32, 0.14, 0.19, 0.32],
        [0.14, 1.0, 0.5, 0.98],
    ]
}

/// The pastel toon material the animals wear.
pub fn toon_material(ctx: &mut dadtainment_sdk::Ctx) -> dadtainment_sdk::scene3d::MaterialId {
    toon_material_with(ctx, 0.5)
}

pub fn toon_material_with(
    ctx: &mut dadtainment_sdk::Ctx,
    highlight: f32,
) -> dadtainment_sdk::scene3d::MaterialId {
    use dadtainment_sdk::scene3d::{ShaderMat, ShaderSrc};
    let params = toon_params(highlight);
    ctx.shader_material(&ShaderMat {
        fog: false,
        params: &params,
        ..ShaderMat::new(ShaderSrc::Asset("shaders/toon.wgsl"))
    })
}

/// Flat, unlit vertex colour: eyes, drawn lines, the outlines' hulls.
pub fn flat_material(ctx: &mut dadtainment_sdk::Ctx) -> dadtainment_sdk::scene3d::MaterialId {
    ctx.material3d(&dadtainment_sdk::scene3d::Pbr {
        unlit: true,
        fog: false,
        ..Default::default()
    })
}

// ---- surfaces a face can be laid on ---------------------------------------------

/// A surface seen from the front: the point and normal over (x, y).
pub trait Front {
    fn front(&self, x: f32, y: f32) -> (Vec3, Vec3);
}

/// A bean: a body of revolution (elliptical across, `depth` deep for its
/// width) whose side is the cubic curve `side` (radius, height) from the
/// base's edge up to the top, the base gently rounded underneath.
#[derive(Clone, Copy, Debug)]
pub struct Bean {
    pub side: [Vec2; 4],
    pub depth: f32,
}

fn bez(p: &[Vec2; 4], t: f32) -> Vec2 {
    let u = 1.0 - t;
    p[0] * (u * u * u) + p[1] * (3.0 * u * u * t) + p[2] * (3.0 * u * t * t) + p[3] * (t * t * t)
}

fn bez_d(p: &[Vec2; 4], t: f32) -> Vec2 {
    let u = 1.0 - t;
    (p[1] - p[0]) * (3.0 * u * u) + (p[2] - p[1]) * (6.0 * u * t) + (p[3] - p[2]) * (3.0 * t * t)
}

impl Bean {
    /// The concept's dome: a flat base `base` wide (half), swelling to
    /// `wide` and rounding over to the top at `tall`.
    pub fn dome(base: f32, wide: f32, tall: f32, depth: f32) -> Bean {
        // The concept's curve: from (70, 0) out through (100, 26) and
        // (92, 142) to the top (0, 142), scaled.
        let s = wide / 97.0;
        Bean {
            side: [
                Vec2::new(base, 0.0),
                Vec2::new(base + 30.0 * s, 26.0 * tall / 142.0),
                Vec2::new(92.0 * s, tall),
                Vec2::new(0.0, tall),
            ],
            depth,
        }
    }

    /// The outline from the base's middle to the top: (radius, height).
    pub fn profile(&self) -> Vec<Vec2> {
        let mut out = Vec::new();
        let r0 = self.side[0].x;
        // Underneath: a gentle round (the concept's belly line).
        let sag = 3.0;
        let under = crate::mesh::lod(6, 3);
        for i in 0..under {
            let r = r0 * 0.88 * i as f32 / under as f32;
            out.push(Vec2::new(r, -sag * (1.0 - (r / r0).powi(2))));
        }
        // The base's rounded edge: a little curve into the side.
        let a = Vec2::new(r0 * 0.88, -sag * (1.0 - 0.88f32.powi(2)));
        let ctrl = self.side[0];
        let b = bez(&self.side, 0.07);
        let edge = crate::mesh::lod(6, 3);
        for i in 0..edge {
            let t = i as f32 / edge as f32;
            let u = 1.0 - t;
            out.push(a * (u * u) + ctrl * (2.0 * u * t) + b * (t * t));
        }
        let up = crate::mesh::lod(36, 10);
        for i in 0..=up {
            let t = 0.07 + 0.93 * i as f32 / up as f32;
            out.push(bez(&self.side, t));
        }
        out
    }

    /// The side's parameter at height y (the side climbs all the way).
    fn t_at(&self, y: f32) -> f32 {
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        for _ in 0..40 {
            let m = (lo + hi) * 0.5;
            if bez(&self.side, m).y < y {
                lo = m;
            } else {
                hi = m;
            }
        }
        (lo + hi) * 0.5
    }

    /// The radius across at height y.
    #[cfg(test)]
    pub fn radius(&self, y: f32) -> f32 {
        bez(&self.side, self.t_at(y.clamp(0.0, self.side[3].y))).x
    }

    pub fn tall(&self) -> f32 {
        self.side[3].y
    }

    /// The body as a mesh (`seg` round), painted by `paint(point, normal)`.
    pub fn part(&self, seg: u32, paint: impl Fn(Vec3, Vec3) -> Color) -> Part {
        let seg = crate::mesh::lod(seg, 16);
        let prof = self.profile();
        let n = prof.len();
        // Normals of the outline: from its neighbours (smooth, so the hull
        // stays closed over the base's edge).
        let n2: Vec<Vec2> = (0..n)
            .map(|i| {
                let a = prof[i.saturating_sub(1)];
                let b = prof[(i + 1).min(n - 1)];
                let d = b - a;
                Vec2::new(d.y, -d.x).normalize_or(Vec2::Y)
            })
            .collect();
        let mut p = Part::new();
        for (j, (q, nn)) in prof.iter().zip(&n2).enumerate() {
            let nn = if j == 0 {
                Vec2::new(0.0, -1.0)
            } else if j == n - 1 {
                Vec2::Y
            } else {
                *nn
            };
            for i in 0..=seg {
                let ph = i as f32 / seg as f32 * std::f32::consts::TAU;
                let (c, s) = (ph.cos(), ph.sin());
                let pos = Vec3::new(q.x * c, q.y, q.x * s * self.depth);
                let nrm = Vec3::new(nn.x * c, nn.y, nn.x * s / self.depth).normalize_or_zero();
                p.m.pos.push(pos.to_array());
                p.m.nrm.push(nrm.to_array());
                p.m.uv.push([i as f32 / seg as f32, j as f32 / n as f32]);
                p.m.uv1.push([0.0, 0.0]);
                p.m.col.push(lin(paint(pos, nrm)));
            }
        }
        let row = seg + 1;
        for j in 0..n as u32 - 1 {
            for i in 0..seg {
                let a = j * row + i;
                p.m.idx
                    .extend([a, a + row, a + 1, a + 1, a + row, a + row + 1]);
            }
        }
        p
    }
}

impl Front for Bean {
    fn front(&self, x: f32, y: f32) -> (Vec3, Vec3) {
        let y = y.clamp(0.5, self.tall() - 0.5);
        let t = self.t_at(y);
        let q = bez(&self.side, t);
        let d = bez_d(&self.side, t);
        let n2 = Vec2::new(d.y, -d.x).normalize_or(Vec2::Y);
        let c = (x / q.x.max(1e-3)).clamp(-0.999, 0.999);
        let s = (1.0 - c * c).sqrt();
        let pos = Vec3::new(x, q.y, q.x * s * self.depth);
        let nrm = Vec3::new(n2.x * c, n2.y, n2.x * s / self.depth).normalize_or(Vec3::Z);
        (pos, nrm)
    }
}

/// An ellipsoid's front.
#[derive(Clone, Copy, Debug)]
pub struct Ell {
    pub c: Vec3,
    pub r: Vec3,
}

impl Front for Ell {
    fn front(&self, x: f32, y: f32) -> (Vec3, Vec3) {
        let dx = (x - self.c.x) / self.r.x;
        let dy = (y - self.c.y) / self.r.y;
        let dz = (1.0 - dx * dx - dy * dy).max(0.0).sqrt();
        let pos = self.c + Vec3::new(dx, dy, dz) * self.r;
        let nrm = (Vec3::new(dx, dy, dz) / self.r).normalize_or(Vec3::Z);
        (pos, nrm)
    }
}

// ---- building ---------------------------------------------------------------------

/// The inverted hull of a part: pushed out `w` along its normals, wound
/// inside out (so only its far side draws, round the silhouette), in `c`.
pub fn hull(p: &Part, w: f32, c: Color) -> Part {
    let mut h = p.clone();
    for (q, n) in h.m.pos.iter_mut().zip(&p.m.nrm) {
        *q = (Vec3::from(*q) + Vec3::from(*n) * w).to_array();
    }
    let col = lin(c);
    for k in h.m.col.iter_mut() {
        *k = col;
    }
    for t in h.m.idx.chunks_exact_mut(3) {
        t.swap(1, 2);
    }
    h
}

fn one(c: Color) -> impl Fn(Vec3, Vec3) -> [f32; 4] {
    let l = lin(c);
    move |_, _| l
}

/// Builds an animal in concept units; `done` scales it into a `Model`.
struct C {
    pivot: [Vec3; BONES],
    pieces: Vec<(Bone, Mat, Part)>,
    spots: Vec<(At, Vec3)>,
    worn: Vec<(Worn, Bone, Mat, Part)>,
}

impl C {
    fn new() -> C {
        C {
            pivot: [Vec3::ZERO; BONES],
            pieces: Vec::new(),
            spots: Vec::new(),
            worn: Vec::new(),
        }
    }

    fn bone(&mut self, b: Bone, at: Vec3) {
        self.pivot[b as usize] = at;
    }

    fn spot(&mut self, a: At, p: Vec3) {
        self.spots.push((a, p));
    }

    /// Adds a part (built in concept units, model space) to a bone.
    fn add(&mut self, b: Bone, m: Mat, part: Part) {
        let o = self.pivot[b as usize];
        let mut part = part;
        for q in part.m.pos.iter_mut() {
            *q = (Vec3::from(*q) - o).to_array();
        }
        match self
            .pieces
            .iter_mut()
            .find(|(pb, pm, _)| *pb == b && *pm == m)
        {
            Some((_, _, p)) => p.add(&part),
            None => self.pieces.push((b, m, part)),
        }
    }

    fn ell(&mut self, b: Bone, m: Mat, c: Vec3, r: Vec3, rot: Quat, col: Color) {
        let mut p = Part::new();
        let seg = (r.max_element() * 1.1).clamp(12.0, 32.0) as u32;
        p.ellipsoid(c, r, rot, seg, (seg / 2 + 2).max(8), one(col));
        self.add(b, m, p);
    }

    /// A tube along a path, `radius(t)` thick, squashed flat by `flat`
    /// (across z, about its middle) for ears, wings and tails.
    fn tube(
        &mut self,
        b: Bone,
        m: Mat,
        path: &[Vec3],
        radius: impl Fn(f32) -> f32,
        flat: f32,
        paint: impl Fn(f32) -> Color,
    ) {
        let mut p = Part::new();
        p.tube(path, 14, 5, radius, |t, _| lin(paint(t)));
        if flat != 1.0 {
            let mid = path.iter().copied().sum::<Vec3>() / path.len() as f32;
            p.squash(mid, Vec3::new(1.0, 1.0, flat));
        }
        self.add(b, m, p);
    }

    /// A flat shape laid on a surface at (x, y): an ellipse `r` across,
    /// `thick` deep, lifted `lift` off it.
    #[allow(clippy::too_many_arguments)]
    fn flat_on(
        &mut self,
        s: &impl Front,
        b: Bone,
        m: Mat,
        x: f32,
        y: f32,
        r: Vec2,
        thick: f32,
        lift: f32,
        col: Color,
    ) -> Vec3 {
        let (p, n) = s.front(x, y);
        let rot = Quat::from_rotation_arc(Vec3::Z, n);
        let c = p + n * lift;
        self.ell(b, m, c, Vec3::new(r.x, r.y, thick), rot, col);
        c
    }

    /// A drawn line on a surface (a mouth, a whisker, toes), `w` wide.
    fn line_on(&mut self, s: &impl Front, b: Bone, pts: &[Vec2], w: f32, col: Color) {
        let path: Vec<Vec3> = pts
            .iter()
            .map(|q| {
                let (p, n) = s.front(q.x, q.y);
                p + n * (w * 0.3)
            })
            .collect();
        let mut p = Part::new();
        p.tube(&path, 8, 5, |_| w * 0.5, |_, _| lin(col));
        self.add(b, Mat::Ink, p);
    }

    /// Two dot eyes with one sparkle each (on the eye bones), at height y,
    /// `dx` either side.
    fn eyes(&mut self, s: &impl Front, y: f32, dx: f32) {
        for sx in [-1.0f32, 1.0] {
            let e = if sx < 0.0 { Bone::EyeL } else { Bone::EyeR };
            let (p, n) = s.front(sx * dx, y);
            self.bone(e, p);
            let rot = Quat::from_rotation_arc(Vec3::Z, n);
            self.ell(
                e,
                Mat::Ink,
                p + n * 0.6,
                Vec3::new(5.6, 6.6, 2.2),
                rot,
                ink(),
            );
            // The sparkle: up and to the right on both (one light).
            let off = rot * Vec3::new(1.8, 2.4, 0.0);
            self.ell(
                e,
                Mat::Ink,
                p + off + n * 2.2,
                Vec3::new(1.9, 1.9, 0.8),
                rot,
                Color::WHITE,
            );
        }
    }

    /// Pink blush on both cheeks, over the body's colour there.
    fn blush(&mut self, s: &impl Front, y: f32, dx: f32, under: Color) {
        let c = mixc(under, blush(), 0.55);
        for sx in [-1.0f32, 1.0] {
            self.flat_on(
                s,
                Bone::Head,
                Mat::Soft,
                sx * dx,
                y,
                Vec2::new(11.0, 6.0),
                1.0,
                0.5,
                c,
            );
        }
    }

    /// A stubby front paw: a round foot sitting on the floor in front of
    /// the body, with two little toe lines.
    fn foot(&mut self, body: &Bean, sx: f32, x: f32, r: Vec3, col: Color, toes: bool) -> Vec3 {
        let b = if sx < 0.0 { Bone::PawL } else { Bone::PawR };
        let y = r.y - 1.5;
        // Out in front of the belly's bulge (its widest is low down), so
        // the paws show as in the concept.
        let z = body.front(sx * x, body.tall() * 0.3).0.z - r.z * 0.25;
        let c = Vec3::new(sx * x, y, z);
        self.bone(b, c - Vec3::new(0.0, 0.0, r.z * 0.6));
        self.ell(b, Mat::Toon, c, r, Quat::IDENTITY, col);
        if toes {
            let f = Ell { c, r };
            for tx in [-4.0f32, 4.0] {
                let px = sx * x + tx;
                self.line_on(
                    &f,
                    b,
                    &[Vec2::new(px, y + 6.5), Vec2::new(px, y + 1.0)],
                    2.2,
                    outline_color(),
                );
            }
        }
        c
    }

    /// A worn bandana for this body: a soft triangle under the chin (top
    /// edge at `top`, half `half` wide, tip at `tip`), polka-dotted, with
    /// a drawn edge, lifted `lift` off the body.
    #[allow(clippy::too_many_arguments)]
    fn bandana(
        &self,
        body: &Bean,
        top: f32,
        half: f32,
        tip: f32,
        lift: f32,
        cloth: Color,
        dots: Color,
    ) -> Vec<(Mat, Part)> {
        let at = |u: f32, v: f32| -> Vec2 {
            // u -1..1 across, v 0 (top edge) .. 1 (the tip).
            let ytop = top - 7.0 * (1.0 - u * u);
            let w = half * (1.0 - v).powf(0.85);
            Vec2::new(u * w, ytop + (tip - ytop) * v)
        };
        let (nu, nv) = (24u32, 12u32);
        let mut cloth_p = Part::new();
        let col = lin(cloth);
        for j in 0..=nv {
            for i in 0..=nu {
                let q = at(-1.0 + 2.0 * i as f32 / nu as f32, j as f32 / nv as f32);
                let (p, n) = body.front(q.x, q.y);
                cloth_p.m.pos.push((p + n * lift).to_array());
                cloth_p.m.nrm.push(n.to_array());
                cloth_p.m.uv.push([0.0, 0.0]);
                cloth_p.m.uv1.push([0.0, 0.0]);
                cloth_p.m.col.push(col);
            }
        }
        let row = nu + 1;
        for j in 0..nv {
            for i in 0..nu {
                let a = j * row + i;
                // Facing out (towards the camera: u runs right, v down).
                cloth_p
                    .m
                    .idx
                    .extend([a, a + row, a + 1, a + 1, a + row, a + row + 1]);
            }
        }
        // Its edge: a drawn line all round.
        let mut edge: Vec<Vec2> = (0..=nu)
            .map(|i| at(-1.0 + 2.0 * i as f32 / nu as f32, 0.0))
            .collect();
        edge.extend((1..=nv).map(|j| at(1.0, j as f32 / nv as f32)));
        edge.extend((0..nv).rev().map(|j| at(-1.0, j as f32 / nv as f32)));
        let path: Vec<Vec3> = edge
            .iter()
            .map(|q| {
                let (p, n) = body.front(q.x, q.y);
                p + n * (lift + 0.3)
            })
            .collect();
        let mut line = Part::new();
        line.tube(&path, 8, 2, |_| 1.2, |_, _| lin(outline_color()));
        let mut spots = Part::new();
        for (u, v) in [
            (-0.55f32, 0.25f32),
            (0.0, 0.18),
            (0.55, 0.25),
            (-0.25, 0.55),
            (0.25, 0.55),
            (0.0, 0.82),
        ] {
            let q = at(u, v);
            let (p, n) = body.front(q.x, q.y);
            spots.ellipsoid(
                p + n * (lift + 0.4),
                Vec3::new(2.4, 2.4, 0.6),
                Quat::from_rotation_arc(Vec3::Z, n),
                12,
                8,
                one(dots),
            );
        }
        vec![(Mat::Soft, cloth_p), (Mat::Ink, line), (Mat::Soft, spots)]
    }

    fn worn_bandana(&mut self, body: &Bean, top: f32, half: f32, tip: f32) {
        for (m, p) in self.bandana(body, top, half, tip, 2.4, hex(0xFFB3C6), Color::WHITE) {
            self.worn.push((Worn::Bandana, Bone::Body, m, p));
        }
    }

    /// A bandage wrapped round the left paw: a soft white band.
    fn worn_bandage(&mut self, foot: Vec3, r: Vec3) {
        let mut ring = Part::new();
        let pts: Vec<Vec3> = (0..=28)
            .map(|i| {
                let a = i as f32 / 28.0 * std::f32::consts::TAU;
                foot + Vec3::new(a.cos() * (r.x + 0.5), 1.5, a.sin() * (r.z + 0.5))
            })
            .collect();
        ring.tube(&pts, 10, 1, |_| 4.2, |_, _| lin(hex(0xFFFDF8)));
        let o = self.pivot[Bone::PawL as usize];
        for q in ring.m.pos.iter_mut() {
            *q = (Vec3::from(*q) - o).to_array();
        }
        self.worn.push((Worn::Bandage, Bone::PawL, Mat::Toon, ring));
    }

    /// Into metres: every part scaled by `K`, the outlined parts given
    /// their hulls.
    fn done(self) -> Model {
        let w = OUTLINE;
        let scale = |p: &mut Part| {
            for q in p.m.pos.iter_mut() {
                *q = (Vec3::from(*q) * K).to_array();
            }
        };
        let mut pieces = Vec::new();
        for (b, m, p) in self.pieces {
            if m == Mat::Toon {
                let mut h = hull(&p, w, outline_color());
                scale(&mut h);
                pieces.push((b, Mat::Hull, h));
            }
            let mut p = p;
            scale(&mut p);
            pieces.push((b, m, p));
        }
        let mut worn = Vec::new();
        for (k, b, m, p) in self.worn {
            if m == Mat::Toon {
                let mut h = hull(&p, w * 0.8, outline_color());
                scale(&mut h);
                worn.push((k, b, Mat::Hull, h));
            }
            let mut p = p;
            scale(&mut p);
            worn.push((k, b, m, p));
        }
        let pivot = self.pivot.map(|p| p * K);
        let spots = self.spots.into_iter().map(|(a, p)| (a, p * K)).collect();
        Model {
            pivot,
            pieces,
            spots,
            worn,
        }
    }
}

/// The front's point at (x, y) a little out from the body (care spots).
fn on(b: &Bean, x: f32, y: f32) -> Vec3 {
    let (p, n) = b.front(x, y);
    p + n * 4.0
}

pub fn build(sp: Species) -> Model {
    match sp {
        Species::Puppy => puppy(),
        Species::Kitten => kitten(),
        Species::Bunny => bunny(),
        Species::GuineaPig => guinea_pig(),
        Species::Duckling => duckling(),
    }
}

/// The spots every animal shares, from its face's layout.
#[allow(clippy::too_many_arguments)]
fn spots(
    c: &mut C,
    body: &Bean,
    eye_y: f32,
    eye_dx: f32,
    mouth_y: f32,
    ear: Vec3,
    foot: Vec3,
    foot_r: Vec3,
) {
    c.spot(At::Heart, on(body, -24.0, mouth_y * 0.55));
    c.spot(At::Lungs, on(body, 28.0, mouth_y * 0.75));
    c.spot(At::Paw, foot + Vec3::new(0.0, 0.0, foot_r.z));
    c.spot(At::Mouth, on(body, 0.0, mouth_y - 4.0));
    c.spot(At::Ear, ear);
    c.spot(At::Eye, on(body, -eye_dx, eye_y));
    c.spot(At::Head, on(body, 0.0, body.tall() - 18.0));
    c.spot(At::Back, on(body, 44.0, body.tall() * 0.7));
    c.spot(At::Tummy, on(body, 0.0, 26.0));
    c.spot(At::Neck, on(body, 0.0, mouth_y - 22.0));
}

/// Biscuit: a honey-gold puppy, floppy caramel ears, a cream muzzle, a
/// dark button nose, a tongue just showing, a blue polka-dot bandana.
fn puppy() -> Model {
    let mut c = C::new();
    let fur = hex(0xF8CF95);
    let ear = hex(0xE8A86C);
    let cream = hex(0xFFF1DC);
    let body = Bean::dome(70.0, 97.0, 142.0, 0.86);
    c.bone(Bone::Body, Vec3::ZERO);
    c.bone(Bone::Head, Vec3::new(0.0, 80.0, 0.0));
    c.bone(Bone::Tail, Vec3::new(58.0, 40.0, -40.0));
    c.bone(Bone::Tongue, Vec3::new(0.0, 60.0, 0.0));
    let b = body;
    c.add(
        Bone::Body,
        Mat::Toon,
        body.part(80, |p, _| {
            let q = Vec2::new(p.x, p.y);
            let front = sstep(0.0, 20.0, p.z);
            let muzzle = inside(q, Vec2::new(0.0, 64.0), Vec2::new(30.0, 19.0)) * front;
            let chest = inside(q, Vec2::new(0.0, 6.0), Vec2::new(44.0, 26.0)) * front;
            mixc(fur, cream, muzzle.max(chest))
        }),
    );
    // The tail, curling up behind on the right.
    c.tube(
        Bone::Tail,
        Mat::Toon,
        &[
            Vec3::new(58.0, 40.0, -40.0),
            Vec3::new(86.0, 52.0, -38.0),
            Vec3::new(98.0, 76.0, -34.0),
            Vec3::new(93.0, 94.0, -30.0),
        ],
        |t| 9.0 - 3.0 * t,
        1.0,
        |_| ear,
    );
    // Floppy ears from the top, hanging beside the cheeks.
    for sx in [-1.0f32, 1.0] {
        let e = if sx < 0.0 { Bone::EarL } else { Bone::EarR };
        let root = Vec3::new(sx * 50.0, 128.0, 14.0);
        c.bone(e, root);
        let path = [
            root,
            Vec3::new(sx * 80.0, 124.0, 20.0),
            Vec3::new(sx * 98.0, 96.0, 22.0),
            Vec3::new(sx * 92.0, 66.0, 22.0),
        ];
        c.tube(
            e,
            Mat::Toon,
            &path,
            |t| 9.0 + 12.0 * (t * 2.6).min(1.0) * (1.0 - 0.3 * t),
            0.42,
            |_| ear,
        );
    }
    let (p, n) = b.front(0.0, 72.0);
    // The bandana (Biscuit's own, blue with white dots).
    for (m, part) in c.bandana(&b, 42.0, 50.0, 6.0, 1.2, hex(0xA9D9F2), Color::WHITE) {
        c.add(Bone::Body, m, part);
    }
    c.eyes(&b, 86.0, 34.0);
    c.blush(&b, 66.0, 56.0, fur);
    // A dark button nose with a glint, the "w" mouth, the tongue.
    let rot = Quat::from_rotation_arc(Vec3::Z, n);
    c.ell(
        Bone::Head,
        Mat::Ink,
        p + n * 1.5,
        Vec3::new(7.5, 5.2, 3.5),
        rot,
        hex(0x4A3431),
    );
    c.ell(
        Bone::Head,
        Mat::Ink,
        p + n * 4.6 + rot * Vec3::new(2.0, 1.8, 0.0),
        Vec3::new(1.7, 1.2, 0.5),
        rot,
        hex(0xC9B4AE),
    );
    c.line_on(
        &b,
        Bone::Head,
        &[
            Vec2::new(-8.0, 63.0),
            Vec2::new(-4.0, 60.0),
            Vec2::new(0.0, 62.5),
            Vec2::new(4.0, 60.0),
            Vec2::new(8.0, 63.0),
        ],
        2.0,
        outline_color(),
    );
    let (tp, tn) = b.front(0.0, 57.0);
    c.ell(
        Bone::Tongue,
        Mat::Soft,
        tp + tn * 0.8,
        Vec3::new(3.4, 4.0, 1.4),
        Quat::from_rotation_arc(Vec3::Z, tn),
        hex(0xFF9FAE),
    );
    let fr = Vec3::new(19.0, 11.0, 15.0);
    let foot = c.foot(&b, -1.0, 30.0, fr, fur, true);
    c.foot(&b, 1.0, 30.0, fr, fur, true);
    c.worn_bandage(foot, fr);
    c.worn_bandana(&b, 46.0, 54.0, 4.0);
    spots(
        &mut c,
        &b,
        86.0,
        34.0,
        63.0,
        Vec3::new(-80.0, 96.0, 30.0),
        foot,
        fr,
    );
    c.done()
}

/// Pepper: a cream kitten with one ginger patch over her left ear (and a
/// ginger left ear and tail tip), pink inner ears, a little pink nose,
/// whiskers drawn on her cheeks.
fn kitten() -> Model {
    let mut c = C::new();
    let fur = hex(0xFFF7EE);
    let ginger = hex(0xF5B98C);
    let pink = hex(0xFFC9CF);
    let body = Bean::dome(70.0, 97.0, 142.0, 0.86);
    let b = body;
    c.bone(Bone::Body, Vec3::ZERO);
    c.bone(Bone::Head, Vec3::new(0.0, 80.0, 0.0));
    c.bone(Bone::Tail, Vec3::new(60.0, 26.0, -40.0));
    c.add(
        Bone::Body,
        Mat::Toon,
        body.part(80, |p, _| {
            let patch = inside(
                Vec2::new(p.x, p.y),
                Vec2::new(-60.0, 128.0),
                Vec2::new(48.0, 36.0),
            );
            mixc(fur, ginger, patch)
        }),
    );
    c.tube(
        Bone::Tail,
        Mat::Toon,
        &[
            Vec3::new(60.0, 26.0, -40.0),
            Vec3::new(96.0, 30.0, -36.0),
            Vec3::new(112.0, 58.0, -30.0),
            Vec3::new(100.0, 88.0, -26.0),
        ],
        |_| 8.5,
        1.0,
        |t| if t > 0.8 { ginger } else { fur },
    );
    // Pointed ears: rounded cones, flattened, pink inside; the left ginger.
    for sx in [-1.0f32, 1.0] {
        let e = if sx < 0.0 { Bone::EarL } else { Bone::EarR };
        let base = Vec3::new(sx * 50.0, 112.0, 2.0);
        c.bone(e, base);
        let col = if sx < 0.0 { ginger } else { fur };
        c.tube(
            e,
            Mat::Toon,
            &[
                base,
                Vec3::new(sx * 55.0, 136.0, 4.0),
                Vec3::new(sx * 61.0, 160.0, 4.0),
            ],
            |t| 24.0 * (1.0 - t) + 3.5,
            0.45,
            |_| col,
        );
        let inner = Ell {
            c: Vec3::new(sx * 54.0, 134.0, 8.0),
            r: Vec3::new(9.0, 13.0, 3.0),
        };
        c.ell(
            e,
            Mat::Soft,
            inner.c,
            inner.r,
            Quat::from_rotation_z(sx * 0.12),
            pink,
        );
    }
    c.eyes(&b, 86.0, 34.0);
    c.blush(&b, 66.0, 56.0, fur);
    let (p, n) = b.front(0.0, 71.0);
    c.ell(
        Bone::Head,
        Mat::Ink,
        p + n * 1.0,
        Vec3::new(4.6, 3.2, 1.6),
        Quat::from_rotation_arc(Vec3::Z, n),
        hex(0xF49AAE),
    );
    c.line_on(
        &b,
        Bone::Head,
        &[
            Vec2::new(-9.0, 62.0),
            Vec2::new(-4.5, 58.5),
            Vec2::new(0.0, 62.0),
            Vec2::new(4.5, 58.5),
            Vec2::new(9.0, 62.0),
        ],
        2.0,
        outline_color(),
    );
    for sx in [-1.0f32, 1.0] {
        c.line_on(
            &b,
            Bone::Head,
            &[Vec2::new(sx * 62.0, 74.0), Vec2::new(sx * 84.0, 78.0)],
            1.8,
            outline_color(),
        );
        c.line_on(
            &b,
            Bone::Head,
            &[Vec2::new(sx * 62.0, 66.0), Vec2::new(sx * 84.0, 64.0)],
            1.8,
            outline_color(),
        );
    }
    let fr = Vec3::new(19.0, 11.0, 15.0);
    let foot = c.foot(&b, -1.0, 30.0, fr, fur, true);
    c.foot(&b, 1.0, 30.0, fr, fur, true);
    c.worn_bandage(foot, fr);
    c.worn_bandana(&b, 46.0, 50.0, 8.0);
    spots(
        &mut c,
        &b,
        86.0,
        34.0,
        62.0,
        Vec3::new(-55.0, 132.0, 20.0),
        foot,
        fr,
    );
    c.done()
}

/// Clover: a cream lop bunny with long caramel ears (pink inside) hanging
/// beside her cheeks, a caramel crown, a white muzzle, a pink nose, a
/// cotton tail peeking out.
fn bunny() -> Model {
    let mut c = C::new();
    let fur = hex(0xFFF5EA);
    let ear = hex(0xEBC6A2);
    let inner = hex(0xF8D4CF);
    let body = Bean::dome(68.0, 95.0, 146.0, 0.86);
    let b = body;
    c.bone(Bone::Body, Vec3::ZERO);
    c.bone(Bone::Head, Vec3::new(0.0, 80.0, 0.0));
    c.bone(Bone::Tail, Vec3::new(84.0, 34.0, -42.0));
    c.add(
        Bone::Body,
        Mat::Toon,
        body.part(80, |p, _| {
            let q = Vec2::new(p.x, p.y);
            let crown = inside(q, Vec2::new(0.0, 152.0), Vec2::new(64.0, 32.0));
            let muzzle = inside(q, Vec2::new(0.0, 62.0), Vec2::new(24.0, 15.0))
                * sstep(0.0, 20.0, p.z)
                * 0.7;
            mixc(mixc(fur, ear, crown), Color::WHITE, muzzle)
        }),
    );
    c.ell(
        Bone::Tail,
        Mat::Toon,
        Vec3::new(84.0, 34.0, -42.0),
        Vec3::splat(14.0),
        Quat::IDENTITY,
        Color::WHITE,
    );
    // The tuft on top.
    for (x, a) in [(-4.0f32, 0.3f32), (5.0, -0.3)] {
        c.ell(
            Bone::Head,
            Mat::Toon,
            Vec3::new(x, 146.0, 6.0),
            Vec3::new(4.0, 7.0, 3.5),
            Quat::from_rotation_z(a),
            ear,
        );
    }
    for sx in [-1.0f32, 1.0] {
        let e = if sx < 0.0 { Bone::EarL } else { Bone::EarR };
        let root = Vec3::new(sx * 36.0, 134.0, 18.0);
        c.bone(e, root);
        let path = [
            root,
            Vec3::new(sx * 76.0, 138.0, 22.0),
            Vec3::new(sx * 100.0, 108.0, 24.0),
            Vec3::new(sx * 100.0, 68.0, 24.0),
            Vec3::new(sx * 90.0, 48.0, 24.0),
        ];
        c.tube(
            e,
            Mat::Toon,
            &path,
            |t| 9.0 + 14.0 * (t * 2.2).min(1.0) * (1.0 - 0.25 * t),
            0.4,
            |_| ear,
        );
        // The pink inside, a slimmer copy just in front.
        let ip = [
            Vec3::new(sx * 52.0, 128.0, 30.0),
            Vec3::new(sx * 82.0, 124.0, 31.0),
            Vec3::new(sx * 93.0, 96.0, 31.0),
            Vec3::new(sx * 90.0, 64.0, 31.0),
        ];
        c.tube(
            e,
            Mat::Soft,
            &ip,
            |t| 4.0 + 8.0 * (t * 2.2).min(1.0) * (1.0 - 0.3 * t),
            0.25,
            |_| inner,
        );
    }
    c.eyes(&b, 88.0, 30.0);
    c.blush(&b, 68.0, 50.0, fur);
    let (p, n) = b.front(0.0, 75.0);
    c.ell(
        Bone::Head,
        Mat::Ink,
        p + n * 1.0,
        Vec3::new(5.2, 3.6, 1.8),
        Quat::from_rotation_arc(Vec3::Z, n),
        hex(0xF49AAE),
    );
    c.line_on(
        &b,
        Bone::Head,
        &[Vec2::new(0.0, 71.0), Vec2::new(0.0, 66.0)],
        2.0,
        outline_color(),
    );
    c.line_on(
        &b,
        Bone::Head,
        &[
            Vec2::new(-7.0, 62.0),
            Vec2::new(-3.5, 62.5),
            Vec2::new(0.0, 66.0),
            Vec2::new(3.5, 62.5),
            Vec2::new(7.0, 62.0),
        ],
        2.0,
        outline_color(),
    );
    let fr = Vec3::new(22.0, 10.0, 15.0);
    let foot = c.foot(&b, -1.0, 28.0, fr, fur, true);
    c.foot(&b, 1.0, 28.0, fr, fur, true);
    c.worn_bandage(foot, fr);
    c.worn_bandana(&b, 46.0, 50.0, 8.0);
    spots(
        &mut c,
        &b,
        88.0,
        30.0,
        62.0,
        Vec3::new(-80.0, 96.0, 34.0),
        foot,
        fr,
    );
    c.done()
}

/// Peanut: a wide cream guinea pig with a caramel side, a cocoa patch on
/// top and a caramel spot on the right, petal ears, little pink feet.
fn guinea_pig() -> Model {
    let mut c = C::new();
    let cream = hex(0xFFF3E2);
    let caramel = hex(0xF0BC86);
    let cocoa = hex(0xA7826D);
    let body = Bean {
        side: [
            Vec2::new(90.0, 0.0),
            Vec2::new(124.0, 24.0),
            Vec2::new(110.0, 124.0),
            Vec2::new(0.0, 124.0),
        ],
        depth: 0.95,
    };
    let b = body;
    c.bone(Bone::Body, Vec3::ZERO);
    c.bone(Bone::Head, Vec3::new(0.0, 70.0, 0.0));
    c.add(
        Bone::Body,
        Mat::Toon,
        body.part(88, |p, _| {
            let q = Vec2::new(p.x, p.y);
            let a = inside(q, Vec2::new(-80.0, 66.0), Vec2::new(54.0, 70.0));
            let k = inside(q, Vec2::new(74.0, 106.0), Vec2::new(50.0, 32.0));
            let r = inside(q, Vec2::new(96.0, 30.0), Vec2::new(30.0, 40.0));
            mixc(mixc(cream, caramel, a.max(r)), cocoa, k)
        }),
    );
    // The tuft on top.
    for (x, a) in [(-3.0f32, 0.3f32), (6.0, -0.3)] {
        c.ell(
            Bone::Head,
            Mat::Toon,
            Vec3::new(x, 123.0, 8.0),
            Vec3::new(4.0, 5.5, 3.5),
            Quat::from_rotation_z(a),
            cream,
        );
    }
    for sx in [-1.0f32, 1.0] {
        let e = if sx < 0.0 { Bone::EarL } else { Bone::EarR };
        let at = Vec3::new(sx * 64.0, 113.0, 10.0);
        c.bone(e, at - Vec3::new(0.0, 8.0, 0.0));
        c.ell(
            e,
            Mat::Toon,
            at,
            Vec3::new(13.0, 11.0, 6.0),
            Quat::from_rotation_z(sx * -0.5),
            hex(0xE7A98F),
        );
    }
    c.eyes(&b, 68.0, 38.0);
    c.blush(&b, 50.0, 60.0, cream);
    let (p, n) = b.front(0.0, 57.0);
    c.ell(
        Bone::Head,
        Mat::Ink,
        p + n * 1.0,
        Vec3::new(5.5, 3.8, 1.8),
        Quat::from_rotation_arc(Vec3::Z, n),
        hex(0xF49AAE),
    );
    c.line_on(
        &b,
        Bone::Head,
        &[Vec2::new(0.0, 53.0), Vec2::new(0.0, 48.0)],
        2.0,
        outline_color(),
    );
    c.line_on(
        &b,
        Bone::Head,
        &[
            Vec2::new(-7.0, 44.0),
            Vec2::new(-3.5, 44.5),
            Vec2::new(0.0, 48.0),
            Vec2::new(3.5, 44.5),
            Vec2::new(7.0, 44.0),
        ],
        2.0,
        outline_color(),
    );
    let fr = Vec3::new(14.0, 7.0, 11.0);
    let feet = hex(0xF6D3BE);
    let foot = c.foot(&b, -1.0, 38.0, fr, feet, false);
    c.foot(&b, 1.0, 38.0, fr, feet, false);
    c.worn_bandage(foot, fr);
    c.worn_bandana(&b, 30.0, 52.0, 2.0);
    spots(
        &mut c,
        &b,
        68.0,
        38.0,
        44.0,
        Vec3::new(-62.0, 108.0, 24.0),
        foot,
        fr,
    );
    c.done()
}

/// Sunny: a butter-yellow duckling with a two-feather tuft, little wings
/// at her sides, a soft peach bill with a smile, peach webbed feet.
fn duckling() -> Model {
    let mut c = C::new();
    let down = hex(0xFFE58E);
    let wing = hex(0xFFD86A);
    let orange = hex(0xFFAE72);
    let body = Bean::dome(66.0, 88.0, 140.0, 0.86);
    let b = body;
    c.bone(Bone::Body, Vec3::ZERO);
    c.bone(Bone::Head, Vec3::new(0.0, 80.0, 0.0));
    c.bone(Bone::Tail, Vec3::new(0.0, 30.0, -60.0));
    c.add(Bone::Body, Mat::Toon, body.part(80, |_, _| down));
    c.ell(
        Bone::Tail,
        Mat::Toon,
        Vec3::new(0.0, 34.0, -66.0),
        Vec3::new(14.0, 10.0, 12.0),
        Quat::from_rotation_x(-0.5),
        down,
    );
    // The tuft: two little feathers.
    c.ell(
        Bone::Head,
        Mat::Toon,
        Vec3::new(-5.0, 147.0, 4.0),
        Vec3::new(5.0, 10.0, 4.0),
        Quat::from_rotation_z(0.45),
        down,
    );
    c.ell(
        Bone::Head,
        Mat::Toon,
        Vec3::new(6.0, 148.0, 4.0),
        Vec3::new(5.0, 10.0, 4.0),
        Quat::from_rotation_z(-0.5),
        down,
    );
    for sx in [-1.0f32, 1.0] {
        let w = if sx < 0.0 { Bone::WingL } else { Bone::WingR };
        let root = Vec3::new(sx * 74.0, 66.0, 6.0);
        c.bone(w, root);
        c.tube(
            w,
            Mat::Toon,
            &[
                root,
                Vec3::new(sx * 92.0, 48.0, 8.0),
                Vec3::new(sx * 86.0, 24.0, 8.0),
            ],
            |t| 7.0 + 5.0 * (t * 3.0).min(1.0) * (1.0 - 0.5 * t),
            0.5,
            |_| wing,
        );
    }
    c.eyes(&b, 88.0, 30.0);
    c.blush(&b, 66.0, 50.0, down);
    // The bill: a soft peach oval with a smile across it.
    let (p, n) = b.front(0.0, 70.0);
    let bill = Ell {
        c: p + n * 3.0,
        r: Vec3::new(19.0, 6.5, 8.0),
    };
    c.ell(
        Bone::Head,
        Mat::Toon,
        bill.c,
        bill.r,
        Quat::IDENTITY,
        hex(0xFFB774),
    );
    c.line_on(
        &bill,
        Bone::Head,
        &[
            Vec2::new(-14.0, 70.5),
            Vec2::new(0.0, 68.5),
            Vec2::new(14.0, 70.5),
        ],
        1.8,
        outline_color(),
    );
    let fr = Vec3::new(16.0, 6.5, 13.0);
    let foot = c.foot(&b, -1.0, 30.0, fr, orange, false);
    c.foot(&b, 1.0, 30.0, fr, orange, false);
    c.worn_bandage(foot, fr);
    c.worn_bandana(&b, 50.0, 44.0, 14.0);
    spots(
        &mut c,
        &b,
        88.0,
        30.0,
        66.0,
        Vec3::new(-70.0, 100.0, 36.0),
        foot,
        fr,
    );
    // (The duckling's mouth is the bill.)
    if let Some(s) = c.spots.iter_mut().find(|(a, _)| *a == At::Mouth) {
        s.1 = bill.c + Vec3::new(0.0, 0.0, bill.r.z);
    }
    c.done()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bean_front_lies_on_its_surface_facing_out() {
        let b = Bean::dome(70.0, 97.0, 142.0, 0.86);
        for (x, y) in [
            (0.0f32, 70.0f32),
            (-34.0, 86.0),
            (56.0, 66.0),
            (-80.0, 40.0),
            (0.0, 10.0),
        ] {
            let (p, n) = b.front(x, y);
            assert!(
                (p.x - x).abs() < 1e-3 && (p.y - y).abs() < 0.6,
                "{x},{y} -> {p:?}"
            );
            assert!(p.z > 0.0 && n.z > 0.0, "{x},{y}: {p:?} {n:?}");
            // On the ellipse across at that height.
            let r = b.radius(p.y);
            let e = (p.x / r).powi(2) + (p.z / (r * b.depth)).powi(2);
            assert!((e - 1.0).abs() < 0.02, "{x},{y}: {e}");
        }
    }

    #[test]
    fn the_bean_is_flat_based_and_widest_low() {
        let b = Bean::dome(70.0, 97.0, 142.0, 0.86);
        let prof = b.profile();
        assert!(prof.first().unwrap().y > -4.0 && prof.first().unwrap().y < 0.0);
        let widest = prof.iter().max_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
        assert!(widest.y < b.tall() * 0.5 && widest.x > 80.0, "{widest:?}");
        assert!((prof.last().unwrap().y - 142.0).abs() < 1e-3);
    }

    #[test]
    fn a_hull_is_pushed_out_and_wound_inside_out() {
        let mut p = Part::new();
        p.ellipsoid(
            Vec3::ZERO,
            Vec3::splat(10.0),
            Quat::IDENTITY,
            12,
            8,
            |_, _| [1.0; 4],
        );
        let h = hull(&p, 2.0, outline_color());
        for q in &h.m.pos {
            assert!((Vec3::from(*q).length() - 12.0).abs() < 1e-3);
        }
        for (a, b) in p.m.idx.chunks_exact(3).zip(h.m.idx.chunks_exact(3)) {
            assert_eq!((a[0], a[1], a[2]), (b[0], b[2], b[1]));
        }
    }

    #[test]
    fn pepper_is_cream_with_a_ginger_patch_never_grey() {
        let m = build(Species::Kitten);
        let (_, _, body) = m
            .pieces
            .iter()
            .find(|(b, mat, _)| *b == Bone::Body && *mat == Mat::Toon)
            .unwrap();
        let cream = lin(hex(0xFFF7EE));
        let ginger = lin(hex(0xF5B98C));
        let mut n_ginger = 0;
        for c in &body.m.col {
            // Every colour is between cream and ginger: warm, never grey.
            assert!(c[0] >= c[1] && c[1] >= c[2] - 1e-4, "{c:?}");
            let d = |a: [f32; 4]| (0..3).map(|i| (a[i] - c[i]).abs()).sum::<f32>();
            assert!(
                d(cream).min(d(ginger)) < 0.3 || (c[0] - c[2]) > 0.05,
                "{c:?}"
            );
            if d(ginger) < 0.02 {
                n_ginger += 1;
            }
        }
        let share = n_ginger as f32 / body.m.col.len() as f32;
        assert!(share > 0.02 && share < 0.3, "ginger share {share}");
    }

    #[test]
    fn outlined_parts_have_hulls_and_the_rest_do_not() {
        for sp in Species::ALL {
            let m = build(sp);
            let toon = m
                .pieces
                .iter()
                .filter(|(_, mat, _)| *mat == Mat::Toon)
                .count();
            let hulls = m
                .pieces
                .iter()
                .filter(|(_, mat, _)| *mat == Mat::Hull)
                .count();
            assert_eq!(toon, hulls, "{sp:?}");
            assert!(
                m.worn.iter().any(|w| w.0 == Worn::Bandage)
                    && m.worn.iter().any(|w| w.0 == Worn::Bandana),
                "{sp:?}"
            );
        }
    }
}
