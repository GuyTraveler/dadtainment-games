//! The Cosy look's sets: pastel, rounded and uncluttered, after the
//! approved concept. The garden (a soft blue-to-pink sky, a sun with a
//! glow, puffy clouds, rolling mint hills, lollipop trees with pink
//! blossoms, little flowers, a pink gingham blanket), the vet clinic (a
//! peach wall with a mint band, a rounded window onto the sky, a round
//! picture of a heart with a paw, a shelf with a treat jar, cotton balls
//! and a plant, a lilac mat on the exam table) and the grooming salon (a
//! lilac wall under a pink scalloped valance, an oval mirror in a gold
//! frame, a shelf of pastel bottles and folded towels, a scalloped pink
//! mat, a few floating bubbles).
//!
//! Everything is a few big soft shapes in the toon material (one gentle
//! highlight, assets/shaders/toon.wgsl) with their own soft outlines
//! (inverted hulls, in a deeper shade of their own colour as the concept
//! draws them), and flat unlit walls and floors. Each set is merged into
//! three meshes (toon, flat, see-through), so it is a handful of draws,
//! no lights, no shadows, no bloom.
//!
//! Wall positions are in metres on the wall plane (z = -0.75 indoors),
//! placed from the concept's 1280x720 layout as seen by the one-player
//! camera (`wall_at`).

use dadtainment_sdk::scene3d::{Quat, Vec3};
use dadtainment_sdk::{Color, Vec2};

use crate::cosy::{hex, hull, outline_color};
use crate::mesh::Part;
use crate::plans::{Place, Set};

fn lin(c: Color) -> [f32; 4] {
    let mut l = c.to_linear_array();
    l[3] = 1.0;
    l
}

fn lina(c: Color, a: f32) -> [f32; 4] {
    let mut l = c.to_linear_array();
    l[3] = a;
    l
}

fn mixc(a: Color, b: Color, t: f32) -> Color {
    dadtainment_sdk::mix(a, b, t.clamp(0.0, 1.0))
}

/// The indoor wall's plane.
pub const WALL_Z: f32 = -0.75;

/// Where a point of the concept's 1280x720 picture lies on the indoor
/// wall, seen by the one-player camera (its centre at y 0.157, 1.5 mm a
/// pixel there).
pub fn wall_at(px: f32, py: f32) -> Vec2 {
    Vec2::new((px - 640.0) * 0.0015, 0.157 + (360.0 - py) * 0.0015)
}

/// A set being built: the toon-shaded shapes, the flat ones (walls,
/// floors, drawn lines and every outline's hull) and the see-through ones
/// (glows, water, bubbles, soft shadows).
#[derive(Default)]
pub struct Kit {
    pub toon: Part,
    pub flat: Part,
    pub blend: Part,
}

fn vert(p: &mut Part, pos: Vec3, n: Vec3, col: [f32; 4]) -> u32 {
    p.m.pos.push(pos.to_array());
    p.m.nrm.push(n.to_array());
    p.m.uv.push([0.0, 0.0]);
    p.m.uv1.push([0.0, 0.0]);
    p.m.col.push(col);
    (p.m.pos.len() - 1) as u32
}

/// A closed loop of points round a centre (in the xy plane).
pub fn ellipse(c: Vec2, r: Vec2, n: usize) -> Vec<Vec2> {
    (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            c + Vec2::new(a.cos() * r.x, a.sin() * r.y)
        })
        .collect()
}

/// A rounded rectangle's outline (closed), anticlockwise.
pub fn rounded(c: Vec2, size: Vec2, r: f32) -> Vec<Vec2> {
    let h = size * 0.5 - Vec2::splat(r);
    let mut out = Vec::new();
    for (k, corner) in [
        Vec2::new(h.x, -h.y),
        Vec2::new(h.x, h.y),
        Vec2::new(-h.x, h.y),
        Vec2::new(-h.x, -h.y),
    ]
    .into_iter()
    .enumerate()
    {
        for i in 0..=8 {
            let a = (k as f32 - 1.0 + i as f32 / 8.0) * std::f32::consts::FRAC_PI_2;
            out.push(c + corner + Vec2::new(a.cos(), a.sin()) * r);
        }
    }
    out
}

/// A heart (closed), `r` about its half width.
pub fn heart(c: Vec2, r: f32) -> Vec<Vec2> {
    (0..48)
        .map(|i| {
            let t = i as f32 / 48.0 * std::f32::consts::TAU;
            let x = 16.0 * t.sin().powi(3);
            let y =
                13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
            c + Vec2::new(x, y + 2.0) * (r / 16.0)
        })
        .collect()
}

impl Kit {
    /// A soft rounded shape, outlined in `line` (width `w`), if any.
    pub fn ell(&mut self, c: Vec3, r: Vec3, rot: Quat, col: Color, line: Option<(Color, f32)>) {
        let mut p = Part::new();
        let seg = (r.max_element() * 120.0).clamp(10.0, 28.0) as u32;
        let l = lin(col);
        p.ellipsoid(c, r, rot, seg, (seg / 2 + 2).max(8), |_, _| l);
        self.shape(p, line);
    }

