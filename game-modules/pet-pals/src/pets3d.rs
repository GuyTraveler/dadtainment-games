//! The animals in 3D, premium-cute: Biscuit the golden retriever puppy,
//! Pepper the grey tabby kitten, Clover the chestnut Holland lop, Peanut
//! the tricolour guinea pig and Sunny the butter-yellow Pekin duckling.
//!
//! Each is built once (mesh.rs) from soft rounded parts: a big round head
//! (chibi proportions), big glossy eyes with two catchlights, a small
//! nose, a tiny mouth, the species' own ears, tail, paws or bill, with
//! markings painted per vertex (the kitten's stripes and "M", the guinea
//! pig's patches, the puppy's cream chest and muzzle). The furry parts
//! wear shell fur (assets/shaders/fur.wgsl); eyes and noses are glossy,
//! the catchlights unlit.
//!
//! The parts hang on a small rig of nodes (body, head, ears, eyes, tail,
//! front paws, wings, tongue) that is posed every frame: breathing,
//! blinks, ear twitches, a tail wag, curious head tilts, looking at the
//! hands, and happy reactions (a bounce, closing the eyes to be petted,
//! munching, the puppy's shake, the bunny's binky, the guinea pig's
//! popcorn hops, the duckling's flap, the kitten's pounce).
//!
//! All five are shown at the same size (`HEIGHT` tall), whatever their
//! real size, so each fills the frame close up.

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{Alpha, MaterialId, Pbr, Quat, ShaderMat, ShaderSrc, Tf3, Vec3};
use dadtainment_sdk::{Color, Ctx, MeshId, Node};

use crate::mesh::{Part, bare, fur};
use crate::plans::At;
use crate::style::Style;

/// How tall every animal stands on screen (m, to the top of its head).
pub const HEIGHT: f32 = 0.42;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Species {
    Puppy,
    Kitten,
    Bunny,
    GuineaPig,
    Duckling,
}

impl Species {
    pub const ALL: [Species; 5] = [
        Species::Puppy,
        Species::Kitten,
        Species::Bunny,
        Species::GuineaPig,
        Species::Duckling,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Species::Puppy => "Biscuit",
            Species::Kitten => "Pepper",
            Species::Bunny => "Clover",
            Species::GuineaPig => "Peanut",
            Species::Duckling => "Sunny",
        }
    }

    pub fn from_arg(s: &str) -> Option<Species> {
        Some(match s {
            "puppy" | "dog" => Species::Puppy,
            "kitten" | "cat" => Species::Kitten,
            "bunny" | "rabbit" => Species::Bunny,
            "guinea" | "guineapig" | "guinea-pig" => Species::GuineaPig,
            "duckling" | "duck" => Species::Duckling,
            _ => return None,
        })
    }

    /// Its happy sound.
    pub fn sound(self) -> &'static str {
        match self {
            Species::Puppy => "yip.wav",
            Species::Kitten => "meow.wav",
            Species::Bunny => "squeak.wav",
            Species::GuineaPig => "wheek.wav",
            Species::Duckling => "peep.wav",
        }
    }

    /// The model's own height (before it's scaled to `HEIGHT`).
    fn tall(self) -> f32 {
        match self {
            Species::Puppy => 0.43,
            Species::Kitten => 0.45,
            Species::Bunny => 0.35,
            Species::GuineaPig => 0.26,
            Species::Duckling => 0.27,
        }
    }

    /// The fur: length (m, as shown), tip colour, density, rim colour.
    fn coat(self) -> (f32, [f32; 3], f32, [f32; 3]) {
        match self {
            Species::Puppy => (0.010, [1.12, 1.08, 1.02], 0.95, [1.0, 0.9, 0.7]),
            Species::Kitten => (0.009, [1.15, 1.15, 1.18], 0.97, [0.85, 0.9, 1.0]),
            Species::Bunny => (0.01, [1.18, 1.12, 1.05], 0.97, [1.0, 0.9, 0.78]),
            Species::GuineaPig => (0.011, [1.1, 1.08, 1.04], 0.95, [1.0, 0.92, 0.8]),
            Species::Duckling => (0.01, [1.08, 1.06, 0.95], 1.0, [1.0, 0.95, 0.7]),
        }
    }
}

// ---- the rig -------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bone {
    Root,
    Body,
    Head,
    EarL,
    EarR,
    EyeL,
    EyeR,
    Tail,
    PawL,
    PawR,
    WingL,
    WingR,
    Tongue,
}

pub const BONES: usize = 13;

impl Bone {
    const ALL: [Bone; BONES] = [
        Bone::Root,
        Bone::Body,
        Bone::Head,
        Bone::EarL,
        Bone::EarR,
        Bone::EyeL,
        Bone::EyeR,
        Bone::Tail,
        Bone::PawL,
        Bone::PawR,
        Bone::WingL,
        Bone::WingR,
        Bone::Tongue,
    ];

