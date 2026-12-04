//! Procedural art: everything in the jungle is built from code (no model
//! files), into `Mesh3`s the engine uploads once.
//!
//! - Dressed stone: chamfered blocks with smooth normals, chipped faces
//!   (noise displacement), AO baked into the vertex colours towards the
//!   base and lighter worn edges; a plain 12-triangle twin for distance.
//! - Plants: fern fronds with paired leaflets (close up only), plain
//!   fronds, grass tufts, broad leaves, small palms, canopy clumps,
//!   hanging vines. The vertex alpha is the wind weight (0 at the root)
//!   for the foliage shader; everything is opaque geometry (no alpha
//!   test), which keeps early-Z working on the phone's tiled GPU.
//! - The temple, two ways: the full carved pyramid near, and a plain
//!   stand-in of a few hundred triangles beyond 80 m.

use std::f32::consts::{PI, TAU};

use dadtainment_sdk::Vec2;
use dadtainment_sdk::scene3d::{Mesh3, Quat, Tf3, Vec3};

use crate::course::Rand;

// ---------------------------------------------------------------- noise

fn hash2(x: i32, y: i32) -> f32 {
    let mut h = (x as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((y as u32).wrapping_mul(668_265_263));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    (h ^ (h >> 16)) as f32 / u32::MAX as f32
}

/// Smooth value noise, 0..1.
pub fn vnoise(x: f32, y: f32) -> f32 {
    let (xi, yi) = (x.floor(), y.floor());
    let (fx, fy) = (x - xi, y - yi);
    let (sx, sy) = (fx * fx * (3. - 2. * fx), fy * fy * (3. - 2. * fy));
    let (i, j) = (xi as i32, yi as i32);
    let (a, b, c, d) = (
        hash2(i, j),
        hash2(i + 1, j),
        hash2(i, j + 1),
        hash2(i + 1, j + 1),
    );
    a + (b - a) * sx + (c - a) * sy + (a - b - c + d) * sx * sy
}

pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// ---------------------------------------------------------------- palette

/// One look's colours (linear RGB). The art is built per look, so the
/// look can be swapped between rounds.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub stone: [Vec3; 3],
    pub moss: Vec3,
    pub wood: Vec3,
    pub leaf_dark: Vec3,
    pub leaf_light: Vec3,
    pub leaf_tip: Vec3,
    pub flower: Vec3,
    pub gold: Vec3,
    pub ground: [Vec3; 2],
    pub sky_zenith: Vec3,
    pub sky_horizon: Vec3,
    /// Gold trims, idols and capitals (Golden Ruins), else stone.
    pub golden: bool,
}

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

// ---------------------------------------------------------------- builder

/// A mesh being built: every vertex has a uv and a colour (alpha: wind).
#[derive(Default)]
pub struct Mb {
    pub m: Mesh3,
    /// Target edge length on block faces (bigger: coarser, for far art).
    pub seg: f32,
}

impl Mb {
    pub fn new() -> Mb {
        Mb {
            m: Mesh3::new(),
            seg: 0.9,
        }
    }

    pub fn tris(&self) -> usize {
        self.m.idx.len() / 3
    }

    pub fn v(&mut self, p: Vec3, n: Vec3, uv: Vec2, col: Vec3, w: f32) -> u32 {
        self.m.pos.push(p.to_array());
        self.m.nrm.push(n.to_array());
        self.m.uv.push(uv.to_array());
        self.m.col.push([col.x, col.y, col.z, w]);
        (self.m.pos.len() - 1) as u32
    }

    pub fn t(&mut self, a: u32, b: u32, c: u32) {
        self.m.idx.extend([a, b, c]);
    }