    fn shape(&mut self, p: Part, line: Option<(Color, f32)>) {
        if let Some((lc, w)) = line {
            self.flat.add(&hull(&p, w, lc));
        }
        self.toon.add(&p);
    }

    /// A rounded bar along a path (a trunk, a shelf, a bottle).
    pub fn bar(&mut self, path: &[Vec3], r: f32, col: Color, line: Option<(Color, f32)>) {
        let mut p = Part::new();
        let l = lin(col);
        p.tube(path, 16, 4, |_| r, |_, _| l);
        self.shape(p, line);
    }

    /// A round band along a closed loop in the plane z (a frame), round
    /// in section, `r` thick, with its outline.
    pub fn band(&mut self, pts: &[Vec2], z: f32, r: f32, col: Color, line: Option<(Color, f32)>) {
        let p = loop_tube(pts, z, r, 10, lin(col));
        self.shape(p, line);
    }

    /// A drawn line along a closed loop (flat, unlit).
    pub fn rim(&mut self, pts: &[Vec2], z: f32, r: f32, col: Color) {
        let p = loop_tube(pts, z, r, 6, lin(col));
        self.flat.add(&p);
    }

    /// A drawn line along an open path (flat, unlit).
    pub fn line(&mut self, path: &[Vec3], r: f32, col: Color) {
        let mut p = Part::new();
        let l = lin(col);
        p.tube(path, 6, 2, |_| r, |_, _| l);
        self.flat.add(&p);
    }

    /// A flat filled shape facing the camera at z (star-shaped round its
    /// centre), unlit, coloured by `f(point)`.
    pub fn fill(&mut self, pts: &[Vec2], z: f32, f: impl Fn(Vec2) -> [f32; 4], blend: bool) {
        let target = if blend {
            &mut self.blend
        } else {
            &mut self.flat
        };
        let c = pts.iter().copied().sum::<Vec2>() / pts.len() as f32;
        let mid = vert(target, c.extend(z), Vec3::Z, f(c));
        let first = target.m.pos.len() as u32;
        for q in pts {
            vert(target, q.extend(z), Vec3::Z, f(*q));
        }
        fan(target, mid, first, pts, true);
    }

    /// A flat filled shape lying on the floor at height y (points are x, z).
    pub fn floor_fill(&mut self, pts: &[Vec2], y: f32, f: impl Fn(Vec2) -> [f32; 4]) {
        floor_fan(&mut self.flat, pts, y, f);
    }

    /// A round band lying on the floor (a tub's rim; points are x, z).
    pub fn band_floor(
        &mut self,
        pts: &[Vec2],
        y: f32,
        r: f32,
        col: Color,
        line: Option<(Color, f32)>,
    ) {
        let p = flat_loop(pts, y, r, col);
        self.shape(p, line);
    }

    /// A flat grid facing the camera, x0..x1 by y0..y1 at z, coloured by
    /// `f(x, y)`.
    #[allow(clippy::too_many_arguments)]
    pub fn wall(
        &mut self,
        x: (f32, f32),
        y: (f32, f32),
        z: f32,
        nx: u32,
        ny: u32,
        f: impl Fn(f32, f32) -> Color,
    ) {
        let first = self.flat.m.pos.len() as u32;
        for j in 0..=ny {
            for i in 0..=nx {
                let px = x.0 + (x.1 - x.0) * i as f32 / nx as f32;
                let py = y.0 + (y.1 - y.0) * j as f32 / ny as f32;
                vert(
                    &mut self.flat,
                    Vec3::new(px, py, z),
                    Vec3::Z,
                    lin(f(px, py)),
                );
            }
        }
        for j in 0..ny {
            for i in 0..nx {
                let a = first + j * (nx + 1) + i;
                self.flat
                    .m
                    .idx
                    .extend([a, a + 1, a + nx + 1, a + 1, a + nx + 2, a + nx + 1]);
            }
        }
    }

    /// A flat grid lying on the floor at height y, x0..x1 by z0..z1,
    /// coloured by `f(x, z)`.
    #[allow(clippy::too_many_arguments)]
    pub fn floor(
        &mut self,
        x: (f32, f32),
        z: (f32, f32),
        y: f32,
        nx: u32,
        nz: u32,
        f: impl Fn(f32, f32) -> Color,
    ) {
        let first = self.flat.m.pos.len() as u32;
        for j in 0..=nz {
            for i in 0..=nx {
                let px = x.0 + (x.1 - x.0) * i as f32 / nx as f32;
                let pz = z.0 + (z.1 - z.0) * j as f32 / nz as f32;
                vert(
                    &mut self.flat,
                    Vec3::new(px, y, pz),
                    Vec3::Y,
                    lin(f(px, pz)),
                );
            }
        }
        for j in 0..nz {
            for i in 0..nx {
                let a = first + j * (nx + 1) + i;
                self.flat
                    .m
                    .idx
                    .extend([a, a + nx + 1, a + 1, a + 1, a + nx + 1, a + nx + 2]);
            }
        }
    }