    fn parent(self) -> Option<Bone> {
        Some(match self {
            Bone::Root => return None,
            Bone::Body => Bone::Root,
            Bone::Head | Bone::Tail | Bone::PawL | Bone::PawR | Bone::WingL | Bone::WingR => {
                Bone::Body
            }
            Bone::EarL | Bone::EarR | Bone::EyeL | Bone::EyeR | Bone::Tongue => Bone::Head,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mat {
    Fur,
    Eye,
    Gloss,
    Shine,
    Plain,
    /// Cosy: pastel toon shading, outlined (cosy.rs gives it a hull).
    Toon,
    /// Cosy: toon shading, no outline (blush, the inside of an ear).
    Soft,
    /// Cosy: flat, unlit (eyes, sparkles, drawn lines).
    Ink,
    /// Cosy: the outline (an inverted hull, unlit).
    Hull,
}

/// What an animal can be given to wear (care.rs): built per animal and
/// look, so each sits right on its own shape.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Worn {
    Bandage,
    Bandana,
}

/// A built animal: its rig's rest pivots (model space, as shown), its
/// meshes per bone and material, and where the care happens on it.
pub struct Model {
    pub(crate) pivot: [Vec3; BONES],
    pub pieces: Vec<(Bone, Mat, Part)>,
    pub(crate) spots: Vec<(At, Vec3)>,
    /// What it can wear, on which bone (bone space), and its material.
    pub(crate) worn: Vec<(Worn, Bone, Mat, Part)>,
}

impl Model {
    #[cfg(test)]
    pub fn skin_tris(&self) -> usize {
        self.pieces.iter().map(|(_, _, p)| p.tris()).sum()
    }

    #[cfg(test)]
    pub fn fur_tris(&self) -> usize {
        self.pieces
            .iter()
            .filter(|(_, m, _)| *m == Mat::Fur)
            .map(|(_, _, p)| p.tris())
            .sum()
    }

    /// A care spot in the model's space (at rest); beside it for `Fix`.
    pub fn spot(&self, at: At) -> Vec3 {
        if at == At::Fix {
            return Vec3::new(0.2, 0.12, 0.12);
        }
        self.spots
            .iter()
            .find(|(a, _)| *a == at)
            .or_else(|| self.spots.iter().find(|(a, _)| *a == At::Back))
            .map_or(Vec3::new(0.0, HEIGHT * 0.5, 0.1), |(_, p)| *p)
    }
}

/// Builds parts at the shown size: positions are given in the model's own
/// units and scaled by `k` (so fur strands are the same size on every
/// animal); paint gets the unscaled point.
struct B {
    k: f32,
    pivot: [Vec3; BONES],
    pieces: Vec<(Bone, Mat, Part)>,
    spots: Vec<(At, Vec3)>,
    clear: Vec<(Vec3, f32)>,
}

fn c3(r: f32, g: f32, b: f32) -> Color {
    Color::srgb(r, g, b)
}

fn mixc(a: Color, b: Color, t: f32) -> Color {
    dadtainment_sdk::mix(a, b, t.clamp(0.0, 1.0))
}

fn sstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Segments for a part of this size (more for the big ones, which fill
/// the screen).
fn detail(r: Vec3, k: f32) -> (u32, u32) {
    let m = r.max_element() * k;
    let seg = (m * 230.0).clamp(12.0, 32.0) as u32;
    (seg, (seg / 2 + 2).max(8))
}

impl B {
    fn new(sp: Species) -> B {
        B {
            k: HEIGHT / sp.tall(),
            pivot: [Vec3::ZERO; BONES],
            pieces: Vec::new(),
            spots: Vec::new(),
            clear: Vec::new(),
        }
    }

    fn bone(&mut self, b: Bone, at: Vec3) {
        self.pivot[b as usize] = at * self.k;
    }

    fn spot(&mut self, a: At, p: Vec3) {
        self.spots.push((a, p * self.k));
    }

    fn piece(&mut self, b: Bone, m: Mat) -> &mut Part {
        if let Some(i) = self
            .pieces
            .iter()
            .position(|(pb, pm, _)| *pb == b && *pm == m)
        {
            return &mut self.pieces[i].2;
        }
        self.pieces.push((b, m, Part::new()));
        &mut self.pieces.last_mut().unwrap().2
    }

    /// An ellipsoid on a bone (model space; turned by `rot`).
    fn ell(
        &mut self,
        b: Bone,
        m: Mat,
        c: Vec3,
        r: Vec3,
        rot: Quat,
        paint: impl Fn(Vec3, Vec3) -> [f32; 4],
    ) {
        let k = self.k;
        let (seg, rings) = detail(r, k);
        let o = self.pivot[b as usize];
        self.piece(b, m)
            .ellipsoid(c * k - o, r * k, rot, seg, rings, |d, p| {
                paint(d, (p + o) / k)
            });
        // A nose: the fur round it kept short, so it sits clean.
        if m == Mat::Gloss && b == Bone::Head {
            self.clear(c, r.max_element() * 1.5);
        }
    }

    /// Keeps the fur short round a place on the face (the eyes, the nose,
    /// the mouth), as on a real young animal's face, so they read clearly.
    fn clear(&mut self, c: Vec3, r: f32) {
        self.clear.push((c * self.k, r * self.k));
    }

    fn tube(
        &mut self,
        b: Bone,
        m: Mat,
        path: &[Vec3],
        radius: impl Fn(f32) -> f32,
        paint: impl Fn(f32, Vec3) -> [f32; 4],
    ) {
        let k = self.k;
        let o = self.pivot[b as usize];
        let pts: Vec<Vec3> = path.iter().map(|p| *p * k - o).collect();
        let r0 = radius(0.5) * k;
        let seg = (r0 * 600.0).clamp(6.0, 20.0) as u32;
        self.piece(b, m).tube(
            &pts,
            seg,
            5,
            |t| radius(t) * k,
            |t, p| paint(t, (p + o) / k),
        );
    }

    /// A big glossy eye: dark, with a coloured iris looking forward, and
    /// two catchlights (top-left big, bottom-right small).
    fn eye(&mut self, b: Bone, c: Vec3, r: f32, iris: Color) {
        self.bone(b, c);
        let dark = c3(0.04, 0.03, 0.03);
        self.ell(b, Mat::Eye, c, Vec3::splat(r), Quat::IDENTITY, |d, _| {
            let a = d.z.clamp(-1.0, 1.0).acos();
            let col = if a < 0.4 {
                dark
            } else if a < 0.85 {
                // The iris: lighter at the bottom (light coming through).
                mixc(
                    iris,
                    dadtainment_sdk::shade(iris, 1.6),
                    sstep(0.1, -0.75, d.y),
                )
            } else {
                mixc(
                    dadtainment_sdk::shade(iris, 0.4),
                    dark,
                    sstep(0.85, 1.05, a),
                )
            };
            bare(col)
        });
        self.clear(c, r * 1.4);
        let white = c3(1.0, 1.0, 1.0);
        self.ell(
            b,
            Mat::Shine,
            c + Vec3::new(-0.32 * r, 0.34 * r, 0.86 * r),
            Vec3::new(0.32, 0.36, 0.14) * r,
            Quat::IDENTITY,
            |_, _| bare(white),
        );
        self.ell(
            b,
            Mat::Shine,
            c + Vec3::new(0.3 * r, -0.3 * r, 0.9 * r),
            Vec3::new(0.15, 0.15, 0.07) * r,
            Quat::IDENTITY,
            |_, _| bare(white),
        );
    }

    /// A small soft mouth line: a "w" under the nose.
    fn mouth(&mut self, top: Vec3, w: f32, col: Color) {
        self.clear(top + Vec3::new(0.0, -0.4 * w, 0.0), w * 0.9);
        let r = |_t: f32| w * 0.11;
        for s in [-1.0f32, 1.0] {
            let path = [
                top + Vec3::new(0.0, -0.4 * w, 0.0),
                top + Vec3::new(s * 0.35 * w, -0.62 * w, -0.05 * w),
                top + Vec3::new(s * 0.75 * w, -0.45 * w, -0.14 * w),
            ];
            self.tube(Bone::Head, Mat::Plain, &path, r, |_, _| bare(col));
        }
        self.tube(
            Bone::Head,
            Mat::Plain,
            &[top, top + Vec3::new(0.0, -0.4 * w, 0.0)],
            r,
            |_, _| bare(col),
        );
    }

    fn done(mut self) -> Model {
        for (bone, mat, part) in &mut self.pieces {
            if *mat != Mat::Fur {
                continue;
            }
            let o = self.pivot[*bone as usize];
            for (p, c) in part.m.pos.iter().zip(part.m.col.iter_mut()) {
                let at = Vec3::from(*p) + o;
                for (zc, zr) in &self.clear {
                    c[3] *= 0.15 + 0.85 * sstep(zr * 0.85, zr * 1.5, at.distance(*zc));
                }
            }
        }
        let mut m = Model {
            pivot: self.pivot,
            pieces: self.pieces,
            spots: self.spots,
            worn: Vec::new(),
        };
        m.worn = fluffy_worn(&m);
        m
    }
}

/// The Fluffy animals' bandage (a white wrap round the left paw) and
/// bandana (red with white polka dots, at the neck), in bone space.
fn fluffy_worn(m: &Model) -> Vec<(Worn, Bone, Mat, Part)> {
    let white = c3(0.98, 0.98, 0.97);
    let ring_at = |y: f32| -> Vec<Vec3> {
        (0..=20)
            .map(|i| {
                let a = i as f32 / 20.0 * std::f32::consts::TAU;
                Vec3::new(a.cos() * 0.036, y, a.sin() * 0.036)
            })
            .collect()
    };
    let mut ring = Part::new();
    ring.tube(&ring_at(0.0), 8, 1, |_| 0.012, |_, _| bare(white));
    let mut ring2 = Part::new();
    ring2.tube(&ring_at(0.016), 8, 1, |_| 0.011, |_, _| bare(white));
    ring.add(&ring2);
    shift(
        &mut ring,
        m.spot(At::Paw) + Vec3::new(0.0, 0.035, -0.022) - m.pivot[Bone::PawL as usize],
    );
    let red = c3(0.9, 0.25, 0.3);
    let mut b = Part::new();
    b.ellipsoid(
        Vec3::new(0.0, -0.035, 0.02),
        Vec3::new(0.075, 0.055, 0.022),
        Quat::from_rotation_x(-0.25),
        18,
        10,
        |d, p| {
            // White polka dots on red.
            let dot = ((p.x * 90.0).sin() * (p.y * 90.0).sin()).abs() > 0.8;
            bare(if dot || d.y > 0.85 { white } else { red })
        },
    );
    shift(&mut b, m.spot(At::Neck) - m.pivot[Bone::Body as usize]);
    vec![
        (Worn::Bandage, Bone::PawL, Mat::Plain, ring),
        (Worn::Bandana, Bone::Body, Mat::Plain, b),
    ]
}

fn shift(p: &mut Part, by: Vec3) {
    for q in p.m.pos.iter_mut() {
        *q = (Vec3::from(*q) + by).to_array();
    }
}

fn mirror(b: Bone) -> Bone {
    match b {
        Bone::EarL => Bone::EarR,
        Bone::EyeL => Bone::EyeR,
        Bone::PawL => Bone::PawR,
        Bone::WingL => Bone::WingR,
        x => x,
    }
}

fn side_bone(b: Bone, s: f32) -> Bone {
    if s > 0.0 { mirror(b) } else { b }
}

// ---- the five --------------------------------------------------------------------

pub fn build(sp: Species) -> Model {
    match sp {
        Species::Puppy => puppy(),
        Species::Kitten => kitten(),
        Species::Bunny => bunny(),
        Species::GuineaPig => guinea_pig(),
        Species::Duckling => duckling(),
    }
}

/// Biscuit: a fluffy pale-golden retriever pup, sitting, with soft floppy
/// ears, a cream muzzle and chest, a dark button nose.
fn puppy() -> Model {
    let mut b = B::new(Species::Puppy);
    let gold = c3(0.93, 0.72, 0.42);
    let cream = c3(0.99, 0.9, 0.72);
    let ear = c3(0.84, 0.58, 0.3);
    let nose = c3(0.16, 0.1, 0.09);
    b.bone(Bone::Body, Vec3::new(0.0, 0.1, 0.0));
    b.bone(Bone::Head, Vec3::new(0.0, 0.25, 0.01));
    b.bone(Bone::Tail, Vec3::new(0.0, 0.07, -0.1));
    b.bone(Bone::Tongue, Vec3::new(0.0, 0.262, 0.13));
    let coat = move |d: Vec3, p: Vec3| {
        let chest = sstep(0.25, 0.75, d.z)
            * sstep(-0.6, -0.1, d.y.max(-0.6))
            * (1.0 - sstep(0.12, 0.2, p.y - 0.15).max(0.0) * 0.0);
        fur(mixc(gold, cream, chest * 0.85), 1.0)
    };
    b.ell(
        Bone::Body,
        Mat::Fur,
        Vec3::new(0.0, 0.135, -0.02),
        Vec3::new(0.1, 0.125, 0.1),
        Quat::IDENTITY,
        coat,
    );
    for s in [-1.0f32, 1.0] {
        b.ell(
            Bone::Body,
            Mat::Fur,
            Vec3::new(s * 0.075, 0.065, -0.03),
            Vec3::new(0.06, 0.065, 0.085),
            Quat::IDENTITY,
            |_, _| fur(gold, 1.0),
        );
        b.ell(
            Bone::Body,
            Mat::Fur,
            Vec3::new(s * 0.088, 0.022, 0.05),
            Vec3::new(0.034, 0.024, 0.05),
            Quat::IDENTITY,
            |_, _| fur(mixc(gold, cream, 0.4), 0.6),
        );
        let paw = side_bone(Bone::PawL, s);
        b.bone(paw, Vec3::new(s * 0.048, 0.17, 0.04));
        b.tube(
            paw,
            Mat::Fur,
            &[
                Vec3::new(s * 0.048, 0.17, 0.04),
                Vec3::new(s * 0.05, 0.09, 0.06),
                Vec3::new(s * 0.052, 0.035, 0.075),
            ],
            |_| 0.028,
            |_, _| fur(gold, 0.9),
        );
        b.ell(
            paw,
            Mat::Fur,
            Vec3::new(s * 0.052, 0.024, 0.09),
            Vec3::new(0.034, 0.025, 0.04),
            Quat::IDENTITY,
            |_, _| fur(mixc(gold, cream, 0.5), 0.6),
        );
        // The floppy ears, hanging beside the cheeks.
        let e = side_bone(Bone::EarL, s);
        b.bone(e, Vec3::new(s * 0.092, 0.37, 0.0));
        b.ell(
            e,
            Mat::Fur,
            Vec3::new(s * 0.118, 0.305, 0.012),
            Vec3::new(0.033, 0.072, 0.024),
            Quat::from_rotation_z(s * 0.28),
            |_, _| fur(ear, 1.25),
        );
        b.eye(
            side_bone(Bone::EyeL, s),
            Vec3::new(s * 0.049, 0.33, 0.1),
            0.031,
            c3(0.5, 0.3, 0.14),
        );
    }
    // The head: big and round, cream round the muzzle.
    b.ell(
        Bone::Head,
        Mat::Fur,
        Vec3::new(0.0, 0.32, 0.02),
        Vec3::new(0.118, 0.106, 0.1),
        Quat::IDENTITY,
        |d, _| {
            let face = sstep(0.4, 0.9, d.z) * sstep(0.2, -0.5, d.y);
            fur(mixc(gold, cream, face * 0.8), 1.0)
        },
    );
    b.ell(
        Bone::Head,
        Mat::Fur,
        Vec3::new(0.0, 0.278, 0.096),
        Vec3::new(0.058, 0.044, 0.046),
        Quat::IDENTITY,
        |_, _| fur(cream, 0.5),
    );
    b.ell(
        Bone::Head,
        Mat::Gloss,
        Vec3::new(0.0, 0.294, 0.14),
        Vec3::new(0.023, 0.016, 0.015),
        Quat::IDENTITY,
        |d, _| bare(mixc(nose, c3(0.35, 0.25, 0.22), sstep(0.3, 0.9, d.y))),
    );
    b.mouth(Vec3::new(0.0, 0.279, 0.141), 0.024, c3(0.3, 0.17, 0.12));
    b.ell(
        Bone::Tongue,
        Mat::Gloss,
        Vec3::new(0.0, 0.252, 0.134),
        Vec3::new(0.017, 0.022, 0.008),
        Quat::IDENTITY,
        |_, _| bare(c3(0.96, 0.5, 0.56)),
    );
    b.tube(
        Bone::Tail,
        Mat::Fur,
        &[
            Vec3::new(0.0, 0.07, -0.1),
            Vec3::new(0.02, 0.1, -0.16),
            Vec3::new(0.06, 0.16, -0.17),
            Vec3::new(0.1, 0.21, -0.13),
        ],
        |t| 0.022 - 0.008 * t,
        |_, _| fur(gold, 1.5),
    );
    b.spot(At::Heart, Vec3::new(-0.035, 0.15, 0.09));
    b.spot(At::Lungs, Vec3::new(0.06, 0.18, 0.08));
    b.spot(At::Paw, Vec3::new(-0.052, 0.03, 0.11));
    b.spot(At::Mouth, Vec3::new(0.0, 0.26, 0.15));
    b.spot(At::Ear, Vec3::new(-0.12, 0.31, 0.04));
    b.spot(At::Eye, Vec3::new(-0.047, 0.33, 0.12));
    b.spot(At::Head, Vec3::new(0.0, 0.39, 0.08));
    b.spot(At::Back, Vec3::new(0.05, 0.17, 0.08));
    b.spot(At::Tummy, Vec3::new(0.0, 0.11, 0.1));
    b.spot(At::Neck, Vec3::new(0.0, 0.225, 0.09));
    b.done()
}

/// Pepper: a grey tabby kitten with a white chest, socks and muzzle, an
/// "M" on the forehead, upright ears with pink insides and long whiskers.
fn kitten() -> Model {
    let mut b = B::new(Species::Kitten);
    let grey = c3(0.6, 0.6, 0.63);
    let dark = c3(0.3, 0.3, 0.33);
    let white = c3(0.97, 0.96, 0.95);
    let pink = c3(0.97, 0.66, 0.7);
    b.bone(Bone::Body, Vec3::new(0.0, 0.1, 0.0));
    b.bone(Bone::Head, Vec3::new(0.0, 0.235, 0.0));
    b.bone(Bone::Tail, Vec3::new(0.05, 0.03, -0.08));
    let stripes = move |p: Vec3| {
        let w = (p.y * 120.0 + (p.x * 35.0).sin() * 1.6 + p.z * 20.0).sin();
        sstep(0.35, 0.75, w)
    };
    let tabby = move |d: Vec3, p: Vec3| {
        let chest = sstep(0.35, 0.8, d.z) * sstep(0.1, -0.4, d.y);
        let c = mixc(grey, dark, stripes(p) * 0.75);
        fur(mixc(c, white, chest), 1.0)
    };
    b.ell(
        Bone::Body,
        Mat::Fur,
        Vec3::new(0.0, 0.125, -0.03),
        Vec3::new(0.085, 0.115, 0.09),
        Quat::IDENTITY,
        tabby,
    );
    for s in [-1.0f32, 1.0] {
        b.ell(
            Bone::Body,
            Mat::Fur,
            Vec3::new(s * 0.06, 0.06, -0.04),
            Vec3::new(0.05, 0.058, 0.075),
            Quat::IDENTITY,
            tabby,
        );
        b.ell(
            Bone::Body,
            Mat::Fur,
            Vec3::new(s * 0.07, 0.018, 0.04),
            Vec3::new(0.027, 0.02, 0.04),
            Quat::IDENTITY,
            |_, _| fur(white, 0.6),
        );
        let paw = side_bone(Bone::PawL, s);
        b.bone(paw, Vec3::new(s * 0.04, 0.15, 0.03));
        b.tube(
            paw,
            Mat::Fur,
            &[
                Vec3::new(s * 0.04, 0.15, 0.03),
                Vec3::new(s * 0.041, 0.09, 0.05),
                Vec3::new(s * 0.042, 0.03, 0.06),
            ],
            |_| 0.022,
            move |t, p| {
                fur(
                    mixc(
                        mixc(grey, dark, stripes(p) * 0.7),
                        white,
                        sstep(0.55, 0.8, t),
                    ),
                    0.8,
                )
            },
        );
        b.ell(
            paw,
            Mat::Fur,
            Vec3::new(s * 0.042, 0.02, 0.072),
            Vec3::new(0.027, 0.02, 0.03),
            Quat::IDENTITY,
            |_, _| fur(white, 0.6),
        );
        // Upright ears: rounded cones, pink inside.
        let e = side_bone(Bone::EarL, s);
        b.bone(e, Vec3::new(s * 0.065, 0.365, 0.0));
        let base = Vec3::new(s * 0.06, 0.355, 0.0);
        let mut ear = Part::new();
        {
            let k = b.k;
            let o = b.pivot[e as usize];
            let pts = [
                base,
                base + Vec3::new(s * 0.016, 0.06, 0.0),
                base + Vec3::new(s * 0.026, 0.1, -0.005),
            ]
            .map(|p| p * k - o);
            ear.tube(
                &pts,
                14,
                5,
                |t| (0.04 * (1.0 - t) + 0.004) * k,
                |t, p| {
                    let front = (p.z + o.z) / k > 0.0;
                    if front && t > 0.18 && t < 0.72 {
                        fur(mixc(pink, c3(0.98, 0.9, 0.9), 0.3), 0.3)
                    } else {
                        fur(mixc(grey, dark, 0.3), 0.8)
                    }
                },
            );
            ear.squash(Vec3::ZERO, Vec3::new(1.0, 1.0, 0.45));
        }
        b.piece(e, Mat::Fur).add(&ear);
        b.eye(
            side_bone(Bone::EyeL, s),
            Vec3::new(s * 0.046, 0.31, 0.087),
            0.031,
            c3(0.62, 0.74, 0.3),
        );
        // Puffy cheeks and the white muzzle's two puffs.
        b.ell(
            Bone::Head,
            Mat::Fur,
            Vec3::new(s * 0.072, 0.27, 0.035),
            Vec3::new(0.05, 0.04, 0.05),
            Quat::IDENTITY,
            move |d, p| {
                fur(
                    mixc(
                        mixc(grey, dark, stripes(p) * 0.5),
                        white,
                        sstep(0.3, 0.8, d.z) * 0.6,
                    ),
                    1.1,
                )
            },
        );
        b.ell(
            Bone::Head,
            Mat::Fur,
            Vec3::new(s * 0.018, 0.268, 0.093),
            Vec3::new(0.025, 0.02, 0.02),
            Quat::IDENTITY,
            |_, _| fur(white, 0.5),
        );
        for (i, dy) in [0.012f32, 0.0, -0.012].into_iter().enumerate() {
            let a = Vec3::new(s * 0.035, 0.27 + dy * 0.4, 0.105);
            let z = Vec3::new(s * (0.13 + 0.01 * i as f32), 0.275 + dy * 1.6, 0.085);
            b.tube(
                Bone::Head,
                Mat::Plain,
                &[a, (a + z) * 0.5 + Vec3::new(0.0, 0.004, 0.005), z],
                |_| 0.0011,
                |_, _| bare(c3(0.98, 0.98, 0.98)),
            );
        }
    }
    b.ell(
        Bone::Head,
        Mat::Fur,
        Vec3::new(0.0, 0.3, 0.015),
        Vec3::new(0.112, 0.094, 0.09),
        Quat::IDENTITY,
        move |d, p| {
            // The "M": dark lines up the forehead.
            let forehead = sstep(0.25, 0.5, d.y) * sstep(0.0, 0.4, d.z);
            let m = sstep(0.4, 0.8, (p.x * 160.0).cos()) * forehead;
            let face = sstep(0.55, 0.9, d.z) * sstep(0.1, -0.5, d.y);
            let c = mixc(
                mixc(
                    grey,
                    dark,
                    (stripes(p) * 0.5 * (1.0 - forehead)).max(m * 0.85),
                ),
                white,
                face * 0.7,
            );
            fur(c, 1.0)
        },
    );
    b.ell(
        Bone::Head,
        Mat::Fur,
        Vec3::new(0.0, 0.253, 0.085),
        Vec3::new(0.02, 0.015, 0.018),
        Quat::IDENTITY,
        |_, _| fur(white, 0.5),
    );
    b.ell(
        Bone::Head,
        Mat::Gloss,
        Vec3::new(0.0, 0.283, 0.104),
        Vec3::new(0.012, 0.008, 0.008),
        Quat::IDENTITY,
        |_, _| bare(c3(0.93, 0.55, 0.6)),
    );
    b.mouth(Vec3::new(0.0, 0.276, 0.106), 0.017, c3(0.42, 0.3, 0.3));
    b.tube(
        Bone::Tail,
        Mat::Fur,
        &[
            Vec3::new(0.05, 0.03, -0.08),
            Vec3::new(0.11, 0.02, -0.02),
            Vec3::new(0.13, 0.03, 0.05),
            Vec3::new(0.11, 0.05, 0.1),
        ],
        |_| 0.017,
        move |t, _| fur(if (t * 9.0).fract() < 0.45 { dark } else { grey }, 1.2),
    );
    b.spot(At::Heart, Vec3::new(-0.03, 0.14, 0.08));
    b.spot(At::Lungs, Vec3::new(0.05, 0.17, 0.07));
    b.spot(At::Paw, Vec3::new(-0.042, 0.025, 0.09));
    b.spot(At::Mouth, Vec3::new(0.0, 0.265, 0.11));
    b.spot(At::Ear, Vec3::new(-0.08, 0.4, 0.0));
    b.spot(At::Eye, Vec3::new(-0.045, 0.31, 0.11));
    b.spot(At::Head, Vec3::new(0.0, 0.37, 0.06));
    b.spot(At::Back, Vec3::new(0.05, 0.16, 0.07));
    b.spot(At::Tummy, Vec3::new(0.0, 0.1, 0.09));
    b.spot(At::Neck, Vec3::new(0.0, 0.215, 0.08));
    b.done()
}

/// Clover: a round chestnut Holland lop with long soft ears hanging beside
/// her puffy cream cheeks, a twitchy pink nose.
fn bunny() -> Model {
    let mut b = B::new(Species::Bunny);
    let brown = c3(0.74, 0.52, 0.33);
    let cream = c3(0.96, 0.88, 0.74);
    let ear = c3(0.66, 0.45, 0.29);
    let pink = c3(0.95, 0.66, 0.68);
    b.bone(Bone::Body, Vec3::new(0.0, 0.08, 0.0));
    b.bone(Bone::Head, Vec3::new(0.0, 0.18, 0.03));
    b.bone(Bone::Tail, Vec3::new(0.0, 0.08, -0.15));
    let coat = move |d: Vec3, _p: Vec3| {
        fur(
            mixc(brown, cream, sstep(0.3, 0.8, d.z) * sstep(0.0, -0.6, d.y)),
            1.0,
        )
    };
    b.ell(
        Bone::Body,
        Mat::Fur,
        Vec3::new(0.0, 0.105, -0.04),
        Vec3::new(0.115, 0.105, 0.13),
        Quat::IDENTITY,
        coat,
    );
    for s in [-1.0f32, 1.0] {
        b.ell(
            Bone::Body,
            Mat::Fur,
            Vec3::new(s * 0.08, 0.06, -0.06),
            Vec3::new(0.055, 0.06, 0.09),
            Quat::IDENTITY,
            coat,
        );
        b.ell(
            Bone::Body,
            Mat::Fur,
            Vec3::new(s * 0.078, 0.02, 0.05),
            Vec3::new(0.03, 0.02, 0.06),
            Quat::IDENTITY,
            |_, _| fur(cream, 0.6),
        );
        let paw = side_bone(Bone::PawL, s);
        b.bone(paw, Vec3::new(s * 0.04, 0.09, 0.06));
        b.tube(
            paw,
            Mat::Fur,
            &[
                Vec3::new(s * 0.04, 0.09, 0.06),
                Vec3::new(s * 0.042, 0.03, 0.09),
            ],
            |_| 0.027,
            |_, _| fur(cream, 0.8),
        );
        b.ell(
            paw,
            Mat::Fur,
            Vec3::new(s * 0.042, 0.017, 0.1),
            Vec3::new(0.022, 0.016, 0.03),
            Quat::IDENTITY,
            |_, _| fur(cream, 0.6),
        );
        // The lop ears: from the crown, hanging down beside the cheeks.
        let e = side_bone(Bone::EarL, s);
        b.bone(e, Vec3::new(s * 0.07, 0.315, 0.04));
        b.ell(
            e,
            Mat::Fur,
            Vec3::new(s * 0.112, 0.235, 0.06),
            Vec3::new(0.034, 0.1, 0.03),
            Quat::from_rotation_z(s * 0.1),
            move |d, _| {
                if d.x * s < -0.55 {
                    fur(pink, 0.2)
                } else {
                    fur(ear, 1.1)
                }
            },
        );
        b.eye(
            side_bone(Bone::EyeL, s),
            Vec3::new(s * 0.056, 0.262, 0.12),
            0.028,
            c3(0.42, 0.25, 0.13),
        );
        b.ell(
            Bone::Head,
            Mat::Fur,
            Vec3::new(s * 0.048, 0.212, 0.112),
            Vec3::new(0.046, 0.038, 0.036),
            Quat::IDENTITY,
            |_, _| fur(cream, 0.8),
        );
    }
    b.ell(
        Bone::Head,
        Mat::Fur,
        Vec3::new(0.0, 0.245, 0.06),
        Vec3::new(0.104, 0.094, 0.094),
        Quat::IDENTITY,
        |d, _| {
            fur(
                mixc(
                    brown,
                    cream,
                    sstep(0.6, 0.95, d.z) * sstep(0.0, -0.6, d.y) * 0.8,
                ),
                1.0,
            )
        },
    );
    b.ell(
        Bone::Head,
        Mat::Fur,
        Vec3::new(0.0, 0.322, 0.05),
        Vec3::new(0.05, 0.02, 0.036),
        Quat::IDENTITY,
        |_, _| fur(brown, 1.0),
    );
    b.ell(
        Bone::Head,
        Mat::Gloss,
        Vec3::new(0.0, 0.232, 0.15),
        Vec3::new(0.012, 0.009, 0.007),
        Quat::IDENTITY,
        |_, _| bare(c3(0.9, 0.55, 0.58)),
    );
    b.mouth(Vec3::new(0.0, 0.226, 0.15), 0.016, c3(0.45, 0.3, 0.26));
    b.ell(
        Bone::Tail,
        Mat::Fur,
        Vec3::new(0.0, 0.09, -0.165),
        Vec3::splat(0.035),
        Quat::IDENTITY,
        |_, _| fur(c3(0.98, 0.97, 0.95), 1.4),
    );
    b.spot(At::Heart, Vec3::new(-0.04, 0.1, 0.09));
    b.spot(At::Lungs, Vec3::new(0.05, 0.12, 0.08));
    b.spot(At::Paw, Vec3::new(-0.042, 0.02, 0.12));
    b.spot(At::Mouth, Vec3::new(0.0, 0.215, 0.15));
    b.spot(At::Ear, Vec3::new(-0.115, 0.22, 0.08));
    b.spot(At::Eye, Vec3::new(-0.056, 0.262, 0.14));
    b.spot(At::Head, Vec3::new(0.0, 0.31, 0.11));
    b.spot(At::Back, Vec3::new(0.08, 0.15, 0.04));
    b.spot(At::Tummy, Vec3::new(0.0, 0.09, 0.09));
    b.spot(At::Neck, Vec3::new(0.0, 0.17, 0.1));
    b.done()
}

/// Peanut: a round tricolour guinea pig (white, ginger and black patches),
/// tiny petal ears, bright black eyes and little pink feet.
fn guinea_pig() -> Model {
    let mut b = B::new(Species::GuineaPig);
    let white = c3(0.97, 0.95, 0.91);
    let ginger = c3(0.9, 0.56, 0.26);
    let black = c3(0.16, 0.13, 0.12);
    let choc = c3(0.4, 0.26, 0.17);
    let pink = c3(0.95, 0.68, 0.66);
    b.bone(Bone::Body, Vec3::new(0.0, 0.05, 0.0));
    b.bone(Bone::Head, Vec3::new(0.0, 0.1, 0.03));
    let patches = move |p: Vec3| {
        // Ginger over the left of the face and the shoulders, a dark
        // chocolate patch round the right eye (dark, but the eye still
        // shows), black over the rump, white down the middle.
        if p.x.abs() < 0.018 && p.z > 0.03 {
            white
        } else if p.z < -0.08 && p.x > -0.02 {
            black
        } else if p.x > 0.022 && p.z > 0.07 && p.y > 0.105 {
            choc
        } else if p.z > -0.04 && p.x < 0.0 || (p.z < -0.02 && p.x < -0.02) {
            ginger
        } else {
            white
        }
    };
    b.ell(
        Bone::Body,
        Mat::Fur,
        Vec3::new(0.0, 0.085, -0.05),
        Vec3::new(0.11, 0.085, 0.14),
        Quat::IDENTITY,
        move |_, p| fur(patches(p), 1.0),
    );
    b.ell(
        Bone::Head,
        Mat::Fur,
        Vec3::new(0.0, 0.11, 0.07),
        Vec3::new(0.09, 0.08, 0.082),
        Quat::IDENTITY,
        move |_, p| fur(patches(p), 0.9),
    );
    for s in [-1.0f32, 1.0] {
        let e = side_bone(Bone::EarL, s);
        b.bone(e, Vec3::new(s * 0.068, 0.172, 0.05));
        b.ell(
            e,
            Mat::Fur,
            Vec3::new(s * 0.082, 0.165, 0.05),
            Vec3::new(0.026, 0.02, 0.012),
            Quat::from_rotation_z(s * -0.5) * Quat::from_rotation_y(s * 0.4),
            move |d, _| {
                if d.z > 0.3 {
                    fur(pink, 0.1)
                } else {
                    fur(if s > 0.0 { choc } else { ginger }, 0.35)
                }
            },
        );
        b.eye(
            side_bone(Bone::EyeL, s),
            Vec3::new(s * 0.05, 0.13, 0.126),
            0.024,
            c3(0.12, 0.07, 0.05),
        );
        let paw = side_bone(Bone::PawL, s);
        b.bone(paw, Vec3::new(s * 0.045, 0.03, 0.09));
        b.ell(
            paw,
            Mat::Plain,
            Vec3::new(s * 0.046, 0.007, 0.1),
            Vec3::new(0.013, 0.007, 0.015),
            Quat::IDENTITY,
            |_, _| bare(pink),
        );
        b.ell(
            Bone::Head,
            Mat::Fur,
            Vec3::new(s * 0.03, 0.092, 0.135),
            Vec3::new(0.028, 0.022, 0.02),
            Quat::IDENTITY,
            move |_, p| fur(patches(p), 0.6),
        );
    }
    b.ell(
        Bone::Head,
        Mat::Gloss,
        Vec3::new(0.0, 0.1, 0.152),
        Vec3::new(0.013, 0.009, 0.007),
        Quat::IDENTITY,
        |_, _| bare(c3(0.85, 0.52, 0.52)),
    );
    b.mouth(Vec3::new(0.0, 0.094, 0.153), 0.014, c3(0.4, 0.28, 0.25));
    b.spot(At::Heart, Vec3::new(-0.04, 0.06, 0.1));
    b.spot(At::Lungs, Vec3::new(0.05, 0.07, 0.1));
    b.spot(At::Paw, Vec3::new(-0.046, 0.01, 0.13));
    b.spot(At::Mouth, Vec3::new(0.0, 0.085, 0.16));
    b.spot(At::Ear, Vec3::new(-0.085, 0.17, 0.06));
    b.spot(At::Eye, Vec3::new(-0.05, 0.13, 0.14));
    b.spot(At::Head, Vec3::new(0.0, 0.18, 0.08));
    b.spot(At::Back, Vec3::new(0.07, 0.13, 0.0));
    b.spot(At::Tummy, Vec3::new(0.0, 0.05, 0.11));
    b.spot(At::Neck, Vec3::new(0.0, 0.07, 0.13));
    b.done()
}

/// Sunny: a round butter-yellow Pekin duckling, all fluffy down, with a
/// soft orange bill, little wings and webbed feet.
fn duckling() -> Model {
    let mut b = B::new(Species::Duckling);
    let yellow = c3(1.0, 0.86, 0.38);
    let pale = c3(1.0, 0.94, 0.66);
    let orange = c3(1.0, 0.6, 0.2);
    b.bone(Bone::Body, Vec3::new(0.0, 0.04, 0.0));
    b.bone(Bone::Head, Vec3::new(0.0, 0.14, 0.02));
    b.bone(Bone::Tail, Vec3::new(0.0, 0.09, -0.09));
    b.ell(
        Bone::Body,
        Mat::Fur,
        Vec3::new(0.0, 0.08, -0.02),
        Vec3::new(0.08, 0.075, 0.095),
        Quat::IDENTITY,
        |d, _| {
            fur(
                mixc(yellow, pale, sstep(0.2, 0.8, d.z) * sstep(0.2, -0.6, d.y)),
                1.0,
            )
        },
    );
    b.ell(
        Bone::Tail,
        Mat::Fur,
        Vec3::new(0.0, 0.11, -0.11),
        Vec3::new(0.028, 0.024, 0.03),
        Quat::from_rotation_x(-0.6),
        |_, _| fur(yellow, 1.4),
    );
    for s in [-1.0f32, 1.0] {
        let w = side_bone(Bone::WingL, s);
        b.bone(w, Vec3::new(s * 0.07, 0.115, 0.0));
        b.ell(
            w,
            Mat::Fur,
            Vec3::new(s * 0.08, 0.085, -0.015),
            Vec3::new(0.022, 0.045, 0.06),
            Quat::from_rotation_z(s * 0.25),
            |_, _| fur(yellow, 1.2),
        );
        b.ell(
            Bone::Body,
            Mat::Plain,
            Vec3::new(s * 0.035, 0.006, 0.055),
            Vec3::new(0.03, 0.006, 0.036),
            Quat::from_rotation_y(s * -0.3),
            |_, _| bare(orange),
        );
        b.tube(
            Bone::Body,
            Mat::Plain,
            &[
                Vec3::new(s * 0.03, 0.03, 0.02),
                Vec3::new(s * 0.033, 0.006, 0.035),
            ],
            |_| 0.006,
            |_, _| bare(orange),
        );
        b.eye(
            side_bone(Bone::EyeL, s),
            Vec3::new(s * 0.035, 0.215, 0.085),
            0.02,
            c3(0.14, 0.09, 0.06),
        );
        b.ell(
            Bone::Head,
            Mat::Fur,
            Vec3::new(s * 0.045, 0.188, 0.05),
            Vec3::new(0.03, 0.026, 0.03),
            Quat::IDENTITY,
            |_, _| fur(pale, 1.2),
        );
    }
    b.ell(
        Bone::Head,
        Mat::Fur,
        Vec3::new(0.0, 0.2, 0.03),
        Vec3::new(0.07, 0.068, 0.066),
        Quat::IDENTITY,
        |d, _| fur(mixc(yellow, pale, sstep(0.5, 0.9, d.z) * 0.4), 1.0),
    );
    // A fluffy tuft on top.
    b.ell(
        Bone::Head,
        Mat::Fur,
        Vec3::new(0.0, 0.262, 0.02),
        Vec3::new(0.022, 0.016, 0.02),
        Quat::IDENTITY,
        |_, _| fur(yellow, 1.8),
    );
    b.ell(
        Bone::Head,
        Mat::Plain,
        Vec3::new(0.0, 0.183, 0.1),
        Vec3::new(0.036, 0.012, 0.036),
        Quat::from_rotation_x(0.12),
        |d, _| bare(mixc(orange, c3(1.0, 0.72, 0.35), sstep(0.0, 0.8, d.y))),
    );
    b.ell(
        Bone::Head,
        Mat::Plain,
        Vec3::new(0.0, 0.172, 0.094),
        Vec3::new(0.03, 0.009, 0.03),
        Quat::IDENTITY,
        |_, _| bare(dadtainment_sdk::shade(orange, 0.85)),
    );
    b.spot(At::Heart, Vec3::new(-0.03, 0.07, 0.07));
    b.spot(At::Lungs, Vec3::new(0.035, 0.08, 0.07));
    b.spot(At::Paw, Vec3::new(-0.035, 0.01, 0.09));
    b.spot(At::Mouth, Vec3::new(0.0, 0.178, 0.13));
    b.spot(At::Ear, Vec3::new(-0.06, 0.21, 0.05));
    b.spot(At::Eye, Vec3::new(-0.034, 0.215, 0.1));
    b.spot(At::Head, Vec3::new(0.0, 0.25, 0.06));
    b.spot(At::Back, Vec3::new(0.06, 0.1, 0.03));
    b.spot(At::Tummy, Vec3::new(0.0, 0.06, 0.08));
    b.spot(At::Neck, Vec3::new(0.0, 0.14, 0.07));
    b.done()
}

// ---- built once: meshes and materials ----------------------------------------------

/// Every animal's meshes and materials in one look, built once (the first
/// time the look is chosen).
pub struct Zoo {
    pub style: Style,
    pub models: Vec<Model>,
    meshes: Vec<Vec<(Bone, Mat, MeshId)>>,
    worn: Vec<Vec<(Worn, Bone, Mat, MeshId)>>,
    pub fur: Vec<MaterialId>,
    eye: MaterialId,
    gloss: MaterialId,
    shine: MaterialId,
    plain: MaterialId,
    toon: MaterialId,
    flat: MaterialId,
    /// Shells built into the meshes, and drawn at this tier.
    pub shells: u32,
    pub active: u32,
    /// Pet Paradise's distant animals (`Zoo::paradise`): lighter models
    /// with no outline and no fur shells, swapped in by distance
    /// (`Pet3::set_far`). Empty for the visits.
    far: Vec<Vec<(Bone, Mat, MeshId)>>,
}

/// Pet Paradise's levels of detail: the animals near the camera, and far.
pub const NEAR_DETAIL: f32 = 0.5;
pub const FAR_DETAIL: f32 = 0.2;
/// The fur shells Pet Paradise's near animals are built with (Fluffy).
pub const PARADISE_SHELLS: u32 = 4;

/// The model of `sp` in `style` at the current level of detail.
pub fn build_in(style: Style, sp: Species) -> Model {
    if style == Style::Cosy {
        crate::cosy::build(sp)
    } else {
        build(sp)
    }
}

impl Zoo {
    pub fn new(ctx: &mut Ctx, style: Style, shells: u32) -> Zoo {
        let models: Vec<Model> = Species::ALL
            .into_iter()
            .map(|sp| build_in(style, sp))
            .collect();
        Zoo::from_models(ctx, style, shells, models)
    }

    /// Pet Paradise's animals: lighter models for the open meadow (many
    /// at once, smaller on screen), and lighter still for the distance.
    pub fn paradise(ctx: &mut Ctx, style: Style) -> Zoo {
        let models: Vec<Model> = Species::ALL
            .into_iter()
            .map(|sp| crate::mesh::with_detail(NEAR_DETAIL, || build_in(style, sp)))
            .collect();
        let mut zoo = Zoo::from_models(ctx, style, PARADISE_SHELLS, models);
        zoo.far = Species::ALL
            .into_iter()
            .map(|sp| {
                far_model(style, sp)
                    .pieces
                    .iter()
                    .map(|(bone, mat, part)| (*bone, *mat, ctx.mesh3d(&part.mesh())))
                    .collect()
            })
            .collect();
        zoo
    }

    fn from_models(ctx: &mut Ctx, style: Style, shells: u32, models: Vec<Model>) -> Zoo {
        let shells = if style == Style::Cosy { 0 } else { shells };
        let mut meshes = Vec::new();
        let mut worn = Vec::new();
        for m in &models {
            let mut v = Vec::new();
            for (bone, mat, part) in &m.pieces {
                let mesh = if *mat == Mat::Fur {
                    part.shelled(shells)
                } else {
                    part.mesh()
                };
                v.push((*bone, *mat, ctx.mesh3d(&mesh)));
            }
            meshes.push(v);
            worn.push(
                m.worn
                    .iter()
                    .map(|(w, b, mat, part)| (*w, *b, *mat, ctx.mesh3d(&part.mesh())))
                    .collect(),
            );
        }
        let mut furs = Vec::new();
        if style == Style::Fluffy {
            for sp in Species::ALL {
                let params = fur_params(sp, shells, shells);
                let mat = ShaderMat {
                    alpha: Alpha::Mask(0.5),
                    vertex: true,
                    params: &params,
                    ..ShaderMat::new(ShaderSrc::Asset("shaders/fur.wgsl"))
                };
                furs.push(ctx.shader_material(&mat));
            }
        }
        let eye = ctx.material3d(&Pbr {
            roughness: 0.06,
            reflectance: 0.9,
            ..Pbr::default()
        });
        let gloss = ctx.material3d(&Pbr {
            roughness: 0.28,
            reflectance: 0.6,
            ..Pbr::default()
        });
        let shine = ctx.material3d(&Pbr::glow(Color::WHITE, 3.0));
        let plain = ctx.material3d(&Pbr {
            roughness: 0.55,
            reflectance: 0.4,
            ..Pbr::default()
        });
        let toon = crate::cosy::toon_material(ctx);
        let flat = crate::cosy::flat_material(ctx);
        Zoo {
            style,
            models,
            meshes,
            worn,
            fur: furs,
            eye,
            gloss,
            shine,
            plain,
            toon,
            flat,
            shells,
            active: shells,
            far: Vec::new(),
        }
    }

    pub fn model(&self, sp: Species) -> &Model {
        &self.models[sp as usize]
    }

    fn material(&self, sp: Species, m: Mat) -> MaterialId {
        match m {
            Mat::Fur => self.fur[sp as usize],
            Mat::Eye => self.eye,
            Mat::Gloss => self.gloss,
            Mat::Shine => self.shine,
            Mat::Plain => self.plain,
            Mat::Toon | Mat::Soft => self.toon,
            Mat::Ink | Mat::Hull => self.flat,
        }
    }

    /// The quality tier's shells (the animals send them each frame).
    pub fn set_shells(&mut self, active: u32) {
        self.active = active.min(self.shells);
    }
}

/// A distant Pet Paradise animal: lighter, with no outline hull and no
/// fur shells, its parts merged at rest into one mesh per material on the
/// root (a few draws; far off, its hops, turns and bounces still show,
/// the ear twitches and blinks are too small to see).
pub fn far_model(style: Style, sp: Species) -> Model {
    let mut m = crate::mesh::with_detail(FAR_DETAIL, || build_in(style, sp));
    let mut merged: Vec<(Bone, Mat, Part)> = Vec::new();
    for (bone, mat, part) in m.pieces.drain(..) {
        if mat == Mat::Hull {
            continue;
        }
        let mut p = part;
        let o = m.pivot[bone as usize];
        for q in p.m.pos.iter_mut() {
            *q = (Vec3::from(*q) + o).to_array();
        }
        match merged.iter_mut().find(|(_, mm, _)| *mm == mat) {
            Some((_, _, all)) => all.add(&p),
            None => merged.push((Bone::Root, mat, p)),
        }
    }
    m.pieces = merged;
    m
}

fn fluff(sp: Species) -> f32 {
    match sp {
        Species::Duckling | Species::GuineaPig => 1.0,
        _ => 0.6,
    }
}

fn fur_params(sp: Species, active: u32, total: u32) -> [[f32; 4]; 8] {
    let (len, tip, density, rim) = sp.coat();
    [
        [1.0, 1.0, 1.0, len],
        [tip[0], tip[1], tip[2], density],
        [active as f32, total as f32, 0.0, fluff(sp)],
        [rim[0], rim[1], rim[2], 0.9],
        [0.0, -0.35, 0.0, 0.0],
        [0.0; 4],
        [0.0; 4],
        [0.0; 4],
    ]
}

// ---- one animal on stage -----------------------------------------------------------

/// What an animal is doing (one at a time; the idle life goes on under it).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Idle,
    /// A happy bounce and wag.
    Happy,
    /// The step's finale, its own way: the puppy's shake, the kitten's
    /// slow blink and purr, the bunny's binky, the guinea pig's popcorn
    /// hops, the duckling's flap.
    Special,
    /// The kitten's pounce at the feather.
    Pounce,
    /// Hopping along (arriving, leaving, fetching): x per second.
    Hop(f32),
    /// A little reaction (react.rs picks which, never the same twice in a
    /// row).
    Do(Move),
}

/// The animals' little reactions, each a short gentle one-off. Each
/// animal plays them its own way (the duckling's nod is a head bob, the
/// bunny's thump a foot thump...).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Move {
    /// A happy wiggle side to side.
    Wiggle,
    /// Leans into the hand, eyes closed.
    Nuzzle,
    /// A happy spin on the spot.
    Spin,
    /// Giggly squirms (tickled).
    Giggle,
    /// A back foot thumping (the scratchy-spot kick).
    Thump,
    /// A little sneeze (bubbles!).
    Sneeze,
    /// A long stretch and a yawn.
    Stretch,
    /// Rolls over to one side and back (puppies and kittens).
    Roll,
    /// A curious head tilt one way, then the other.
    Peek,
    /// Quick happy nods (the duckling's head bob).
    Nod,
    /// Batting with the front paws (the feather).
    Swat,
    /// A contented flop: everything relaxes.
    Flop,
    /// A shake from nose to tail.
    Shake,
    /// A lick (a little tongue).
    Lick,
    /// A chirp with a tiny hop (a wheek, a peep).
    Chirp,
    /// A play bow: front down, tail up.
    Bow,
    /// A slow blink (a cat's "I love you").
    Blink,
    /// Fluffs up its fur or feathers.
    Fluff,
    /// A happy hop on the spot.
    Hop,
}

impl Move {
    pub fn secs(self) -> f32 {
        match self {
            Move::Spin => 0.9,
            Move::Nuzzle | Move::Peek => 1.1,
            Move::Stretch | Move::Roll => 1.3,
            Move::Flop => 1.4,
            Move::Chirp | Move::Swat | Move::Hop => 0.6,
            Move::Sneeze => 0.7,
            Move::Bow | Move::Blink => 1.0,
            _ => 0.85,
        }
    }
}

pub struct Pet3 {
    pub sp: Species,
    /// A Cosy bean (head and body in one): it moves as one, squishier.
    cosy: bool,
    pub root: Node,
    bones: [Node; BONES],
    pivot: [Vec3; BONES],
    pub pos: Vec3,
    pub yaw: f32,
    pub scale: f32,
    t: f32,
    act: Act,
    act_t: f32,
    /// Smoothed feelings, 0..1.
    pub bliss: f32,
    pub joy: f32,
    pub munch: f32,
    pub paw: f32,
    pub wet: f32,
    pub mud: f32,
    pub suds: f32,
    /// What it looks at (world), if anything.
    pub look: Option<Vec3>,
    head_yaw: f32,
    head_pitch: f32,
    tilt: f32,
    tilt_want: f32,
    blink: f32,
    next_blink: f32,
    twitch: f32,
    next_twitch: f32,
    /// Hands near it (world, radius) for the fur.
    pub hands: [Option<Vec3>; 2],
    /// Leaning into a hand: -1 (towards the screen's left) .. 1.
    pub lean: f32,
    /// Pushing its head into a hand, 0..1.
    pub nuzzle: f32,
    /// Extra tail wagging (faster pats, faster wags), 0..2.
    pub wag: f32,
    /// A gentle purr, 0..1.
    pub purr: f32,
    /// A dip with each beat of a pat or a stroke (decays by itself).
    bob: f32,
    wag_phase: f32,
    /// The pieces' nodes near and far (Pet Paradise's levels of detail;
    /// `far` is empty for the visits).
    near: Vec<Node>,
    far: Vec<Node>,
    is_far: bool,
}

/// A reaction's contribution to the pose.
#[derive(Clone, Copy, Debug)]
struct Extra {
    lift: f32,
    /// Head nod (radians, + down) and tilt.
    pitch: f32,
    tilt: f32,
    /// The body's roll, turn and bow (radians).
    roll: f32,
    yaw: f32,
    bow: f32,
    /// Height and width scales.
    squash: f32,
    wide: f32,
    /// Eyes shut, 0..1.
    shut: f32,
    paw: [f32; 2],
    tongue: bool,
    /// Ears relaxed down, 0..1.
    droop: f32,
    wag: f32,
    flap: f32,
    /// A spin of the whole animal (radians).
    spin: f32,
}

impl Default for Extra {
    fn default() -> Self {
        Extra {
            lift: 0.0,
            pitch: 0.0,
            tilt: 0.0,
            roll: 0.0,
            yaw: 0.0,
            bow: 0.0,
            squash: 1.0,
            wide: 1.0,
            shut: 0.0,
            paw: [0.0; 2],
            tongue: false,
            droop: 0.0,
            wag: 0.0,
            flap: 0.0,
            spin: 0.0,
        }
    }
}

/// How a reaction moves the animal at `a` seconds into it (`len` long):
/// eased in and out (no snaps), each animal its own way.
fn extra(m: Move, sp: Species, a: f32, len: f32, lean: f32) -> Extra {
    use std::f32::consts::{PI, TAU};
    let e = (a / len).clamp(0.0, 1.0);
    let env = (PI * e).sin();
    let side = if lean < -0.05 { -1.0 } else { 1.0 };
    let mut x = Extra::default();
    match m {
        Move::Wiggle => {
            x.roll = (a * 17.0).sin() * 0.13 * env;
            x.wag = 2.0;
            x.lift = (a * 17.0).sin().abs() * 0.01 * env;
        }
        Move::Nuzzle => {
            x.bow = 0.1 * env;
            x.roll = -side * 0.1 * env;
            x.pitch = 0.18 * env;
            x.shut = sstep(0.2, 0.5, env);
            x.wag = 0.8;
        }
        Move::Spin => {
            let k = e * e * (3.0 - 2.0 * e);
            x.spin = TAU * k * if sp == Species::Duckling { -1.0 } else { 1.0 };
            x.lift = env * 0.035;
            x.wag = 2.0;
        }
        Move::Giggle => {
            x.squash = 1.0 + 0.06 * (a * 26.0).sin() * env;
            x.tilt = 0.18 * (a * 8.0).sin() * env;
            x.roll = 0.06 * (a * 13.0).sin() * env;
            x.shut = sstep(0.1, 0.4, env);
            x.flap = env;
            x.wag = 2.5;
        }
        Move::Thump => {
            // The back foot; the stubby rig thumps a front paw instead.
            let k = if sp == Species::Bunny { 0 } else { 1 };
            x.paw[k] = (a * 15.0).sin().max(0.0) * env;
            x.roll = side * 0.07 * env;
            x.shut = 0.6 * env;
        }
        Move::Sneeze => {
            let (wind, out) = (
                sstep(0.0, 0.35, a),
                sstep(0.35, 0.45, a) * (1.0 - sstep(0.45, 0.7, a)),
            );
            x.pitch = -0.22 * wind * (1.0 - sstep(0.35, 0.4, a)) + 0.3 * out;
            x.squash = 1.0 - 0.06 * out;
            x.shut = out;
        }
        Move::Stretch => {
            x.squash = 1.0 + 0.09 * env;
            x.pitch = -0.22 * env;
            x.shut = sstep(0.3, 0.6, env);
            x.paw = [0.4 * env, 0.4 * env];
        }
        Move::Roll => {
            let k = if matches!(sp, Species::Puppy | Species::Kitten) {
                0.42
            } else {
                0.18
            };
            x.roll = side * k * env;
            x.paw = [0.6 * env, 0.6 * env];
            x.shut = 0.5 * env;
            x.wag = 2.0;
        }
        Move::Peek => {
            x.tilt = 0.32 * (e * TAU).sin();
            x.pitch = -0.05 * env;
        }
        Move::Nod => {
            let k = if sp == Species::Duckling { 0.24 } else { 0.14 };
            x.pitch = k * (a * 14.0).sin().abs() * env;
            x.wag = 1.0;
        }
        Move::Swat => {
            let s = (a * 16.0).sin();
            x.paw = [s.max(0.0) * env, (-s).max(0.0) * env];
            x.bow = 0.08 * env;
            x.flap = env;
        }
        Move::Flop => {
            x.squash = 1.0 - 0.07 * env;
            x.wide = 1.0 + 0.03 * env;
            x.droop = env;
            x.shut = sstep(0.2, 0.5, env);
            x.roll = side * 0.05 * env;
        }
        Move::Shake => {
            x.yaw = (a * 24.0).sin() * 0.16 * (1.0 - e);
            x.flap = 1.0 - e;
            x.shut = 0.7 * env;
        }
        Move::Lick => {
            x.tongue = env > 0.25;
            x.pitch = -0.1 * env;
            x.shut = 0.4 * env;
        }
        Move::Chirp => {
            x.lift = env * 0.035;
            x.flap = env;
            x.pitch = -0.12 * env;
        }
        Move::Bow => {
            x.bow = 0.22 * env;
            x.pitch = -0.12 * env;
            x.wag = 2.5;
            x.paw = [0.3 * env, 0.3 * env];
        }
        Move::Blink => {
            x.shut = sstep(0.25, 0.4, e) * (1.0 - sstep(0.6, 0.75, e));
            x.tilt = 0.1 * env;
        }
        Move::Fluff => {
            x.wide = 1.0 + 0.09 * env;
            x.squash = 1.0 + 0.04 * env;
            x.flap = 0.6 * env;
            x.shut = 0.5 * env;
        }
        Move::Hop => {
            x.lift = env * 0.05;
            x.squash = 1.0 + 0.05 * (e * TAU).sin();
            x.wag = 1.5;
        }
    }
    x
}

impl Pet3 {
    pub fn spawn(ctx: &mut Ctx, zoo: &Zoo, sp: Species, pos: Vec3, yaw: f32, scale: f32) -> Pet3 {
        let model = zoo.model(sp);
        let root = ctx.spawn3d(
            None,
            None,
            None,
            Tf3 {
                pos,
                rot: Quat::from_rotation_y(yaw),
                scale: Vec3::splat(scale),
            },
        );
        let mut bones = [root; BONES];
        for b in Bone::ALL.into_iter().skip(1) {
            let parent = bones[b.parent().unwrap() as usize];
            let local = model.pivot[b as usize]
                - b.parent().map_or(Vec3::ZERO, |p| model.pivot[p as usize]);
            bones[b as usize] = ctx.spawn3d(None, None, Some(parent), Tf3::at_v(local));
        }
        let mut near = Vec::new();
        for (bone, mat, mesh) in &zoo.meshes[sp as usize] {
            let flags = if matches!(
                mat,
                Mat::Shine | Mat::Toon | Mat::Soft | Mat::Ink | Mat::Hull
            ) {
                op::NODEF_VISIBLE
            } else {
                op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW
            };
            near.push(ctx.spawn3d_with(
                Some(*mesh),
                Some(zoo.material(sp, *mat)),
                Some(bones[*bone as usize]),
                Tf3::IDENTITY,
                flags,
                1,
            ));
        }
        // Pet Paradise: the distant model too, hidden until it's far.
        let mut far = Vec::new();
        if let Some(pieces) = zoo.far.get(sp as usize) {
            for (bone, mat, mesh) in pieces {
                far.push(ctx.spawn3d_with(
                    Some(*mesh),
                    Some(zoo.material(sp, *mat)),
                    Some(bones[*bone as usize]),
                    Tf3::IDENTITY,
                    0,
                    1,
                ));
            }
        }
        let seed = sp as usize as f32 * 1.37 + pos.x * 3.1;
        Pet3 {
            sp,
            cosy: zoo.style == Style::Cosy,
            root,
            bones,
            pivot: model.pivot,
            pos,
            yaw,
            scale,
            t: seed,
            act: Act::Idle,
            act_t: 0.0,
            bliss: 0.0,
            joy: 0.3,
            munch: 0.0,
            paw: 0.0,
            wet: 0.0,
            mud: 0.0,
            suds: 0.0,
            look: None,
            head_yaw: 0.0,
            head_pitch: 0.0,
            tilt: 0.0,
            tilt_want: 0.0,
            blink: 0.0,
            next_blink: 1.5 + seed.fract() * 2.0,
            twitch: 0.0,
            next_twitch: 2.0,
            hands: [None; 2],
            lean: 0.0,
            nuzzle: 0.0,
            wag: 0.0,
            purr: 0.0,
            bob: 0.0,
            wag_phase: seed,
            near,
            far,
            is_far: false,
        }
    }

    /// Pet Paradise: shows the distant model (true) or the near one.
    pub fn set_far(&mut self, ctx: &mut Ctx, far: bool) {
        if far == self.is_far || self.far.is_empty() {
            return;
        }
        self.is_far = far;
        for n in &self.near {
            ctx.set_visible(*n, !far);
        }
        for n in &self.far {
            ctx.set_visible(*n, far);
        }
    }

    pub fn is_far(&self) -> bool {
        self.is_far
    }

    /// One beat of the player's rhythm: a little dip of the head.
    pub fn beat(&mut self, k: f32) {
        self.bob = self.bob.max(k.clamp(0.0, 1.0));
    }

    pub fn despawn(self, ctx: &mut Ctx) {
        ctx.despawn(self.root);
    }

    pub fn act(&self) -> Act {
        self.act
    }

    pub fn play(&mut self, act: Act) {
        self.act = act;
        self.act_t = 0.0;
    }

    /// A spot on it, in the world, now.
    pub fn spot(&self, zoo: &Zoo, at: At) -> Vec3 {
        self.world(zoo.model(self.sp).spot(at))
    }

    pub fn world(&self, local: Vec3) -> Vec3 {
        self.pos + Quat::from_rotation_y(self.yaw) * (local * self.scale)
    }

    /// One frame: poses the rig and sets its fur's params.
    pub fn update(&mut self, ctx: &mut Ctx, zoo: &Zoo, dt: f32) {
        use std::f32::consts::PI;
        self.t += dt;
        self.act_t += dt;
        let t = self.t;
        let a = self.act_t;
        let sp = self.sp;
        // One-offs end by themselves.
        let len = match self.act {
            Act::Happy => 1.2,
            Act::Special => 1.8,
            Act::Pounce => 0.9,
            Act::Do(m) => m.secs(),
            _ => f32::MAX,
        };
        if a > len {
            self.act = Act::Idle;
        }
        let fx = match self.act {
            Act::Do(m) => extra(m, sp, a, len, self.lean),
            _ => Extra::default(),
        };
        self.bob *= (-dt * 7.0).exp();
        // Blinks (the eyes squash shut for a moment), ear twitches and
        // curious head tilts now and then.
        self.next_blink -= dt;
        if self.next_blink <= 0.0 {
            self.blink = 0.16;
            self.next_blink = 2.2 + (t * 7.13).sin().abs() * 3.0;
        }
        self.blink = (self.blink - dt).max(0.0);
        self.next_twitch -= dt;
        if self.next_twitch <= 0.0 {
            self.twitch = 0.35;
            self.next_twitch = 1.8 + (t * 3.7).cos().abs() * 3.0;
            self.tilt_want = if self.tilt_want.abs() > 0.01 {
                0.0
            } else {
                0.22 * (t * 5.3).sin().signum()
            };
        }
        self.twitch = (self.twitch - dt).max(0.0);
        let k = 1.0 - (-dt * 6.0).exp();
        self.tilt += (self.tilt_want * (1.0 - self.bliss) + self.bliss * 0.28 - self.tilt) * k;

        // Where the head looks: at a hand near it, else ahead.
        let (mut want_yaw, mut want_pitch) = (0.0, 0.0);
        if let Some(target) = self.look {
            let local =
                Quat::from_rotation_y(-self.yaw) * (target - self.pos) / self.scale.max(1e-3);
            let d = local - self.pivot[Bone::Head as usize] - Vec3::new(0.0, 0.05, 0.0);
            want_yaw = d.x.atan2(d.z.max(0.05)).clamp(-0.55, 0.55);
            want_pitch = (-d.y)
                .atan2(Vec3::new(d.x, 0.0, d.z).length().max(0.05))
                .clamp(-0.35, 0.35);
        }
        self.head_yaw += (want_yaw - self.head_yaw) * (1.0 - (-dt * 4.0).exp());
        self.head_pitch += (want_pitch - self.head_pitch) * (1.0 - (-dt * 4.0).exp());

        // The whole body: breathing, a happy bounce, a hop, a shake.
        let mut lift = 0.0;
        let mut body_rot = Quat::IDENTITY;
        let mut squash = 1.0;
        let mut x_off = 0.0;
        match self.act {
            Act::Happy => {
                lift = (a / 0.42 * PI).sin().max(0.0) * 0.04 * (1.0 - a / len);
                squash = 1.0 + 0.06 * (a * 14.0).sin() * (1.0 - a / len);
            }
            Act::Special => match sp {
                Species::Puppy => {
                    // The wet-dog shake, nose to tail.
                    body_rot = Quat::from_rotation_y((a * 26.0).sin() * 0.22 * (1.0 - a / len));
                }
                Species::Bunny => {
                    // A binky: a jump with a twist.
                    let j = (a / 0.7).min(1.0);
                    lift = (j * PI).sin() * 0.11;
                    body_rot = Quat::from_rotation_y((j * PI * 2.0).sin() * 0.5)
                        * Quat::from_rotation_z((j * PI).sin() * 0.25);
                }
                Species::GuineaPig => {
                    // Popcorning: little jumps.
                    lift = ((a * 5.5).sin().abs()) * 0.05 * (1.0 - a / len);
                    body_rot = Quat::from_rotation_y((a * 11.0).sin() * 0.15);
                }
                Species::Duckling => {
                    lift = (a * 9.0).sin().abs() * 0.02;
                }
                Species::Kitten => {
                    squash = 1.0 + 0.02 * (a * 3.0).sin();
                }
            },
            Act::Pounce => {
                // Crouch, then spring up with a paw.
                if a < 0.35 {
                    squash = 1.0 - 0.12 * (a / 0.35);
                } else {
                    let j = ((a - 0.35) / 0.55).min(1.0);
                    lift = (j * PI).sin() * 0.07;
                    squash = 1.0 + 0.05 * (j * PI).sin();
                }
            }
            Act::Hop(speed) => {
                let ph = (t * 7.0).sin().abs();
                lift = ph * 0.03;
                x_off = speed;
                body_rot = Quat::from_rotation_z(-speed.signum() * 0.06);
            }
            Act::Idle | Act::Do(_) => {}
        }
        let _ = x_off;
        // A reaction's own moves, and the care going on: leaning into the
        // hand, pushing the head into it, a dip on each beat, a purr.
        lift += fx.lift;
        squash *=
            fx.squash * (1.0 - 0.035 * self.bob) * (1.0 + 0.006 * self.purr * (t * 26.0).sin());
        body_rot = body_rot
            * Quat::from_rotation_y(fx.yaw)
            * Quat::from_rotation_x(fx.bow + 0.07 * self.nuzzle)
            * Quat::from_rotation_z(fx.roll - 0.12 * self.lean);
        let breathe = 1.0 + 0.018 * (t * 2.4).sin();
        let lean =
            Quat::from_rotation_x(self.bliss * 0.08) * Quat::from_rotation_z(self.bliss * -0.06);
        let body = self.pivot[Bone::Body as usize];
        let munch = self.munch * (t * 13.0).sin() * 0.06;
        let nod = if matches!(self.act, Act::Happy) {
            (a * 12.0).sin() * 0.08
        } else {
            0.0
        } + fx.pitch
            + 0.16 * self.nuzzle
            + 0.12 * self.bob;
        let head_rot = Quat::from_rotation_y(self.head_yaw)
            * Quat::from_rotation_x(self.head_pitch + munch + nod)
            * Quat::from_rotation_z(self.tilt + fx.tilt);
        if self.cosy {
            // A bean is head and body in one: it squishes more (a jelly
            // bounce on every hop and happy moment, a squish as it chews)
            // and turns, leans and tilts as one, gently.
            squash = 1.0 + (squash - 1.0) * 1.8;
            if let Act::Hop(_) = self.act {
                squash *= 1.0 + 0.07 * (t * 14.0).cos();
            }
            squash *= 1.0 - self.munch * 0.035 * (t * 13.0).sin().abs();
            body_rot = body_rot
                * Quat::from_rotation_y(self.head_yaw * 0.45)
                * Quat::from_rotation_x(self.head_pitch * 0.25 + nod * 0.6)
                * Quat::from_rotation_z((self.tilt + fx.tilt) * 0.6);
        }
        self.set(
            ctx,
            Bone::Root,
            Tf3 {
                pos: self.pos + Vec3::Y * lift * self.scale,
                rot: Quat::from_rotation_y(self.yaw + fx.spin),
                scale: Vec3::splat(self.scale),
            },
        );
        let wide = fx.wide / squash.sqrt();
        self.set(
            ctx,
            Bone::Body,
            Tf3 {
                pos: body,
                rot: body_rot * lean,
                scale: Vec3::new(wide, squash * breathe, wide),
            },
        );
        // The head: looking, tilting, munching, nodding along (a bean's
        // face stays on it).
        let head_local = self.pivot[Bone::Head as usize] - body;
        self.set(
            ctx,
            Bone::Head,
            Tf3 {
                pos: head_local,
                rot: if self.cosy { Quat::IDENTITY } else { head_rot },
                scale: Vec3::ONE,
            },
        );
        // Eyes: blinks, and happy closed eyes when blissful.
        let shut = if self.blink > 0.0 {
            0.1
        } else {
            1.0 - 0.85 * sstep(0.45, 0.85, self.bliss)
        };
        let special_shut =
            matches!(self.act, Act::Special) && sp == Species::Kitten && (a * 1.4).fract() < 0.5;
        let eye_y = if special_shut {
            0.12
        } else {
            shut.min(1.0 - 0.88 * fx.shut)
        };
        for e in [Bone::EyeL, Bone::EyeR] {
            let local = self.pivot[e as usize] - self.pivot[Bone::Head as usize];
            self.set(
                ctx,
                e,
                Tf3 {
                    pos: local,
                    rot: Quat::IDENTITY,
                    scale: Vec3::new(1.0, eye_y, 1.0),
                },
            );
        }
        // Ears: a twitch now and then, perked with joy, bouncing on hops.
        let bounce = lift * 6.0;
        for (e, s) in [(Bone::EarL, -1.0f32), (Bone::EarR, 1.0)] {
            let local = self.pivot[e as usize] - self.pivot[Bone::Head as usize];
            let tw = if (s < 0.0) == ((self.next_twitch * 10.0) as i32 % 2 == 0) {
                (self.twitch * 40.0).sin() * self.twitch * 0.6
            } else {
                0.0
            };
            let rot = match sp {
                Species::Puppy | Species::Bunny => {
                    Quat::from_rotation_z(
                        s * (-0.12 * self.joy - bounce * 0.8
                            + tw * 0.5
                            + 0.04 * (t * 1.3 + s).sin()
                            + 0.25 * fx.droop),
                    ) * Quat::from_rotation_x(0.05 * (t * 0.9).sin())
                }
                Species::Kitten => {
                    Quat::from_rotation_z(s * (tw - 0.08 * self.bliss + 0.3 * fx.droop))
                        * Quat::from_rotation_y(s * 0.15 * self.joy)
                }
                _ => Quat::from_rotation_z(s * (tw * 0.6 + 0.15 * fx.droop)),
            };
            self.set(
                ctx,
                e,
                Tf3 {
                    pos: local,
                    rot,
                    scale: Vec3::ONE,
                },
            );
        }
        // The tail: wagging with joy.
        let tail_local = self.pivot[Bone::Tail as usize] - body;
        // (Its phase runs on, so a faster wag never jumps.)
        let rate = 1.0 + 0.6 * (self.wag + fx.wag).min(2.5);
        self.wag_phase += dt * rate;
        let wt = self.wag_phase;
        let wag = match sp {
            Species::Puppy => Quat::from_rotation_y(
                (wt * (6.0 + 10.0 * self.joy)).sin() * (0.25 + 0.55 * self.joy),
            ),
            Species::Kitten => {
                Quat::from_rotation_y((wt * 1.4).sin() * (0.25 + 0.1 * self.wag.min(1.0)))
                    * Quat::from_rotation_x((t * 0.9).sin() * 0.1)
            }
            Species::Duckling => Quat::from_rotation_y((wt * 14.0).sin() * 0.3 * self.joy),
            _ => Quat::from_rotation_y((wt * 9.0).sin() * 0.1 * self.joy),
        };
        self.set(
            ctx,
            Bone::Tail,
            Tf3 {
                pos: tail_local,
                rot: wag,
                scale: Vec3::ONE,
            },
        );
        // The front paws: the left one lifted for the vet (or a pounce).
        let pounce = if matches!(self.act, Act::Pounce) && a > 0.35 {
            ((a - 0.35) / 0.3).min(1.0)
        } else {
            0.0
        };
        for (p, s) in [(Bone::PawL, -1.0f32), (Bone::PawR, 1.0)] {
            let local = self.pivot[p as usize] - body;
            let up = if s < 0.0 {
                self.paw.max(pounce).max(fx.paw[0])
            } else {
                pounce.max(fx.paw[1])
            };
            let tf = if self.cosy {
                // A stubby paw: raised a little and tipped up, offered.
                Tf3 {
                    pos: local + Vec3::new(0.0, 0.024, 0.01) * up,
                    rot: Quat::from_rotation_x(-up * 0.4),
                    scale: Vec3::ONE,
                }
            } else {
                Tf3 {
                    pos: local,
                    rot: Quat::from_rotation_x(-up * 1.1) * Quat::from_rotation_z(s * up * 0.15),
                    scale: Vec3::ONE,
                }
            };
            self.set(ctx, p, tf);
        }
        // The duckling's wings: a flap when happy.
        let span = if self.cosy { 0.6 } else { 0.9 };
        let flap = match self.act {
            Act::Special | Act::Happy => (a * 22.0).sin().abs() * span,
            _ => (0.05 * (t * 2.0).sin().abs()).max(fx.flap * (a * 22.0).sin().abs() * span),
        };
        for (w, s) in [(Bone::WingL, -1.0f32), (Bone::WingR, 1.0)] {
            let local = self.pivot[w as usize] - body;
            self.set(
                ctx,
                w,
                Tf3 {
                    pos: local,
                    rot: Quat::from_rotation_z(s * flap),
                    scale: Vec3::ONE,
                },
            );
        }
        // The puppy pants when happy.
        let tongue_local = self.pivot[Bone::Tongue as usize] - self.pivot[Bone::Head as usize];
        let happy = if self.cosy { 0.3 } else { 0.5 };
        let out = if (sp == Species::Puppy && self.joy > happy && self.munch < 0.2) || fx.tongue {
            1.0
        } else {
            0.02
        };
        let pant = if self.cosy {
            0.0
        } else {
            -0.004 * (t * 9.0).sin().abs()
        };
        self.set(
            ctx,
            Bone::Tongue,
            Tf3 {
                pos: tongue_local + Vec3::new(0.0, pant, 0.0) * self.scale,
                rot: Quat::IDENTITY,
                scale: Vec3::splat(out),
            },
        );

        // The fur: droop, wetness, hands parting it, mud and suds.
        let Some(&mat) = zoo.fur.get(sp as usize) else {
            return;
        };
        let hand = |h: Option<Vec3>| h.map_or([0.0; 4], |p| [p.x, p.y, p.z, 0.06]);
        ctx.set_params(
            mat,
            2,
            &[[zoo.active as f32, zoo.shells as f32, self.wet, fluff(sp)]],
        );
        ctx.set_params(
            mat,
            5,
            &[
                hand(self.hands[0]),
                hand(self.hands[1]),
                [self.mud, self.suds, (1.0 - self.mud) * self.joy * 0.0, 0.0],
            ],
        );
    }

    /// Puts on what it's been given (its look's own, made to fit it): a
    /// bandage on the paw, a bandana at the neck; it goes when the animal
    /// does.
    pub fn wear(&self, ctx: &mut Ctx, zoo: &Zoo, what: Worn) -> Vec<Node> {
        let mut out = Vec::new();
        for (w, bone, mat, mesh) in &zoo.worn[self.sp as usize] {
            if *w == what {
                out.push(ctx.spawn3d(
                    Some(*mesh),
                    Some(zoo.material(self.sp, *mat)),
                    Some(self.bones[*bone as usize]),
                    Tf3::IDENTITY,
                ));
            }
        }
        out
    }

    fn set(&self, ctx: &mut Ctx, b: Bone, tf: Tf3) {
        ctx.set_transform3d(self.bones[b as usize], tf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_animal_is_within_its_budget() {
        // The skin under the fur stays small (it's drawn once per shell),
        // and the whole animal at the phone's built shells too.
        let phone = crate::quality::shells_built(true) as usize;
        for sp in Species::ALL {
            let m = build(sp);
            let skin = m.skin_tris();
            let fur = m.fur_tris();
            let drawn = skin + fur * phone;
            assert!(skin < 9_000, "{sp:?}: {skin} triangles of skin");
            assert!(
                drawn < 70_000,
                "{sp:?}: {drawn} triangles with {phone} shells"
            );
        }
    }

    fn both(sp: Species) -> [Model; 2] {
        [build(sp), crate::cosy::build(sp)]
    }

    #[test]
    fn a_cosy_animal_costs_less_than_a_fluffy_one() {
        // The phone's cost is pixels: the fur draws its surface once per
        // shell (alpha-tested, close up), a Cosy animal once (its hull
        // mostly hidden behind it by depth), in about as many triangles.
        let phone = crate::quality::shells_built(true) as usize;
        for sp in Species::ALL {
            let fluffy = build(sp);
            let fluffy_drawn = fluffy.skin_tris() + fluffy.fur_tris() * phone;
            let cosy = crate::cosy::build(sp);
            let tris = cosy.skin_tris();
            assert!(
                tris < 30_000 && tris < fluffy_drawn,
                "{sp:?}: cosy {tris}, fluffy {fluffy_drawn}"
            );
            assert!(
                !cosy.pieces.iter().any(|(_, m, _)| *m == Mat::Fur),
                "{sp:?} has no fur shells"
            );
        }
    }

    #[test]
    fn every_animal_stands_as_tall() {
        for sp in Species::ALL {
            // (A Cosy bean is wide, so a little lower: it fills the frame
            // about as much.)
            for (m, low) in both(sp).into_iter().zip([0.72, 0.6]) {
                let top = m
                    .pieces
                    .iter()
                    .flat_map(|(b, _, p)| {
                        p.m.pos
                            .iter()
                            .map(move |q| Vec3::from(*q) + m.pivot[*b as usize])
                    })
                    .map(|p| p.y)
                    .fold(0.0f32, f32::max);
                assert!(
                    top > HEIGHT * low && top < HEIGHT * 1.15,
                    "{sp:?} stands {top:.3} tall"
                );
            }
        }
    }

    #[test]
    fn every_care_spot_is_on_the_front() {
        for sp in Species::ALL {
            for m in both(sp) {
                for at in [
                    At::Heart,
                    At::Lungs,
                    At::Paw,
                    At::Mouth,
                    At::Ear,
                    At::Eye,
                    At::Head,
                    At::Back,
                    At::Tummy,
                    At::Neck,
                ] {
                    let p = m.spot(at);
                    assert!(
                        p.y >= 0.0 && p.y <= HEIGHT && p.x.abs() < 0.2 && p.z >= 0.0,
                        "{sp:?} {at:?} at {p:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn every_animal_can_wear_a_bandage_and_a_bandana_in_both_looks() {
        for sp in Species::ALL {
            for m in both(sp) {
                for w in [Worn::Bandage, Worn::Bandana] {
                    assert!(
                        m.worn
                            .iter()
                            .any(|(k, _, _, p)| *k == w && !p.m.idx.is_empty()),
                        "{sp:?} {w:?}"
                    );
                }
            }
        }
    }
}