    /// a, b, c, d counter-clockwise seen from the front; flat-shaded.
    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, col: Vec3, w: f32) {
        let n = (b - a).cross(d - a).normalize_or_zero();
        let uv = |p: Vec3| Vec2::new(p.x + p.z, p.y) * 0.4;
        let ia = self.v(a, n, uv(a), col, w);
        let ib = self.v(b, n, uv(b), col, w);
        let ic = self.v(c, n, uv(c), col, w);
        let id = self.v(d, n, uv(d), col, w);
        self.t(ia, ib, ic);
        self.t(ia, ic, id);
    }

    /// A dressed stone block (see the module notes). `top` tints the
    /// up-facing parts a little (moss).
    pub fn block(
        &mut self,
        ctr: Vec3,
        h: Vec3,
        rot: Quat,
        col: Vec3,
        top: Option<Vec3>,
        rough: f32,
    ) {
        let faces = [
            (Vec3::X, Vec3::Y, Vec3::Z),
            (Vec3::NEG_X, Vec3::Z, Vec3::Y),
            (Vec3::Y, Vec3::Z, Vec3::X),
            (Vec3::NEG_Y, Vec3::X, Vec3::Z),
            (Vec3::Z, Vec3::X, Vec3::Y),
            (Vec3::NEG_Z, Vec3::Y, Vec3::X),
        ];
        let r = (h.min_element() * 0.3).min(0.3);
        let ih = h - Vec3::splat(r);
        let amp = (h.min_element() * 0.07).min(0.09) * rough;
        let seg = self.seg.max(0.9);
        let grid = |hx: f32| -> Vec<f32> {
            let inner = hx - r;
            if inner <= 1e-4 {
                return vec![-hx, hx];
            }
            let k = ((2.0 * inner) / seg).ceil().clamp(1.0, 8.0) as usize;
            let mut g = vec![-hx];
            g.extend((0..=k).map(|i| -inner + 2.0 * inner * i as f32 / k as f32));
            g.push(hx);
            g
        };
        // Resting on the ground: its underside is never seen.
        let bottom_hidden = (rot * Vec3::Y).y > 0.9 && ctr.y - h.y < 0.05;
        for (n, u, v) in faces {
            if n == Vec3::NEG_Y && bottom_hidden {
                continue;
            }
            let (hu, hv, hn) = (
                (u * h).abs().max_element(),
                (v * h).abs().max_element(),
                (n * h).abs().max_element(),
            );
            let (gu, gv) = (grid(hu), grid(hv));
            let base = self.m.pos.len() as u32;
            for &sv in &gv {
                for &su in &gu {
                    let q = n * hn + u * su + v * sv;
                    let inner = q.clamp(-ih, ih);
                    let nn = (q - inner).normalize_or(n);
                    let lp = inner + nn * r;
                    let mut p = ctr + rot * lp;
                    let wn = rot * nn;
                    let nz = vnoise(p.x * 1.7 + p.z * 0.61, p.y * 1.7 + p.z * 0.37) * 0.6
                        + vnoise(p.z * 4.1 + p.x * 0.3, p.y * 4.1 - p.x * 0.2) * 0.4;
                    p += wn * (nz - 0.5) * 2.0 * amp;
                    // Baked AO towards the base, lighter worn edges, a tint.
                    let edge = 1.0 - nn.abs().max_element();
                    let ao = 0.62 + 0.38 * smoothstep(-h.y, -h.y + h.y.min(0.6), lp.y);
                    let tint = 0.86 + 0.28 * vnoise(p.x * 0.7 + 11.0, p.z * 0.7 + p.y * 0.5);
                    let c = if wn.y > 0.55 {
                        col.lerp(top.unwrap_or(col), 0.35)
                    } else {
                        col
                    };
                    self.v(
                        p,
                        wn,
                        Vec2::new(p.x + p.z, p.y) * 0.4,
                        c * ao * tint * (1.0 + edge * 0.5),
                        0.0,
                    );
                }
            }
            let (nu, nv) = (gu.len() as u32, gv.len() as u32);
            for j in 0..nv - 1 {
                for i in 0..nu - 1 {
                    let a = base + j * nu + i;
                    self.t(a, a + 1, a + nu + 1);
                    self.t(a, a + nu + 1, a + nu);
                }
            }
        }
    }

    /// A plain 12-triangle box (the far twin of a block).
    pub fn plain_box(&mut self, ctr: Vec3, h: Vec3, rot: Quat, col: Vec3, top: Option<Vec3>) {
        let faces = [
            (Vec3::X, Vec3::Y, Vec3::Z),
            (Vec3::NEG_X, Vec3::Z, Vec3::Y),
            (Vec3::Y, Vec3::Z, Vec3::X),
            (Vec3::Z, Vec3::X, Vec3::Y),
            (Vec3::NEG_Z, Vec3::Y, Vec3::X),
        ];
        for (n, u, v) in faces {
            let pt = |su: f32, sv: f32| ctr + rot * ((n + u * su + v * sv) * h);
            let c = if n == Vec3::Y {
                col.lerp(top.unwrap_or(col), 0.35)
            } else {
                col * 0.85
            };
            self.quad(pt(-1., -1.), pt(1., -1.), pt(1., 1.), pt(-1., 1.), c, 0.0);
        }
    }

    /// A tapered tube from a to b.
    #[allow(clippy::too_many_arguments)]
    pub fn tube(
        &mut self,
        a: Vec3,
        b: Vec3,
        r0: f32,
        r1: f32,
        sides: usize,
        c0: Vec3,
        c1: Vec3,
        w0: f32,
        w1: f32,
    ) {
        let ax = (b - a).normalize_or(Vec3::Y);
        let s = if ax.y.abs() < 0.9 {
            ax.cross(Vec3::Y).normalize()
        } else {
            ax.cross(Vec3::X).normalize()
        };
        let t = ax.cross(s);
        let base = self.m.pos.len() as u32;
        for k in 0..=sides {
            let ang = k as f32 / sides as f32 * TAU;
            let dir = s * ang.cos() + t * ang.sin();
            let u = k as f32 / sides as f32;
            self.v(a + dir * r0, dir, Vec2::new(u, 0.0), c0, w0);
            self.v(b + dir * r1, dir, Vec2::new(u, 1.0), c1, w1);
        }
        for k in 0..sides as u32 {
            let i = base + k * 2;
            self.t(i, i + 2, i + 1);
            self.t(i + 1, i + 2, i + 3);
        }
    }

    /// A leaf, frond or blade along a ballistic spine (`blade`: tapering
    /// from the root rather than leaf-shaped).
    #[allow(clippy::too_many_arguments)]
    pub fn leaf(
        &mut self,
        base: Vec3,
        dir: Vec3,
        len: f32,
        width: f32,
        rise: f32,
        droop: f32,
        segs: usize,
        c0: Vec3,
        c1: Vec3,
        w0: f32,
        w1: f32,
        crease: f32,
        blade: bool,
    ) {
        let first = self.m.pos.len() as u32;
        let side = dir.cross(Vec3::Y).normalize_or(Vec3::X);
        for k in 0..=segs {
            let u = k as f32 / segs as f32;
            let spine = base + dir * len * u + Vec3::Y * len * (rise * u - droop * u * u);
            let tan = (dir + Vec3::Y * (rise - 2.0 * droop * u)).normalize_or(Vec3::Y);
            let n = side.cross(tan).normalize_or(Vec3::Y);
            let wd = if blade {
                width * (1.0 - u * 0.92)
            } else {
                width * (PI * u.powf(0.65)).sin()
            };
            let col = c0.lerp(c1, u);
            let w = w0 + (w1 - w0) * u * u;
            self.v(spine - side * wd, n, Vec2::new(0.0, u), col * 0.85, w);
            self.v(spine + n * crease * wd, n, Vec2::new(0.5, u), col, w);
            self.v(spine + side * wd, n, Vec2::new(1.0, u), col * 0.85, w);
        }
        for k in 0..segs as u32 {
            let a = first + k * 3;
            let b = a + 3;
            self.t(a, b, a + 1);
            self.t(a + 1, b, b + 1);
            self.t(a + 1, b + 1, a + 2);
            self.t(a + 2, b + 1, b + 2);
        }
    }

    /// A real fern frond: a thin stem with paired leaflets that grow then
    /// shrink along it.
    #[allow(clippy::too_many_arguments)]
    pub fn frond(
        &mut self,
        base: Vec3,
        dir: Vec3,
        len: f32,
        width: f32,
        rise: f32,
        droop: f32,
        segs: usize,
        c0: Vec3,
        c1: Vec3,
    ) {
        self.leaf(
            base,
            dir,
            len,
            width * 0.12,
            rise,
            droop,
            segs,
            c0,
            c1,
            0.0,
            1.0,
            0.0,
            true,
        );
        let side = dir.cross(Vec3::Y).normalize_or(Vec3::X);
        let n = segs * 2;
        for k in 1..n {
            let u = k as f32 / n as f32;
            let spine = base + dir * len * u + Vec3::Y * len * (rise * u - droop * u * u);
            let tan = (dir + Vec3::Y * (rise - 2.0 * droop * u)).normalize_or(Vec3::Y);
            let pl = width * 2.3 * (PI * u.powf(0.7)).sin().max(0.15);
            let col = c0.lerp(c1, u);
            let w = u * u;
            for s in [-1.0f32, 1.0] {
                let sd = side * s;
                let tip = spine + sd * pl + tan * pl * 0.45 - Vec3::Y * pl * 0.25;
                let mid = spine + sd * pl * 0.5 + tan * pl * 0.2;
                let nrm = sd.cross(tan).normalize_or(Vec3::Y);
                let nrm = if nrm.y < 0.0 { -nrm } else { nrm };
                let a = self.v(spine, nrm, Vec2::new(0.5, u), col * 0.8, w);
                let b = self.v(mid + tan * pl * 0.16, nrm, Vec2::new(0.8, u), col, w);
                let c = self.v(tip, nrm, Vec2::new(1.0, u), col * 1.1, w * 1.2);
                let d = self.v(mid - tan * pl * 0.16, nrm, Vec2::new(0.8, u), col, w);
                self.t(a, b, c);
                self.t(a, c, d);
            }
        }
    }
}