    /// A soft glow (a disc fading out), facing the camera at c.
    pub fn glow(&mut self, c: Vec3, r: f32, col: Color, a: f32) {
        let rings = 8;
        let seg = 40;
        let first = self.blend.m.pos.len() as u32;
        for j in 0..=rings {
            let t = j as f32 / rings as f32;
            for i in 0..seg {
                let ang = i as f32 / seg as f32 * std::f32::consts::TAU;
                let k = (1.0 - t * t).powi(2);
                vert(
                    &mut self.blend,
                    c + Vec3::new(ang.cos(), ang.sin(), 0.0) * r * t,
                    Vec3::Z,
                    lina(col, a * k),
                );
            }
        }
        for j in 0..rings {
            for i in 0..seg {
                let (p, q) = (first + j * seg + i, first + j * seg + (i + 1) % seg);
                self.blend
                    .m
                    .idx
                    .extend([p, p + seg, q, q, p + seg, q + seg]);
            }
        }
    }

    /// A soft round shadow on the floor (y), `r` across.
    pub fn shadow(&mut self, at: Vec3, r: Vec2) {
        let rings = 6;
        let seg = 32;
        let first = self.blend.m.pos.len() as u32;
        let col = hex(0x7A5A70);
        for j in 0..=rings {
            let t = j as f32 / rings as f32;
            for i in 0..seg {
                let a = i as f32 / seg as f32 * std::f32::consts::TAU;
                let k = (1.0 - t * t).powi(2);
                vert(
                    &mut self.blend,
                    at + Vec3::new(a.cos() * r.x * t, 0.0, a.sin() * r.y * t),
                    Vec3::Y,
                    lina(col, 0.26 * k),
                );
            }
        }
        for j in 0..rings {
            for i in 0..seg {
                let (a, b) = (first + j * seg + i, first + j * seg + (i + 1) % seg);
                self.blend
                    .m
                    .idx
                    .extend([a, b, a + seg, b, b + seg, a + seg]);
            }
        }
    }

    // ---- props --------------------------------------------------------------------

    /// A puffy cloud: white blobs with a soft lilac outline.
    pub fn cloud(&mut self, c: Vec3, s: f32) {
        let blobs = [
            (-40.0, 0.0, 26.0),
            (-12.0, 14.0, 32.0),
            (22.0, 8.0, 28.0),
            (46.0, -4.0, 20.0),
            (0.0, -8.0, 24.0),
            (-30.0, -10.0, 18.0),
            (30.0, -10.0, 18.0),
        ];
        for (x, y, r) in blobs {
            let r = r * s;
            self.ell(
                c + Vec3::new(x * s, y * s, 0.0),
                Vec3::new(r, r, r * 0.3),
                Quat::IDENTITY,
                hex(0xFFFDFB),
                Some((hex(0xD8C6D6), 5.0 * s)),
            );
        }
    }

    /// A lollipop tree: a round mint crown with pink blossoms on a soft
    /// trunk (`s` metres a concept unit).
    pub fn tree(&mut self, at: Vec3, s: f32, crown: Color) {
        let line = Some((hex(0x86BE9B), 4.0 * s));
        self.bar(
            &[
                at + Vec3::new(0.0, 0.0, -10.0 * s),
                at + Vec3::new(0.0, 80.0 * s, -10.0 * s),
            ],
            11.0 * s,
            hex(0xE2BFA4),
            Some((hex(0xC59E86), 4.0 * s)),
        );
        for (x, y, r) in [
            (0.0, 120.0, 46.0),
            (-34.0, 96.0, 34.0),
            (34.0, 96.0, 34.0),
            (0.0, 84.0, 34.0),
        ] {
            self.ell(
                at + Vec3::new(x * s, y * s, 0.0),
                Vec3::new(r * s, r * s, r * s * 0.45),
                Quat::IDENTITY,
                crown,
                line,
            );
        }
        for (x, y) in [
            (-20.0, 130.0),
            (18.0, 112.0),
            (-36.0, 96.0),
            (32.0, 88.0),
            (4.0, 146.0),
        ] {
            self.ell(
                at + Vec3::new(x * s, y * s, 22.0 * s),
                Vec3::new(5.0 * s, 5.0 * s, 2.0 * s),
                Quat::IDENTITY,
                hex(0xFFC2D1),
                None,
            );
        }
    }

    /// A little flower lying in the grass (petals round a yellow middle).
    pub fn flower(&mut self, at: Vec3, s: f32, petal: Color) {
        let line = Some((outline_color(), 0.7 * s));
        for k in 0..5 {
            let a = k as f32 * 1.2566;
            self.ell(
                at + Vec3::new(a.cos() * 6.0 * s, 0.0, a.sin() * 6.0 * s),
                Vec3::new(4.6 * s, 1.6 * s, 4.6 * s),
                Quat::IDENTITY,
                petal,
                line,
            );
        }
        self.ell(
            at + Vec3::new(0.0, 1.0 * s, 0.0),
            Vec3::new(3.6 * s, 2.0 * s, 3.6 * s),
            Quat::IDENTITY,
            hex(0xFFE07A),
            line,
        );
    }

    /// A floating bubble: a see-through disc with a lilac ring and a glint.
    pub fn bubble(&mut self, c: Vec3, r: f32) {
        let pts = ellipse(c.truncate(), Vec2::splat(r), 28);
        self.fill(&pts, c.z, |_| lina(Color::WHITE, 0.4), true);
        self.rim(&pts, c.z + 0.001, r * 0.08, hex(0xC9B3E6));
        let glint: Vec<Vec3> = (0..6)
            .map(|i| {
                let a = 2.2 + i as f32 * 0.12;
                c + Vec3::new(a.cos() * r * 0.6, a.sin() * r * 0.6, 0.002)
            })
            .collect();
        self.line(&glint, r * 0.1, Color::WHITE);
    }
}

