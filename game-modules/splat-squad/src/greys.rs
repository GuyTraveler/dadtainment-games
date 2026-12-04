//! Where the town is still grey: the game's own copy of the restore
//! atlas's coverage, at 10 cm, for the parts of the town that count.
//!
//! Every restore tile the paint sends to the engine is drawn here too, with
//! the engine's splat mask and its rule (a texel counts once a stamp covers
//! it more than half), so this coverage is the engine's, at a coarser grain.
//! It's what the aim assist looks for (the nearest grey in the aimed
//! direction), and what the timing tests measure a round by, without an
//! engine.

use dadtainment_sdk::Vec2;
use dadtainment_sdk::scene3d::Vec3;

use crate::paint::Surface;

/// The grain (metres).
pub const CELL: f32 = 0.1;
/// Cells a block side (blocks are what the aim assist picks: 1 m).
const BLOCK: usize = 10;

/// A part of the town with its own coverage region: a whole paint
/// surface, or a rectangle of one (surface metres: x0, y0, x1, y1).
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub region: u32,
    pub surf: usize,
    pub rect: [f32; 4],
    /// Counts towards the town-colour meter (else a landmark's patch only).
    pub counts: bool,
}

impl Part {
    pub fn whole(surf: usize, s: &Surface) -> Part {
        Part {
            region: surf as u32,
            surf,
            rect: [0.0, 0.0, s.w, s.h],
            counts: true,
        }
    }

    pub fn area(&self) -> f32 {
        (self.rect[2] - self.rect[0]) * (self.rect[3] - self.rect[1])
    }
}

struct Grid {
    part: Part,
    nx: usize,
    ny: usize,
    restored: Vec<bool>,
    done: usize,
    bnx: usize,
    /// Grey cells left per block, of how many, and the block's middle.
    grey: Vec<u16>,
    cells: Vec<u16>,
    centre: Vec<Vec3>,
}

#[derive(Default)]
pub struct Greys {
    grids: Vec<Grid>,
}

/// The engine's hash and splat brush (scene3d/paint.rs), to draw the same
/// shapes.
fn ehash(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xFFFF) as f32 / 65535.0
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The splat brush's coverage at (x, y) in -1..1 (the engine's BRUSH_SPLAT).
// (6.283: the engine's own constant, kept so the shapes match exactly.)
#[allow(clippy::approx_constant)]
pub fn splat_mask(seed: u32, x: f32, y: f32) -> f32 {
    let r = (x * x + y * y).sqrt();
    let lobes = 5.0 + (ehash(seed, 1) * 4.0).floor();
    let phase = ehash(seed, 2) * 6.283;
    let th = y.atan2(x);
    let edge = 0.62
        + 0.11 * (th * lobes + phase).sin()
        + 0.06 * (th * (lobes * 2.0 + 1.0) + phase * 1.7).sin();
    let mut a = smooth(edge + 0.03, edge - 0.03, r);
    if a > 0.5 {
        return a;
    }
    for k in 0..7u32 {
        let ang = ehash(seed, 10 + k) * 6.283;
        let dist = 0.72 + ehash(seed, 20 + k) * 0.2;
        let rad = 0.04 + ehash(seed, 30 + k) * 0.06;
        let d = ((x - ang.cos() * dist).powi(2) + (y - ang.sin() * dist).powi(2)).sqrt();
        a = a.max(smooth(rad, rad * 0.6, d));
    }
    a
}

impl Greys {
    /// A grid for each part (`surfaces` for the blocks' world positions).
    pub fn new(parts: &[Part], surfaces: &[Surface]) -> Greys {
        let mut grids = Vec::new();
        for p in parts {
            if grids.iter().any(|g: &Grid| g.part.region == p.region) {
                continue;
            }
            let s = &surfaces[p.surf];
            let nx = ((p.rect[2] - p.rect[0]) / CELL).round().max(1.0) as usize;
            let ny = ((p.rect[3] - p.rect[1]) / CELL).round().max(1.0) as usize;
            let (bnx, bny) = (nx.div_ceil(BLOCK), ny.div_ceil(BLOCK));
            let mut cells = vec![0u16; bnx * bny];
            let mut centre = vec![Vec3::ZERO; bnx * bny];
            for bj in 0..bny {
                for bi in 0..bnx {
                    let (w, h) = ((nx - bi * BLOCK).min(BLOCK), (ny - bj * BLOCK).min(BLOCK));
                    cells[bj * bnx + bi] = (w * h) as u16;
                    let m = Vec2::new(
                        p.rect[0] + (bi * BLOCK) as f32 * CELL + w as f32 * CELL * 0.5,
                        p.rect[1] + (bj * BLOCK) as f32 * CELL + h as f32 * CELL * 0.5,
                    );
                    centre[bj * bnx + bi] = s.world(m);
                }
            }
            grids.push(Grid {
                part: p.clone(),
                nx,
                ny,
                restored: vec![false; nx * ny],
                done: 0,
                bnx,
                grey: cells.clone(),
                cells,
                centre,
            });
        }
        Greys { grids }
    }

    /// All grey again (a new round).
    pub fn clear(&mut self) {
        for g in &mut self.grids {
            g.restored.fill(false);
            g.done = 0;
            g.grey.copy_from_slice(&g.cells);
        }
    }