// ---------------------------------------------------------------- plants

/// How much detail a plant gets: leaflets close up, plain fronds in the
/// middle distance, the sparse far set.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Detail {
    Near,
    Mid,
    Far,
}

pub fn fern(m: &mut Mb, r: &mut Rand, p: &Palette, pos: Vec3, s: f32, d: Detail) {
    let n = if d == Detail::Near {
        4 + (r.f() * 3.0) as usize
    } else {
        6 + (r.f() * 3.0) as usize
    };
    let a0 = r.r(0.0, TAU);
    for f in 0..n {
        let a = a0 + f as f32 / n as f32 * TAU + r.r(-0.25, 0.25);
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let tip = p.leaf_light.lerp(p.leaf_tip, r.r(0.0, 0.5));
        let (len, rise, droop) = (s * r.r(0.9, 1.5), r.r(0.7, 1.3), r.r(0.9, 1.4));
        match d {
            Detail::Near => m.frond(pos, dir, len, s * 0.2, rise, droop, 4, p.leaf_dark, tip),
            Detail::Mid => m.leaf(
                pos,
                dir,
                len,
                s * 0.2,
                rise,
                droop,
                4,
                p.leaf_dark,
                tip,
                0.0,
                1.0,
                0.3,
                false,
            ),
            Detail::Far => m.leaf(
                pos,
                dir,
                len,
                s * 0.22,
                rise,
                droop,
                2,
                p.leaf_dark,
                tip,
                0.0,
                1.0,
                0.0,
                false,
            ),
        }
    }
}

pub fn grass(m: &mut Mb, r: &mut Rand, p: &Palette, pos: Vec3, s: f32) {
    for _ in 0..7 {
        let a = r.r(0.0, TAU);
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let tip = p.leaf_light.lerp(p.leaf_tip, r.r(0.2, 0.9));
        m.leaf(
            pos + dir * 0.05,
            dir,
            s * r.r(0.25, 0.4),
            s * 0.05,
            r.r(2.5, 4.5),
            r.r(1.0, 2.2),
            3,
            p.leaf_dark,
            tip,
            0.0,
            0.8,
            0.0,
            true,
        );
    }
}

/// Broad leaves on stalks, sometimes with flowers (into `fl`).
pub fn broadleaf(
    m: &mut Mb,
    fl: Option<&mut Mb>,
    r: &mut Rand,
    p: &Palette,
    pos: Vec3,
    s: f32,
    segs: usize,
) {
    let n = 3 + (r.f() * 3.0) as usize;
    let a0 = r.r(0.0, TAU);
    for f in 0..n {
        let a = a0 + f as f32 / n as f32 * TAU + r.r(-0.3, 0.3);
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let h = s * r.r(0.5, 1.1);
        let top = pos + dir * h * 0.25 + Vec3::Y * h;
        m.tube(
            pos,
            top,
            0.03 * s,
            0.02 * s,
            3,
            p.leaf_dark,
            p.leaf_light,
            0.0,
            0.4,
        );
        m.leaf(
            top,
            dir,
            s * r.r(1.0, 1.4),
            s * 0.42,
            r.r(0.2, 0.6),
            r.r(0.6, 1.0),
            segs,
            p.leaf_light * 0.8,
            p.leaf_light.lerp(p.leaf_tip, 0.3),
            0.4,
            1.3,
            0.18,
            false,
        );
    }
    if let Some(fl) = fl {
        if r.f() < 0.45 {
            let top = pos + Vec3::Y * s * 1.2;
            for k in 0..4 {
                let q = top + Vec3::Y * k as f32 * 0.14 * s;
                let d = Vec3::new((k as f32 * 2.1).cos(), 0.0, (k as f32 * 2.1).sin());
                fl.leaf(
                    q,
                    d,
                    0.22 * s,
                    0.07 * s,
                    0.6,
                    0.2,
                    2,
                    p.flower * 0.8,
                    p.flower,
                    0.6,
                    0.8,
                    0.3,
                    false,
                );
            }
        }
    }
}

pub fn palm(m: &mut Mb, wood: &mut Mb, r: &mut Rand, p: &Palette, pos: Vec3, h: f32, segs: usize) {
    let lean = Vec3::new(r.r(-0.3, 0.3), 1.0, r.r(-0.3, 0.3)).normalize();
    let top = pos + lean * h;
    wood.tube(pos, top, 0.22, 0.14, 6, p.wood * 0.8, p.wood, 0.0, 0.0);
    for f in 0..9 {
        let a = f as f32 / 9.0 * TAU + r.r(-0.2, 0.2);
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        m.leaf(
            top,
            dir,
            r.r(2.4, 3.4),
            0.42,
            r.r(0.3, 0.9),
            r.r(1.0, 1.6),
            segs + 1,
            p.leaf_dark,
            p.leaf_light,
            0.3,
            1.8,
            0.35,
            false,
        );
    }
}

/// A clump of canopy leaves around `c`. `stand_in`: the distant version,
/// a handful of big leaves that keep the clump's silhouette and colour.
pub fn clump(m: &mut Mb, r: &mut Rand, p: &Palette, c: Vec3, rad: f32, k: usize, stand_in: bool) {
    let (k, segs, width) = if stand_in {
        ((k / 4).max(3), 2, 0.55)
    } else {
        (k, 4, 0.22)
    };
    for _ in 0..k {
        let a = r.r(0.0, TAU);
        let el = r.r(-0.4, 0.9);
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let base = c + Vec3::new(a.cos() * rad * 0.25, el * rad * 0.35, a.sin() * rad * 0.25);
        let tip = p.leaf_dark.lerp(p.leaf_light, r.r(0.2, 0.8));
        m.leaf(
            base,
            dir,
            rad * r.r(0.7, 1.05),
            rad * width,
            el * 0.8 + 0.2,
            r.r(0.5, 0.9),
            segs,
            p.leaf_dark * 0.7,
            tip,
            0.15,
            0.45,
            0.25,
            false,
        );
    }
}