/// Twice the signed area of a loop (positive: anticlockwise).
fn area(pts: &[Vec2]) -> f32 {
    let n = pts.len();
    (0..n).map(|i| pts[i].perp_dot(pts[(i + 1) % n])).sum()
}

/// Triangles from a middle vertex round a loop, facing +z (`front`) or
/// -z, whichever way the loop turns.
fn fan(p: &mut Part, mid: u32, first: u32, pts: &[Vec2], front: bool) {
    let n = pts.len() as u32;
    let ccw = (area(pts) >= 0.0) == front;
    for i in 0..n {
        let (a, b) = (first + i, first + (i + 1) % n);
        if ccw {
            p.m.idx.extend([mid, a, b]);
        } else {
            p.m.idx.extend([mid, b, a]);
        }
    }
}

/// A flat shape lying on the floor, facing up (points are x, z).
fn floor_fan(p: &mut Part, pts: &[Vec2], y: f32, f: impl Fn(Vec2) -> [f32; 4]) {
    let c = pts.iter().copied().sum::<Vec2>() / pts.len() as f32;
    let mid = vert(p, Vec3::new(c.x, y, c.y), Vec3::Y, f(c));
    let first = p.m.pos.len() as u32;
    for q in pts {
        vert(p, Vec3::new(q.x, y, q.y), Vec3::Y, f(*q));
    }
    // Seen from above, x right and z towards the camera turn the other way.
    fan(p, mid, first, pts, false);
}

/// A round band along a closed loop lying on the floor at y (points are
/// x, z).
fn flat_loop(pts: &[Vec2], y: f32, r: f32, col: Color) -> Part {
    let mut p = loop_tube(pts, 0.0, r, 10, lin(col));
    // (x, y, z) -> (x, y + z, y): the loop's plane laid down; a mirror, so
    // the triangles turn the other way round.
    for (q, n) in p.m.pos.iter_mut().zip(p.m.nrm.iter_mut()) {
        *q = [q[0], y + q[2], q[1]];
        *n = [n[0], n[2], n[1]];
    }
    for t in p.m.idx.chunks_exact_mut(3) {
        t.swap(1, 2);
    }
    p
}

/// A round band along a closed planar loop (no seam), `r` thick.
fn loop_tube(pts: &[Vec2], z: f32, r: f32, seg: u32, col: [f32; 4]) -> Part {
    let mut p = Part::new();
    let n = pts.len();
    // The loop's turning sense (for outward normals in the plane).
    let area: f32 = (0..n).map(|i| pts[i].perp_dot(pts[(i + 1) % n])).sum();
    let sense = if area >= 0.0 { 1.0 } else { -1.0 };
    for i in 0..=n {
        let q = pts[i % n];
        let d = (pts[(i + 1) % n] - pts[(i + n - 1) % n]).normalize_or(Vec2::X);
        let out = Vec2::new(d.y, -d.x) * sense;
        for k in 0..=seg {
            let a = k as f32 / seg as f32 * std::f32::consts::TAU;
            let nrm = Vec3::new(out.x * a.cos(), out.y * a.cos(), a.sin());
            vert(&mut p, q.extend(z) + nrm * r, nrm, col);
        }
    }
    let row = seg + 1;
    for i in 0..n as u32 {
        for k in 0..seg {
            let a = i * row + k;
            if sense > 0.0 {
                p.m.idx
                    .extend([a, a + row, a + 1, a + 1, a + row, a + row + 1]);
            } else {
                p.m.idx
                    .extend([a, a + 1, a + row, a + 1, a + row + 1, a + row]);
            }
        }
    }
    p
}

// ---- the rooms ------------------------------------------------------------------------

/// The top of the wall in view for `n` players (the valance hangs there).
fn wall_top(n: usize) -> f32 {
    if n <= 1 { 0.7 } else { 0.86 }
}

pub fn room(k: &mut Kit, place: Place, n: usize) {
    match place {
        Place::Vet => clinic(k),
        Place::Salon => salon(k, n),
        Place::Play => garden(k),
    }
}

fn indoor_floor(k: &mut Kit, near: Color, far: Color, line: Color) {
    k.floor((-3.0, 3.0), (WALL_Z, 2.4), 0.0, 24, 16, |_, z| {
        mixc(far, near, ((z - WALL_Z) / 1.6).clamp(0.0, 1.0))
    });
    k.line(
        &[
            Vec3::new(-3.0, 0.004, WALL_Z + 0.004),
            Vec3::new(3.0, 0.004, WALL_Z + 0.004),
        ],
        0.006,
        line,
    );
}