    /// All in colour (the finale floods the rest).
    pub fn restore_all(&mut self) {
        for g in &mut self.grids {
            g.restored.fill(true);
            g.done = g.restored.len();
            g.grey.fill(0);
        }
    }

    /// A restore tile as the engine draws it: centre `m` and `size` in
    /// surface metres, turned `angle`.
    pub fn tile(&mut self, surf: usize, m: Vec2, size: Vec2, angle: f32, seed: u32) {
        let half = size.abs() * 0.5;
        if half.min_element() <= 0.0 {
            return;
        }
        let (sin, cos) = angle.sin_cos();
        let ext = Vec2::new(
            half.x * cos.abs() + half.y * sin.abs(),
            half.x * sin.abs() + half.y * cos.abs(),
        );
        for g in self.grids.iter_mut().filter(|g| g.part.surf == surf) {
            let o = Vec2::new(g.part.rect[0], g.part.rect[1]);
            let lo = ((m - ext - o) / CELL).floor();
            let hi = ((m + ext - o) / CELL).ceil();
            let (i0, j0) = (lo.x.max(0.0) as usize, lo.y.max(0.0) as usize);
            let (i1, j1) = (
                (hi.x.max(0.0) as usize).min(g.nx),
                (hi.y.max(0.0) as usize).min(g.ny),
            );
            for j in j0..j1 {
                for i in i0..i1 {
                    let k = j * g.nx + i;
                    if g.restored[k] {
                        continue;
                    }
                    let d = o + Vec2::new(i as f32 + 0.5, j as f32 + 0.5) * CELL - m;
                    let lx = (d.x * cos + d.y * sin) / half.x;
                    let ly = (-d.x * sin + d.y * cos) / half.y;
                    if lx.abs() > 1.0 || ly.abs() > 1.0 || splat_mask(seed, lx, ly) <= 0.5 {
                        continue;
                    }
                    g.restored[k] = true;
                    g.done += 1;
                    g.grey[(j / BLOCK) * g.bnx + i / BLOCK] -= 1;
                }
            }
        }
    }

    /// A region's restored share (None: not one of ours).
    pub fn coverage(&self, region: u32) -> Option<f32> {
        self.grids
            .iter()
            .find(|g| g.part.region == region)
            .map(|g| g.done as f32 / g.restored.len() as f32)
    }

    /// The town-colour meter: the counting parts' restored share, by area.
    pub fn meter(&self) -> f32 {
        let (mut sum, mut area) = (0.0, 0.0);
        for g in self.grids.iter().filter(|g| g.part.counts) {
            sum += g.done as f32 / g.restored.len() as f32 * g.part.area();
            area += g.part.area();
        }
        if area > 0.0 { sum / area } else { 0.0 }
    }

    /// Mostly grey blocks of the counting parts: (surface, middle).
    pub fn grey_blocks(&self) -> impl Iterator<Item = (usize, Vec3)> + '_ {
        self.grids.iter().filter(|g| g.part.counts).flat_map(|g| {
            (0..g.grey.len())
                .filter(move |&b| g.grey[b] * 2 > g.cells[b])
                .map(move |b| (g.part.surf, g.centre[b]))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall() -> Surface {
        let mut s = Surface::new(
            "wall",
            Vec3::new(-6.0, 13.0, -8.0),
            Vec3::X,
            -Vec3::Y,
            Vec3::Z,
            12.0,
            13.0,
            56.0,
            true,
        );
        s.uv_min = Vec2::ZERO;
        s.uv_max = Vec2::splat(0.5);
        s
    }

    #[test]
    fn a_tile_restores_a_lobed_patch_about_its_size() {
        let s = wall();
        let mut g = Greys::new(&[Part::whole(0, &s)], &[s.clone()]);
        g.tile(0, Vec2::new(6.0, 6.0), Vec2::splat(2.0), 0.3, 7);
        // The blob's edge is about 0.62 of the half size: ~1.2 m² of the 4.
        let got = g.coverage(0).unwrap() * s.area();
        assert!(got > 0.8 && got < 2.0, "{got}");
        // Drawing it again changes nothing; a tile elsewhere adds.
        let before = g.meter();
        g.tile(0, Vec2::new(6.0, 6.0), Vec2::splat(2.0), 0.3, 7);
        assert_eq!(g.meter(), before);
        g.tile(0, Vec2::new(2.0, 2.0), Vec2::splat(2.0), 0.0, 9);
        assert!(g.meter() > before);
        g.clear();
        assert_eq!(g.meter(), 0.0);
    }

    #[test]
    fn grey_blocks_go_as_they_are_painted() {
        let s = wall();
        let mut g = Greys::new(&[Part::whole(0, &s)], &[s.clone()]);
        let all = g.grey_blocks().count();
        assert_eq!(all, 12 * 13);
        for y in 0..13 {
            for x in 0..12 {
                g.tile(
                    0,
                    Vec2::new(x as f32 + 0.5, y as f32 + 0.5),
                    Vec2::splat(2.4),
                    0.0,
                    (x * 13 + y) as u32,
                );
            }
        }
        assert!(g.grey_blocks().count() < all / 10);
        assert!(g.meter() > 0.9);
    }
}