/// A canopy tree: trunk and buttress roots into `wood`, the crown into
/// `crown` (near) and `far` (its stand-in), branches over the path and
/// hanging vines when `over_path`.
#[allow(clippy::too_many_arguments)]
pub fn tree(
    wood: &mut Mb,
    crown: &mut Mb,
    far: &mut Mb,
    r: &mut Rand,
    p: &Palette,
    pos: Vec3,
    h: f32,
    toward: f32,
    over_path: bool,
) {
    let top = pos + Vec3::new(toward * r.r(0.5, 2.5), h, r.r(-1.0, 1.0));
    let rad = r.r(0.45, 0.8);
    let mid = pos.lerp(top, 0.5) + Vec3::new(r.r(-0.5, 0.5), 0.0, r.r(-0.5, 0.5));
    let bark = p.wood;
    wood.tube(
        pos - Vec3::Y * 2.0,
        mid,
        rad * 1.2,
        rad * 0.85,
        7,
        bark * 0.7,
        bark,
        0.0,
        0.0,
    );
    wood.tube(
        mid,
        top,
        rad * 0.85,
        rad * 0.5,
        7,
        bark,
        bark * 1.1,
        0.0,
        0.0,
    );
    for k in 0..4 {
        let a = k as f32 * TAU / 4.0 + r.r(-0.35, 0.35);
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        let reach = rad * r.r(2.6, 3.6);
        let pts = [
            pos + d * rad * 0.6 + Vec3::Y * 2.2,
            pos + d * rad * 1.3 + Vec3::Y * 0.9,
            pos + d * reach * 0.75 + Vec3::Y * 0.15,
            pos + d * reach - Vec3::Y * 0.4,
        ];
        let rr = [rad * 0.5, rad * 0.42, rad * 0.25, rad * 0.1];
        for s in 0..3 {
            wood.tube(
                pts[s],
                pts[s + 1],
                rr[s],
                rr[s + 1],
                5,
                bark * 0.8,
                bark * 0.7,
                0.0,
                0.0,
            );
        }
    }
    let clumps = 3 + (r.f() * 3.0) as usize;
    for k in 0..clumps {
        let off = Vec3::new(
            r.r(-4.0, 4.0) + toward * k as f32 * 1.2,
            r.r(-1.5, 2.0),
            r.r(-4.0, 4.0),
        );
        let mut cc = top + off;
        // Crowns keep off the path so the sky (and the temple) shows ahead.
        if !over_path && cc.x.abs() < 8.0 {
            cc.x = 8.0 * pos.x.signum();
        }
        wood.tube(
            top - Vec3::Y * 1.5,
            cc,
            rad * 0.4,
            rad * 0.15,
            5,
            bark,
            bark,
            0.0,
            0.0,
        );
        let cr = r.r(2.6, 4.2);
        let seed = r.0;
        clump(crown, r, p, cc, cr, 18, false);
        let mut r2 = Rand(seed);
        clump(far, &mut r2, p, cc, cr, 18, true);
    }
    if over_path && r.f() < 0.75 {
        let reach = Vec3::new(-pos.x + r.r(-2.0, 2.0), r.r(-3.0, -1.0), r.r(-3.0, 3.0));
        let tip = top + reach;
        wood.tube(
            top - Vec3::Y * 2.5,
            tip,
            rad * 0.35,
            rad * 0.12,
            5,
            bark,
            bark,
            0.0,
            0.0,
        );
        let cr = r.r(2.4, 3.6);
        let seed = r.0;
        clump(crown, r, p, tip, cr, 14, false);
        clump(far, &mut Rand(seed), p, tip, cr, 14, true);
        for _ in 0..3 {
            let q = top.lerp(tip, r.r(0.3, 1.0)) + Vec3::new(0.0, -0.3, r.r(-1.0, 1.0));
            let len = r.r(4.0, 9.0);
            crown.leaf(
                q,
                Vec3::X * 0.02,
                len,
                0.05,
                -1.0,
                0.0,
                6,
                p.leaf_dark,
                p.leaf_light * 0.8,
                0.1,
                1.6,
                0.0,
                true,
            );
        }
    }
}

// ---------------------------------------------------------------- pieces