fn clinic(k: &mut Kit) {
    let z = WALL_Z;
    let band = 0.16;
    // (Two walls, so the band's edge is crisp.)
    k.wall((-3.0, 3.0), (0.0, band), z, 2, 1, |_, _| hex(0xD9F1E7));
    k.wall((-3.0, 3.0), (band, 2.2), z, 2, 12, |_, y| {
        mixc(
            hex(0xFFE2D5),
            hex(0xFFF1E8),
            ((y - band) / 0.6).clamp(0.0, 1.0),
        )
    });
    k.line(
        &[
            Vec3::new(-3.0, band, z + 0.002),
            Vec3::new(3.0, band, z + 0.002),
        ],
        0.005,
        hex(0xB9DFCF),
    );
    indoor_floor(k, hex(0xE8F7F1), hex(0xDDF2EA), hex(0xBFE3D3));
    // The window's soft light, the window: sky, two clouds, the bars.
    let w = wall_at(250.0, 175.0);
    k.glow(Vec3::new(w.x, w.y, z + 0.003), 0.42, hex(0xFFF6D8), 0.7);
    let size = Vec2::new(0.39, 0.315);
    let frame = rounded(w, size, 0.07);
    let (top, bottom) = (hex(0xCFEAFF), hex(0xFFE9F2));
    let h = size.y * 0.5;
    k.fill(
        &frame,
        z + 0.006,
        |p| lin(mixc(bottom, top, (p.y - (w.y - h)) / size.y)),
        false,
    );
    k.cloud(Vec3::new(w.x - 0.05, w.y, z + 0.012), 0.0011);
    k.cloud(Vec3::new(w.x + 0.08, w.y + 0.08, z + 0.012), 0.0007);
    let bar = hex(0xFFF8F2);
    k.bar(
        &[
            Vec3::new(w.x, w.y - h + 0.01, z + 0.02),
            Vec3::new(w.x, w.y + h - 0.01, z + 0.02),
        ],
        0.008,
        bar,
        None,
    );
    k.bar(
        &[
            Vec3::new(w.x - size.x * 0.5 + 0.01, w.y, z + 0.02),
            Vec3::new(w.x + size.x * 0.5 - 0.01, w.y, z + 0.02),
        ],
        0.008,
        bar,
        None,
    );
    k.band(
        &frame,
        z + 0.02,
        0.012,
        hex(0xEAD2C2),
        Some((hex(0xD9BBA8), 0.004)),
    );
    // A round picture: a pink heart with a paw print.
    let c = wall_at(1040.0, 150.0);
    let disc = ellipse(c, Vec2::splat(0.1), 48);
    k.fill(&disc, z + 0.006, |_| lin(hex(0xFFF9F4)), false);
    k.band(
        &disc,
        z + 0.012,
        0.01,
        hex(0xF5C8B8),
        Some((hex(0xE7AE9B), 0.004)),
    );
    let hp = heart(c + Vec2::new(0.0, -0.004), 0.06);
    k.fill(&hp, z + 0.016, |_| lin(hex(0xFFB9C9)), false);
    k.rim(&hp, z + 0.017, 0.003, outline_color());
    for (dx, dy, r) in [
        (0.0, -0.002, 0.016),
        (-0.018, 0.02, 0.008),
        (0.018, 0.02, 0.008),
        (-0.027, 0.004, 0.007),
        (0.027, 0.004, 0.007),
    ] {
        k.fill(
            &ellipse(c + Vec2::new(dx, dy), Vec2::splat(r), 16),
            z + 0.018,
            |_| lin(hex(0xFFF9F4)),
            false,
        );
    }
    // The shelf: a treat jar, cotton balls, a little plant.
    let s = wall_at(1000.0, 308.0);
    k.bar(
        &[
            Vec3::new(s.x - 0.22, s.y, z + 0.03),
            Vec3::new(s.x + 0.22, s.y, z + 0.03),
        ],
        0.012,
        hex(0xF3D2BE),
        Some((hex(0xE2B59C), 0.004)),
    );
    let jar = wall_at(908.0, 268.0);
    k.ell(
        Vec3::new(jar.x, jar.y, z + 0.05),
        Vec3::new(0.042, 0.048, 0.03),
        Quat::IDENTITY,
        hex(0xE7F6FF),
        Some((hex(0xBCD9EA), 0.004)),
    );
    k.ell(
        Vec3::new(jar.x, jar.y + 0.05, z + 0.05),
        Vec3::new(0.034, 0.011, 0.024),
        Quat::IDENTITY,
        hex(0xFFC8D6),
        Some((hex(0xE7A6B8), 0.003)),
    );
    for (dx, dy) in [
        (-0.014, -0.022),
        (0.01, -0.03),
        (-0.002, -0.005),
        (0.016, -0.012),
    ] {
        k.ell(
            Vec3::new(jar.x + dx, jar.y + dy, z + 0.074),
            Vec3::new(0.01, 0.01, 0.005),
            Quat::IDENTITY,
            hex(0xF7D19E),
            None,
        );
    }
    let cot = wall_at(985.0, 275.0);
    k.ell(
        Vec3::new(cot.x, cot.y, z + 0.05),
        Vec3::new(0.038, 0.036, 0.026),
        Quat::IDENTITY,
        Color::WHITE,
        Some((hex(0xE5D3E8), 0.004)),
    );
    for (dx, dy) in [(-0.012, 0.0), (0.012, 0.004), (0.0, -0.016)] {
        k.ell(
            Vec3::new(cot.x + dx, cot.y + dy, z + 0.075),
            Vec3::new(0.011, 0.011, 0.005),
            Quat::IDENTITY,
            Color::WHITE,
            Some((hex(0xE8DDEE), 0.002)),
        );
    }
    let pot = wall_at(1080.0, 280.0);
    for (dx, dy, a) in [
        (-0.024f32, 0.05f32, -0.5f32),
        (0.024, 0.05, 0.5),
        (0.0, 0.065, 0.0),
    ] {
        k.ell(
            Vec3::new(pot.x + dx, pot.y + dy, z + 0.04),
            Vec3::new(0.02, 0.034, 0.012),
            Quat::from_rotation_z(a),
            hex(0xA8DEB8),
            Some((hex(0x86BE9B), 0.003)),
        );
    }
    k.ell(
        Vec3::new(pot.x, pot.y - 0.002, z + 0.05),
        Vec3::new(0.04, 0.03, 0.028),
        Quat::IDENTITY,
        hex(0xFFC8B0),
        Some((hex(0xE7A68C), 0.004)),
    );
}

fn salon(k: &mut Kit, n: usize) {
    let z = WALL_Z;
    let top = wall_top(n);
    k.wall((-3.0, 3.0), (0.0, 2.2), z, 12, 24, |_, y| {
        mixc(hex(0xE9DBF7), hex(0xF5ECFD), (y / 0.7).clamp(0.0, 1.0))
    });
    indoor_floor(k, hex(0xFBF4FF), hex(0xF4EAFB), hex(0xDCCBF0));
    // The scalloped valance along the top.
    k.wall((-3.0, 3.0), (top + 0.02, 2.2), z + 0.004, 4, 2, |_, _| {
        hex(0xFFD6E3)
    });
    let mut x = -2.4;
    while x <= 2.4 {
        k.ell(
            Vec3::new(x, top + 0.02, z + 0.01),
            Vec3::new(0.06, 0.06, 0.012),
            Quat::IDENTITY,
            hex(0xFFD6E3),
            Some((hex(0xF2B3C8), 0.005)),
        );
        x += 0.12;
    }
    // The oval mirror in a gold frame, a heart on top.
    let m = wall_at(250.0, 250.0);
    let oval = ellipse(m, Vec2::new(0.17, 0.205), 64);
    k.fill(
        &oval,
        z + 0.006,
        |p| {
            lin(mixc(
                hex(0xE8F6FF),
                hex(0xCBE7F8),
                ((p.x - m.x) - (p.y - m.y) + 0.3) / 0.6,
            ))
        },
        false,
    );
    k.band(
        &oval,
        z + 0.015,
        0.016,
        hex(0xF6DDA8),
        Some((hex(0xE8C98A), 0.004)),
    );
    for (a, b) in [
        ((190.0, 190.0), (240.0, 150.0)),
        ((196.0, 226.0), (268.0, 168.0)),
    ] {
        let (p, q) = (wall_at(a.0, a.1), wall_at(b.0, b.1));
        k.line(
            &[p.extend(z + 0.01), q.extend(z + 0.01)],
            0.007,
            Color::WHITE,
        );
    }
    let hp = heart(wall_at(250.0, 104.0), 0.035);
    k.fill(&hp, z + 0.03, |_| lin(hex(0xFFC8D6)), false);
    k.rim(&hp, z + 0.031, 0.0025, outline_color());
    // The shelf: three pastel bottles and folded towels.
    let s = wall_at(1025.0, 298.0);
    k.bar(
        &[
            Vec3::new(s.x - 0.21, s.y, z + 0.03),
            Vec3::new(s.x + 0.21, s.y, z + 0.03),
        ],
        0.01,
        Color::WHITE,
        Some((hex(0xD9C6EE), 0.004)),
    );
    let line = Some((mixc(outline_color(), Color::WHITE, 0.45), 0.004));
    for (i, (c, h)) in [
        (hex(0xBFEBD9), 0.1f32),
        (hex(0xFFC8D6), 0.125),
        (hex(0xFFF0A8), 0.09),
    ]
    .into_iter()
    .enumerate()
    {
        let bx = s.x - 0.17 + i as f32 * 0.078;
        let by = s.y + 0.01;
        // (Soft rounded shapes: a bottle and its cap.)
        k.ell(
            Vec3::new(bx, by + h * 0.5, z + 0.05),
            Vec3::new(0.03, h * 0.5, 0.022),
            Quat::IDENTITY,
            c,
            line,
        );
        k.ell(
            Vec3::new(bx, by + h + 0.01, z + 0.05),
            Vec3::new(0.013, 0.012, 0.01),
            Quat::IDENTITY,
            Color::WHITE,
            line,
        );
    }
    for (j, c) in [hex(0xD5ECFF), hex(0xFFE0EA), hex(0xE3F7E8)]
        .into_iter()
        .enumerate()
    {
        let ty = s.y + 0.026 + j as f32 * 0.032;
        k.ell(
            Vec3::new(s.x + 0.125, ty, z + 0.05),
            Vec3::new(0.07, 0.016, 0.024),
            Quat::IDENTITY,
            c,
            line,
        );
    }
    // A few bubbles floating up.
    for (px, py, r) in [
        (470.0, 330.0, 22.0),
        (430.0, 260.0, 13.0),
        (830.0, 300.0, 18.0),
        (870.0, 240.0, 10.0),
        (520.0, 200.0, 9.0),
    ] {
        let p = wall_at(px, py);
        k.bubble(Vec3::new(p.x * 1.15, p.y + 0.05, z + 0.08), r * 0.0016);
    }
}