/// The temple: stepped tiers with inset courses and a carved frieze, a
/// grand stair with balustrades, a shrine with a roof comb. `stand_in`:
/// the same silhouette as a few plain boxes (beyond 80 m). The front of
/// the lowest tier is at z = 0, the temple rising towards -z.
pub fn temple(stone: &mut Mb, gold: &mut Mb, p: &Palette, stand_in: bool) {
    let tiers = 9;
    let hh = 6.2;
    let cz = -34.0;
    let put = |m: &mut Mb, c: Vec3, h: Vec3, col: Vec3| {
        if stand_in {
            m.plain_box(c, h, Quat::IDENTITY, col, Some(p.moss))
        } else {
            m.block(c, h, Quat::IDENTITY, col, Some(p.moss), 1.0)
        }
    };
    for k in 0..tiers {
        let y = -1.5 + k as f32 * hh + hh * 0.5;
        let half = Vec3::new(40.0 - k as f32 * 3.9, hh * 0.5, 34.0 - k as f32 * 3.2);
        let sc = p.stone[k % 3] * 0.92;
        put(
            stone,
            Vec3::new(0.0, y - hh * 0.12, cz),
            Vec3::new(half.x, hh * 0.38, half.z),
            sc,
        );
        put(
            stone,
            Vec3::new(0.0, y + hh * 0.3, cz),
            Vec3::new(half.x - 0.6, hh * 0.2, half.z - 0.6),
            sc * 0.9,
        );
        if stand_in {
            continue;
        }
        let trim = Vec3::new(0.0, y + hh * 0.27, cz + half.z - 0.45);
        if p.golden {
            gold.block(
                trim,
                Vec3::new(half.x - 0.8, 0.22, 0.25),
                Quat::IDENTITY,
                p.gold,
                None,
                0.2,
            );
        } else {
            stone.block(
                trim,
                Vec3::new(half.x - 0.8, 0.22, 0.25),
                Quat::IDENTITY,
                p.stone[2],
                None,
                1.0,
            );
        }
        let n = ((half.x * 2.0) / 3.2) as i32;
        for i in 0..n {
            let x = -half.x + 1.6 + i as f32 * 3.2;
            if x.abs() < 7.5 {
                continue;
            }
            stone.block(
                Vec3::new(x, y - hh * 0.1, cz + half.z + 0.15),
                Vec3::new(1.15, hh * 0.24, 0.25),
                Quat::IDENTITY,
                sc * 0.82,
                Some(p.moss),
                1.0,
            );
            stone.block(
                Vec3::new(x, y - hh * 0.1, cz + half.z + 0.42),
                Vec3::new(0.45, hh * 0.12, 0.12),
                Quat::IDENTITY,
                sc * 1.05,
                None,
                1.0,
            );
        }
    }
    let top = -1.5 + tiers as f32 * hh;
    let depth = 34.0 - 3.2 * (tiers - 1) as f32 + 2.0;
    if stand_in {
        // The stair as one slope.
        let run = (top + 1.5).hypot(depth);
        let ang = (top + 1.5).atan2(depth);
        stone.plain_box(
            Vec3::new(0.0, top * 0.5, 2.0 - depth * 0.5),
            Vec3::new(5.2, 0.6, run * 0.5),
            Quat::from_rotation_x(ang),
            p.stone[2],
            Some(p.moss),
        );
    } else {
        for k in 0..30 {
            let u = k as f32 / 30.0;
            stone.block(
                Vec3::new(0.0, -1.5 + u * top + 0.5, 2.0 - u * depth),
                Vec3::new(5.2, 0.55, 0.9),
                Quat::IDENTITY,
                p.stone[2],
                Some(p.moss),
                1.0,
            );
        }
        let run = (top + 1.5).hypot(depth);
        let ang = (top + 1.5).atan2(depth);
        for s in [-1.0f32, 1.0] {
            stone.block(
                Vec3::new(s * 6.2, top * 0.5, 2.0 - depth * 0.5),
                Vec3::new(0.9, 0.8, run * 0.5),
                Quat::from_rotation_x(ang),
                p.stone[0],
                Some(p.moss),
                1.0,
            );
            let head = Vec3::new(s * 6.2, 0.8, 3.4);
            if p.golden {
                gold.block(
                    head,
                    Vec3::new(1.1, 1.0, 1.4),
                    Quat::IDENTITY,
                    p.gold,
                    None,
                    0.2,
                );
            } else {
                stone.block(
                    head,
                    Vec3::new(1.1, 1.0, 1.4),
                    Quat::IDENTITY,
                    p.stone[0],
                    Some(p.moss),
                    1.0,
                );
            }
        }
    }
    let shrine = Vec3::new(0.0, top + 5.0, cz);
    put(stone, shrine, Vec3::new(8.0, 5.0, 6.0), p.stone[0]);
    if !stand_in {
        stone.block(
            shrine + Vec3::new(0.0, -1.2, 6.0),
            Vec3::new(1.8, 3.0, 0.3),
            Quat::IDENTITY,
            Vec3::splat(0.02),
            None,
            0.0,
        );
    }
    let crown = shrine + Vec3::new(0.0, 5.4, 0.0);
    if p.golden {
        gold.block(
            crown,
            Vec3::new(8.6, 0.5, 6.6),
            Quat::IDENTITY,
            p.gold,
            None,
            0.2,
        );
    } else {
        put(stone, crown, Vec3::new(8.6, 0.5, 6.6), p.stone[1]);
    }
    for (i, w) in [6.5f32, 5.2, 3.8].iter().enumerate() {
        put(
            stone,
            shrine + Vec3::new(0.0, 7.2 + i as f32 * 2.4, -2.0),
            Vec3::new(*w, 1.1, 0.8),
            p.stone[i % 3],
        );
    }
}

/// How long a caught relic's twinkle lasts.
pub const TWINKLE_SECS: f32 = 0.45;

/// A caught relic's twinkle (the gem mesh, small): it pops up to a third
/// of a relic's size, spins and rises a little, then shrinks away. None
/// once it's over. Never a big flat flash.
pub fn twinkle(at: Vec3, age: f32) -> Option<Tf3> {
    let u = age / TWINKLE_SECS;
    if u >= 1.0 {
        return None;
    }
    let size = 0.32 * (u * 4.0).min(1.0) * (1.0 - u * u);
    Some(Tf3 {
        pos: at + Vec3::Y * 0.5 * u,
        rot: Quat::from_rotation_y(u * 9.0),
        scale: Vec3::new(size, size * 1.3, size),
    })
}

/// The relic: a faceted gem (an eight-sided bipyramid), 0.45 m tall.
pub fn gem() -> Mb {
    let mut m = Mb::new();
    let (top, bot) = (Vec3::Y * 0.26, -Vec3::Y * 0.2);
    let ring: Vec<Vec3> = (0..8)
        .map(|k| {
            let a = k as f32 / 8.0 * TAU;
            Vec3::new(a.cos() * 0.17, 0.04, a.sin() * 0.17)
        })
        .collect();
    for k in 0..8 {
        let (a, b) = (ring[k], ring[(k + 1) % 8]);
        for (apex, up) in [(top, true), (bot, false)] {
            let n = (a - apex).cross(b - apex).normalize_or(Vec3::Y);
            let n = if (n.y > 0.0) == up { n } else { -n };
            let i = m.v(apex, n, Vec2::ZERO, Vec3::ONE, 0.0);
            let j = m.v(a, n, Vec2::ZERO, Vec3::ONE, 0.0);
            let l = m.v(b, n, Vec2::ZERO, Vec3::ONE, 0.0);
            if up { m.t(i, l, j) } else { m.t(i, j, l) }
        }
    }
    m
}

/// A light shaft: an open cone along -Y from radius 1 at the top (y = 0)
/// to 1.9 at the bottom (y = -1); uv.y 0 top .. 1 bottom.
pub fn shaft_cone() -> Mb {
    let mut m = Mb::new();
    let sides = 14;
    for k in 0..=sides {
        let u = k as f32 / sides as f32;
        let a = u * TAU;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        m.v(d, d, Vec2::new(u, 0.0), Vec3::ONE, 0.0);
        m.v(d * 1.9 - Vec3::Y, d, Vec2::new(u, 1.0), Vec3::ONE, 0.0);
    }
    for k in 0..sides as u32 {
        let i = k * 2;
        m.t(i, i + 2, i + 1);
        m.t(i + 1, i + 2, i + 3);
    }
    m
}

/// Stateless particles: `n` small diamonds around the origin, each with a
/// seed in uv1.x and its corner in uv (the vertex shader places and turns
/// them by time).
pub fn particles(n: usize, size: f32, colors: &[Vec3]) -> Mb {
    let mut m = Mb::new();
    for i in 0..n {
        let c = colors[i % colors.len()];
        let base = m.m.pos.len() as u32;
        for (cx, cy) in [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)] {
            m.v(
                Vec3::new(cx * size, cy * size, 0.0),
                Vec3::Z,
                Vec2::new(cx, cy),
                c,
                1.0,
            );
            m.m.uv1.push([i as f32 + 0.5, 0.0]);
        }
        m.t(base, base + 1, base + 2);
        m.t(base, base + 2, base + 3);
    }
    m
}