/// The garden: sky, sun, clouds, hills, trees, lawn and flowers.
pub fn garden(k: &mut Kit) {
    let sky_z = -4.0;
    k.wall((-8.0, 8.0), (-1.0, 4.0), sky_z, 4, 24, |_, y| {
        mixc(hex(0xFFE9F2), hex(0xCFEAFF), (y / 2.0).clamp(0.0, 1.0))
    });
    // The sun with its glow.
    let sun = Vec3::new(1.55, 1.15, sky_z + 0.05);
    k.glow(sun + Vec3::new(0.0, 0.0, 0.01), 0.75, hex(0xFFF6D8), 0.85);
    let disc = ellipse(sun.truncate(), Vec2::splat(0.22), 48);
    k.fill(&disc, sun.z + 0.02, |_| lin(hex(0xFFF3C4)), false);
    k.rim(&disc, sun.z + 0.03, 0.022, hex(0xF3D79A));
    k.cloud(Vec3::new(-1.5, 1.25, sky_z + 0.2), 0.0062);
    k.cloud(Vec3::new(0.1, 1.42, sky_z + 0.2), 0.0045);
    k.cloud(Vec3::new(0.95, 0.88, sky_z + 0.2), 0.005);
    k.cloud(Vec3::new(-3.0, 0.8, sky_z + 0.2), 0.005);
    k.cloud(Vec3::new(2.9, 1.55, sky_z + 0.2), 0.004);
    // Rolling mint hills far off.
    for (x, w, h) in [
        (-3.4f32, 1.8f32, 0.55f32),
        (-1.6, 1.5, 0.42),
        (0.2, 1.9, 0.5),
        (2.0, 1.6, 0.45),
        (3.7, 1.8, 0.55),
    ] {
        k.ell(
            Vec3::new(x, 0.0, -3.6),
            Vec3::new(w, h, 0.25),
            Quat::IDENTITY,
            hex(0xD6F1DC),
            Some((hex(0xAED6BC), 0.02)),
        );
    }
    // Lollipop trees.
    for (x, z, s, c) in [
        (-1.9f32, -3.1f32, 0.0042f32, hex(0xA8DEB8)),
        (2.0, -3.15, 0.0048, hex(0xA8DEB8)),
        (1.25, -3.35, 0.003, hex(0xBFE5C2)),
        (-3.0, -3.3, 0.004, hex(0xBFE5C2)),
        (3.2, -3.3, 0.0038, hex(0xA8DEB8)),
    ] {
        k.tree(Vec3::new(x, 0.0, z), s, c);
    }
    // The lawn, lighter far off; a soft line where it meets the hills.
    k.floor((-8.0, 8.0), (-3.55, 3.0), 0.0, 8, 24, |_, z| {
        mixc(
            hex(0xD3F2D0),
            hex(0xBDE8C3),
            ((z + 3.5) / 4.0).clamp(0.0, 1.0),
        )
    });
    // Little flowers in the grass.
    let petals = [Color::WHITE, hex(0xFFC9D8), hex(0xD8CBFF)];
    for i in 0..26u32 {
        let x = -2.6 + hash(i + 90) * 5.2;
        let z = -2.4 + hash(i + 120) * 2.6;
        // (Not under the animals.)
        if z > -0.5 && x.abs() < 1.2 {
            continue;
        }
        k.flower(
            Vec3::new(x, 0.004, z),
            0.0016 + 0.0008 * hash(i + 7),
            petals[i as usize % 3],
        );
    }
}

fn hash(i: u32) -> f32 {
    let mut h = i.wrapping_mul(0x9e37_79b9) ^ 0x85eb_ca6b;
    h = (h ^ (h >> 15)).wrapping_mul(0xc2b2_ae35);
    ((h ^ (h >> 13)) & 0xffff) as f32 / 65535.0
}