/// The sky dome: vertex colours from the horizon to the zenith.
pub fn sky(p: &Palette) -> Mb {
    let mut m = Mb::new();
    let (rings, segs) = (16u32, 24u32);
    for i in 0..=rings {
        let v = i as f32 / rings as f32;
        let th = v * PI;
        let y = th.cos();
        let col = if y < 0.0 {
            p.sky_horizon * 0.9
        } else {
            p.sky_horizon.lerp(p.sky_zenith, y.max(0.0).powf(0.6))
        };
        for j in 0..=segs {
            let ph = j as f32 / segs as f32 * TAU;
            let d = Vec3::new(th.sin() * ph.cos(), y, th.sin() * ph.sin());
            m.v(
                d * 900.0,
                -d,
                Vec2::new(j as f32 / segs as f32, v),
                col,
                1.0,
            );
        }
    }
    for i in 0..rings {
        for j in 0..segs {
            let a = i * (segs + 1) + j;
            let b = a + segs + 1;
            m.t(a, a + 1, b);
            m.t(a + 1, b + 1, b);
        }
    }
    m
}

// ---------------------------------------------------------------- regions

/// A tall cactus: a ribbed trunk and up to two arms that turn up (no
/// wind: weight 0).
pub fn cactus(m: &mut Mb, r: &mut Rand, p: &Palette, pos: Vec3, h: f32, sides: usize) {
    let rad = 0.16 + h * 0.035;
    let (c0, c1) = (p.leaf_dark, p.leaf_light);
    m.tube(
        pos - Vec3::Y * 0.2,
        pos + Vec3::Y * h,
        rad,
        rad * 0.85,
        sides,
        c0,
        c1,
        0.0,
        0.0,
    );
    m.tube(
        pos + Vec3::Y * h,
        pos + Vec3::Y * (h + rad * 0.8),
        rad * 0.85,
        rad * 0.15,
        sides,
        c1,
        c1,
        0.0,
        0.0,
    );
    let arms = if h > 2.4 {
        1 + (r.f() * 2.0) as usize
    } else {
        0
    };
    let a0 = r.r(0.0, TAU);
    for k in 0..arms {
        let a = a0 + k as f32 * PI + r.r(-0.4, 0.4);
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        let elbow = pos + Vec3::Y * h * r.r(0.35, 0.55);
        let out = elbow + d * r.r(0.45, 0.7);
        let up = out + Vec3::Y * h * r.r(0.25, 0.4);
        let ar = rad * 0.65;
        m.tube(
            elbow,
            out + Vec3::Y * 0.1,
            ar,
            ar,
            sides.min(6),
            c0,
            c1,
            0.0,
            0.0,
        );
        m.tube(out, up, ar, ar * 0.85, sides.min(6), c0, c1, 0.0, 0.0);
        m.tube(
            up,
            up + Vec3::Y * ar * 0.7,
            ar * 0.85,
            ar * 0.15,
            sides.min(6),
            c1,
            c1,
            0.0,
            0.0,
        );
    }
}

/// A pine: a trunk into `wood` and tiers of needles into `m` (cones,
/// darker inside, snow-tipped in the snow's palette: `leaf_tip`).
#[allow(clippy::too_many_arguments)]
pub fn pine(
    m: &mut Mb,
    wood: &mut Mb,
    r: &mut Rand,
    p: &Palette,
    pos: Vec3,
    h: f32,
    tiers: usize,
    sides: usize,
) {
    wood.tube(
        pos - Vec3::Y * 0.5,
        pos + Vec3::Y * h * 0.9,
        h * 0.035,
        h * 0.012,
        5,
        p.wood * 0.8,
        p.wood,
        0.0,
        0.0,
    );
    for t in 0..tiers {
        let u = t as f32 / tiers as f32;
        let y0 = h * (0.15 + 0.72 * u);
        let rad = (h * 0.3 * (1.0 - u * 0.8)).max(0.5) * r.r(0.9, 1.1);
        let top = pos + Vec3::Y * (y0 + h * 0.32 * (1.0 - u * 0.4));
        let base = pos + Vec3::Y * y0;
        let first = m.m.pos.len() as u32;
        // A cone: a skirt ring and the tip, normals leaning out and up.
        for k in 0..=sides {
            let a = k as f32 / sides as f32 * TAU + u * 1.3;
            let d = Vec3::new(a.cos(), 0.0, a.sin());
            let droop = if k % 2 == 0 { -0.25 } else { 0.0 };
            let n = (d + Vec3::Y * 0.7).normalize();
            m.v(
                base + d * rad + Vec3::Y * droop,
                n,
                Vec2::new(k as f32 / sides as f32, 0.0),
                p.leaf_dark.lerp(p.leaf_tip, 0.12),
                0.25 + u * 0.3,
            );
            m.v(
                top,
                n,
                Vec2::new(k as f32 / sides as f32, 1.0),
                p.leaf_light.lerp(p.leaf_tip, 0.4),
                0.35 + u * 0.4,
            );
        }
        for k in 0..sides as u32 {
            let i = first + k * 2;
            m.t(i, i + 1, i + 2);
        }
    }
}

/// A lumpy boulder (a squashed sphere, noise on its surface), lighter on
/// top (`top`: sand or snow).
pub fn boulder(m: &mut Mb, c: Vec3, rad: Vec3, col: Vec3, top: Vec3, seed: f32, segs: u32) {
    let rings = (segs / 2).max(3);
    let first = m.m.pos.len() as u32;
    for j in 0..=rings {
        let th = j as f32 / rings as f32 * PI;
        for i in 0..=segs {
            let ph = i as f32 / segs as f32 * TAU;
            let d = Vec3::new(th.sin() * ph.cos(), th.cos(), th.sin() * ph.sin());
            let bump = 0.8 + 0.4 * vnoise(d.x * 2.1 + seed, d.z * 2.1 + d.y * 1.7);
            let p = c + d * rad * bump;
            let up = smoothstep(0.35, 0.8, d.y);
            m.v(
                p,
                d,
                Vec2::new(ph, th),
                col.lerp(top, up * 0.8) * (0.75 + 0.25 * d.y.max(0.0)),
                0.0,
            );
        }
    }
    for j in 0..rings {
        for i in 0..segs {
            let a = first + j * (segs + 1) + i;
            let b = a + segs + 1;
            m.t(a, a + 1, b);
            m.t(a + 1, b + 1, b);
        }
    }
}

/// A smooth, slightly weathered ellipsoid (a carved stone's rounded
/// part): radii `rad` along the rotated axes, lighter on top (`top`).
#[allow(clippy::too_many_arguments)]
pub fn pebble(
    m: &mut Mb,
    c: Vec3,
    rad: Vec3,
    rot: Quat,
    col: Vec3,
    top: Vec3,
    seed: f32,
    segs: u32,
) {
    let rings = (segs / 2).max(3);
    let first = m.m.pos.len() as u32;
    for j in 0..=rings {
        let th = j as f32 / rings as f32 * PI;
        for i in 0..=segs {
            let ph = i as f32 / segs as f32 * TAU;
            let d = Vec3::new(th.sin() * ph.cos(), th.cos(), th.sin() * ph.sin());
            let bump = 0.95 + 0.1 * vnoise(d.x * 3.1 + seed, d.z * 3.1 + d.y * 2.3);
            let p = c + rot * (d * rad * bump);
            let n = (rot * (d / rad.max(Vec3::splat(1e-3)))).normalize_or(Vec3::Y);
            let up = smoothstep(0.45, 0.9, n.y);
            // Carved and weathered: darker in the hollows underneath.
            let ao = 0.72 + 0.28 * (n.y * 0.5 + 0.5);
            m.v(p, n, Vec2::new(ph, th), col.lerp(top, up * 0.7) * ao, 0.0);
        }
    }
    for j in 0..rings {
        for i in 0..segs {
            let a = first + j * (segs + 1) + i;
            let b = a + segs + 1;
            m.t(a, a + 1, b);
            m.t(a + 1, b + 1, b);
        }
    }
}

/// A turned shape round +Y: `profile` is (height, radius) from the foot
/// up; `paint` gives each vertex's colour from its height (0..1 of the
/// profile) and its angle (radians).
pub fn lathe(
    m: &mut Mb,
    c: Vec3,
    profile: &[(f32, f32)],
    sides: u32,
    paint: &dyn Fn(f32, f32) -> Vec3,
) {
    let first = m.m.pos.len() as u32;
    let top = profile.last().map_or(1.0, |p| p.0).max(1e-3);
    let n = profile.len();
    for (k, &(y, r)) in profile.iter().enumerate() {
        // The profile's normal from its neighbours.
        let (a, b) = (profile[k.saturating_sub(1)], profile[(k + 1).min(n - 1)]);
        let (dy, dr) = (b.0 - a.0, b.1 - a.1);
        let l = (dy * dy + dr * dr).sqrt().max(1e-5);
        for i in 0..=sides {
            let ang = i as f32 / sides as f32 * TAU;
            let (ca, sa) = (ang.cos(), ang.sin());
            let nrm = Vec3::new(ca * dy / l, -dr / l, sa * dy / l);
            m.v(
                c + Vec3::new(ca * r, y, sa * r),
                nrm,
                Vec2::new(i as f32 / sides as f32, y / top),
                paint(y / top, ang),
                0.0,
            );
        }
    }
    let row = sides + 1;
    for k in 0..(n as u32 - 1) {
        for i in 0..sides {
            let a = first + k * row + i;
            let b = a + row;
            m.t(a, b, a + 1);
            m.t(a + 1, b, b + 1);
        }
    }
}

/// A giant clay pot (the Pot Tumble), its foot at the origin, about 2.3 m
/// tall: the jungle's gourd (two round bellies, a band of painted leaves
/// and a cream band), or the desert's broad-shouldered sandstone jar with
/// red-ochre bands, a zig-zag and two lug handles.
pub fn pot(m: &mut Mb, desert: bool, clay: Vec3, band: Vec3, light: Vec3, sides: u32) {
    let profile: Vec<(f32, f32)> = if desert {
        vec![
            (0.0, 0.0),
            (0.02, 0.42),
            (0.12, 0.62),
            (0.45, 0.92),
            (0.85, 1.08),
            (1.2, 1.1),
            (1.5, 0.98),
            (1.75, 0.72),
            (1.92, 0.5),
            (2.02, 0.44),
            (2.1, 0.5),
            (2.2, 0.56),
            (2.26, 0.52),
            (2.24, 0.4),
        ]
    } else {
        vec![
            (0.0, 0.0),
            (0.02, 0.38),
            (0.12, 0.62),
            (0.4, 0.9),
            (0.7, 0.98),
            (1.0, 0.86),
            (1.22, 0.62),
            (1.34, 0.6),
            (1.5, 0.7),
            (1.68, 0.68),
            (1.86, 0.48),
            (2.0, 0.36),
            (2.14, 0.4),
            (2.24, 0.48),
            (2.3, 0.44),
            (2.28, 0.32),
        ]
    };
    let paint = move |v: f32, a: f32| -> Vec3 {
        // Darker towards the foot (baked shade).
        let shade = 0.7 + 0.3 * smoothstep(0.0, 0.35, v);
        let base = clay * shade * (0.94 + 0.12 * vnoise(a * 3.0, v * 9.0));
        if desert {
            // Two red-ochre bands round the shoulder, a zig-zag between.
            let zig = ((a * 9.0).sin() * 0.03 + 0.6 - v).abs() < 0.018;
            if (0.5..0.535).contains(&v) || (0.665..0.7).contains(&v) || zig {
                band * shade
            } else if (0.88..0.93).contains(&v) {
                light * shade
            } else {
                base
            }
        } else {
            // A band of painted leaves round the lower belly (pointed
            // shapes), a cream band under it and over it, a dark ring at
            // the waist.
            let u = (a * 7.0 / TAU).fract();
            let w = 0.5 - (u - 0.5).abs();
            let mid = 0.31;
            let leaf = (v - mid).abs() < w * 0.24;
            if leaf {
                band * shade
            } else if (0.43..0.46).contains(&v) || (0.17..0.195).contains(&v) {
                light * shade
            } else if (0.56..0.6).contains(&v) {
                band * 0.7 * shade
            } else {
                base
            }
        }
    };
    lathe(m, Vec3::ZERO, &profile, sides, &paint);
    if desert {
        for s in [-1.0f32, 1.0] {
            m.tube(
                Vec3::new(s * 0.95, 1.55, 0.0),
                Vec3::new(s * 1.2, 1.62, 0.0),
                0.13,
                0.11,
                6,
                clay * 0.8,
                clay * 0.9,
                0.0,
                0.0,
            );
        }
    }
}