/// A lane's furniture under its animal at x (and its soft shadow).
pub fn furnish(k: &mut Kit, x: f32, set: Set, pair: bool) {
    let w = if pair { 0.78 } else { 1.0 };
    match set {
        Set::Scale => {
            // A lilac mat on the exam table (the scale reads on it).
            let pts = [
                Vec2::new(-0.31, 0.2),
                Vec2::new(0.31, 0.2),
                Vec2::new(0.25, -0.16),
                Vec2::new(-0.25, -0.16),
            ]
            .map(|p| Vec2::new(x + p.x * w, p.y));
            let loop_pts = round_poly(&pts, 0.02);
            k.floor_fill(&loop_pts, 0.002, |_| lin(hex(0xEEE6FB)));
            k.rim_floor(&loop_pts, 0.004, 0.006, hex(0xC9B6E6));
        }
        Set::Mat => {
            // A scalloped pink grooming mat.
            let pts: Vec<Vec2> = (0..140)
                .map(|i| {
                    let a = i as f32 / 140.0 * std::f32::consts::TAU;
                    let r = 1.0 + 0.025 * (14.0 * a).cos();
                    Vec2::new(x + a.cos() * 0.36 * w * r, a.sin() * 0.2 * r)
                })
                .collect();
            k.floor_fill(&pts, 0.002, |_| lin(hex(0xFFF0F6)));
            k.rim_floor(&pts, 0.004, 0.005, hex(0xF0B9CC));
        }
        Set::Tub | Set::Pool => {
            // A soft round tub (mint for the bath, blue for the pool) with
            // water in it.
            let (rim, line) = if set == Set::Tub {
                (hex(0xCDEFE3), hex(0x9FD3C1))
            } else {
                (hex(0xBFE3FA), hex(0x8FC3E6))
            };
            let pts = ellipse(Vec2::new(x, 0.0), Vec2::new(0.32 * w, 0.19), 48);
            let water: Vec<Vec2> = pts
                .iter()
                .map(|p| Vec2::new(x + (p.x - x) * 0.97, p.y * 0.97))
                .collect();
            let c = hex(0xA9DDF7);
            k.floor_blend(&water, 0.018, |_| lina(c, 0.75));
            k.band_floor(&pts, 0.02, 0.02, rim, Some((line, 0.004)));
        }
        Set::Blanket => {
            // A pink gingham picnic blanket.
            let (hw, d0, d1) = (0.42 * w, -0.18, 0.3);
            k.floor((x - hw, x + hw), (d0, d1), 0.002, 32, 20, |px, pz| {
                let a = ((px - x) / 0.05).floor() as i32 % 2 == 0;
                let b = ((pz / 0.05).floor() as i32).rem_euclid(2) == 0;
                match (a, b) {
                    (true, true) => hex(0xFFC8D6),
                    (false, false) => hex(0xFFEFF3),
                    _ => hex(0xFFDDE6),
                }
            });
            let edge = [
                Vec2::new(x - hw, d1),
                Vec2::new(x + hw, d1),
                Vec2::new(x + hw, d0),
                Vec2::new(x - hw, d0),
            ];
            k.rim_floor(&edge, 0.004, 0.005, hex(0xE7A6B8));
        }
    }
    let y = if matches!(set, Set::Tub | Set::Pool) {
        0.032
    } else {
        0.006
    };
    k.shadow(Vec3::new(x, y, 0.02), Vec2::new(0.26 * w, 0.1));
}

/// A polygon with its corners rounded.
fn round_poly(pts: &[Vec2], r: f32) -> Vec<Vec2> {
    let n = pts.len();
    let mut out = Vec::new();
    for i in 0..n {
        let (a, b, c) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
        let p = b + (a - b).normalize_or_zero() * r;
        let q = b + (c - b).normalize_or_zero() * r;
        for k in 0..=4 {
            let t = k as f32 / 4.0;
            let u = 1.0 - t;
            out.push(p * (u * u) + b * (2.0 * u * t) + q * (t * t));
        }
    }
    out
}

impl Kit {
    /// A drawn line round a shape lying on the floor (points are x, z).
    pub fn rim_floor(&mut self, pts: &[Vec2], y: f32, r: f32, col: Color) {
        // (Corners kept: a sharp corner gets a few points round it.)
        let p = flat_loop(&round_poly(pts, r * 1.5), y, r, col);
        self.flat.add(&p);
    }

    /// A see-through shape lying on the floor (water).
    pub fn floor_blend(&mut self, pts: &[Vec2], y: f32, f: impl Fn(Vec2) -> [f32; 4]) {
        floor_fan(&mut self.blend, pts, y, f);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_set_is_a_few_light_meshes() {
        for place in [Place::Vet, Place::Salon, Place::Play] {
            for n in [1, 2] {
                let mut k = Kit::default();
                room(&mut k, place, n);
                let tris = (k.toon.m.idx.len() + k.flat.m.idx.len() + k.blend.m.idx.len()) / 3;
                assert!(tris < 120_000, "{place:?} {n}: {tris}");
                assert!(!k.flat.m.idx.is_empty());
            }
        }
        for set in [Set::Scale, Set::Mat, Set::Tub, Set::Pool, Set::Blanket] {
            let mut k = Kit::default();
            furnish(&mut k, 0.42, set, true);
            assert!(
                !k.flat.m.idx.is_empty() || !k.toon.m.idx.is_empty(),
                "{set:?}"
            );
            assert!(!k.blend.m.idx.is_empty(), "{set:?} has its shadow");
        }
    }

    #[test]
    fn the_concepts_layout_maps_onto_the_wall() {
        assert!(wall_at(640.0, 360.0).distance(Vec2::new(0.0, 0.157)) < 1e-5);
        let w = wall_at(250.0, 175.0);
        assert!(w.x < -0.5 && w.y > 0.4);
    }

    #[test]
    fn loops_have_outward_normals() {
        let pts = ellipse(Vec2::ZERO, Vec2::new(0.3, 0.2), 24);
        let p = loop_tube(&pts, 0.0, 0.01, 8, [1.0; 4]);
        for (q, n) in p.m.pos.iter().zip(&p.m.nrm) {
            let q = Vec3::from(*q);
            let n = Vec3::from(*n);
            // Out of the band's own centre line.
            let c = q - n * 0.01;
            assert!((q - c).dot(n) > 0.0);
        }
    }
}