/// A pit across the path (a crack in the canyon road, a crevasse in the
/// snow): dark walls and floor below the path, `len` long, `w` wide.
pub fn pit(m: &mut Mb, z: f32, len: f32, w: f32, depth: f32, rim: Vec3, deep: Vec3) {
    let (z0, z1) = (z - len * 0.5, z + len * 0.5);
    let (y0, y1) = (-0.02, -depth);
    let mut wall = |a: Vec3, b: Vec3, c: Vec3, d: Vec3| {
        let n = (b - a).cross(d - a).normalize_or_zero();
        let i = [
            m.v(a, n, Vec2::ZERO, rim, 0.0),
            m.v(b, n, Vec2::ZERO, rim, 0.0),
            m.v(c, n, Vec2::ZERO, deep, 0.0),
            m.v(d, n, Vec2::ZERO, deep, 0.0),
        ];
        m.t(i[0], i[1], i[2]);
        m.t(i[0], i[2], i[3]);
    };
    // Facing in: the near wall, the far wall, the two sides.
    wall(
        Vec3::new(-w, y0, z0),
        Vec3::new(w, y0, z0),
        Vec3::new(w, y1, z0),
        Vec3::new(-w, y1, z0),
    );
    wall(
        Vec3::new(w, y0, z1),
        Vec3::new(-w, y0, z1),
        Vec3::new(-w, y1, z1),
        Vec3::new(w, y1, z1),
    );
    wall(
        Vec3::new(-w, y0, z1),
        Vec3::new(-w, y0, z0),
        Vec3::new(-w, y1, z0),
        Vec3::new(-w, y1, z1),
    );
    wall(
        Vec3::new(w, y0, z0),
        Vec3::new(w, y0, z1),
        Vec3::new(w, y1, z1),
        Vec3::new(w, y1, z0),
    );
    m.quad(
        Vec3::new(-w, y1, z1),
        Vec3::new(w, y1, z1),
        Vec3::new(w, y1, z0),
        Vec3::new(-w, y1, z0),
        deep * 0.5,
        0.0,
    );
}

/// The treasure chest: a box with a domed lid (`open` 0..1 swings it
/// back); stone or wood into `m`, the gold trim into `gold`. At the
/// origin, facing +z.
pub fn chest(m: &mut Mb, gold: &mut Mb, p: &Palette) {
    m.block(
        Vec3::new(0.0, 0.4, 0.0),
        Vec3::new(0.75, 0.4, 0.5),
        Quat::IDENTITY,
        p.wood,
        None,
        0.3,
    );
    for x in [-0.7f32, 0.0, 0.7] {
        gold.block(
            Vec3::new(x, 0.4, 0.0),
            Vec3::new(0.06, 0.42, 0.52),
            Quat::IDENTITY,
            p.gold,
            None,
            0.1,
        );
    }
    gold.block(
        Vec3::new(0.0, 0.5, 0.53),
        Vec3::new(0.12, 0.14, 0.04),
        Quat::IDENTITY,
        p.gold,
        None,
        0.1,
    );
}

/// The chest's lid on its own (hinged at the back edge: the origin is
/// the hinge, the lid lying along +z).
pub fn chest_lid(m: &mut Mb, gold: &mut Mb, p: &Palette) {
    m.block(
        Vec3::new(0.0, 0.16, 0.5),
        Vec3::new(0.78, 0.16, 0.52),
        Quat::IDENTITY,
        p.wood * 1.1,
        None,
        0.3,
    );
    for x in [-0.7f32, 0.0, 0.7] {
        gold.block(
            Vec3::new(x, 0.17, 0.5),
            Vec3::new(0.06, 0.17, 0.54),
            Quat::IDENTITY,
            p.gold,
            None,
            0.1,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pal() -> Palette {
        Palette {
            stone: [Vec3::splat(0.4); 3],
            moss: Vec3::new(0.2, 0.4, 0.1),
            wood: Vec3::splat(0.3),
            leaf_dark: Vec3::new(0.0, 0.2, 0.0),
            leaf_light: Vec3::new(0.2, 0.5, 0.1),
            leaf_tip: Vec3::new(0.5, 0.6, 0.2),
            flower: Vec3::new(0.9, 0.3, 0.1),
            gold: Vec3::new(1.0, 0.7, 0.3),
            ground: [Vec3::splat(0.2); 2],
            sky_zenith: Vec3::new(0.3, 0.5, 0.8),
            sky_horizon: Vec3::splat(0.9),
            golden: true,
        }
    }

    #[test]
    fn every_vertex_has_every_stream() {
        let mut m = Mb::new();
        m.block(
            Vec3::ZERO,
            Vec3::new(0.7, 0.25, 0.7),
            Quat::IDENTITY,
            Vec3::ONE,
            None,
            1.0,
        );
        fern(&mut m, &mut Rand(1), &pal(), Vec3::ZERO, 1.0, Detail::Near);
        let n = m.m.pos.len();
        assert_eq!((m.m.nrm.len(), m.m.uv.len(), m.m.col.len()), (n, n, n));
        assert!(m.m.idx.iter().all(|&i| (i as usize) < n));
    }

    #[test]
    fn leaflets_only_up_close() {
        let tris = |d| {
            let mut m = Mb::new();
            fern(&mut m, &mut Rand(4), &pal(), Vec3::ZERO, 1.0, d);
            m.tris()
        };
        assert!(tris(Detail::Near) > tris(Detail::Mid) && tris(Detail::Mid) > tris(Detail::Far));
    }

    #[test]
    fn the_stand_ins_are_much_cheaper() {
        let (mut near, mut gold) = (Mb::new(), Mb::new());
        temple(&mut near, &mut gold, &pal(), false);
        let (mut far, mut gold2) = (Mb::new(), Mb::new());
        far.seg = 5.0;
        temple(&mut far, &mut gold2, &pal(), true);
        assert!(
            far.tris() + gold2.tris() < (near.tris() + gold.tris()) / 20,
            "{} vs {}",
            far.tris(),
            near.tris()
        );
        assert!(far.tris() < 600);
        let (mut a, mut b) = (Mb::new(), Mb::new());
        clump(&mut a, &mut Rand(2), &pal(), Vec3::ZERO, 3.0, 18, false);
        clump(&mut b, &mut Rand(2), &pal(), Vec3::ZERO, 3.0, 18, true);
        assert!(b.tris() * 6 < a.tris());
    }

    #[test]
    fn wind_weight_is_zero_at_the_root() {
        let mut m = Mb::new();
        grass(&mut m, &mut Rand(3), &pal(), Vec3::ZERO, 1.0);
        let at_root: Vec<f32> =
            m.m.pos
                .iter()
                .zip(&m.m.col)
                .filter(|(p, _)| p[1].abs() < 1e-4)
                .map(|(_, c)| c[3])
                .collect();
        assert!(!at_root.is_empty() && at_root.iter().all(|w| *w == 0.0));
    }
}
