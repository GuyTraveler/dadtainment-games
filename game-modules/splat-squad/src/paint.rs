//! Persistent paint on the town (the game side of PAINT_TARGET /
//! PAINT_STAMPS / PAINT_REGION).
//!
//! Every paintable surface (a wall, a roof slope, the plaza) is a
//! rectangle in two engine paint targets, laid out by `pack`:
//! - the **paint atlas** (2048²): the splats in the players' colours, one
//!   coverage channel per player;
//! - the **restore atlas** (1024², same layout at half resolution): white
//!   where the town has its colour back (coverage channel 0). The town
//!   shader mixes grey -> colour by it; its coverage is the town-colour meter.
//!
//! The engine's stamps don't clip to a region, so every stamp is kept
//! inside its surface's rectangle plus a gutter (left empty between
//! surfaces): splats near an edge shrink and slide in, and the colour that
//! spreads from an impact is laid down as small tiles, never as one big
//! disc that could reach a neighbour.
//!
//! All of this is plain data (stamps out, coverage in), so it's tested
//! without an engine.

use dadtainment_sdk::Color;
use dadtainment_sdk::Vec2;
use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{Stamp, Vec3};

use crate::greys::{Greys, Part};

pub const PAINT_SIZE: u32 = 2048;
pub const RESTORE_SIZE: u32 = 1024;
/// Empty paint-atlas texels around each surface's rectangle.
pub const GUTTER: f32 = 64.0;
/// The restore spreads this far (metres) per metre of splat radius.
pub const RESTORE_REACH: f32 = 1.4;
/// ... over this long.
pub const RESTORE_SECS: f32 = 2.4;
/// Restore tiles: this far apart (metres), each a soft splat this big.
const TILE_STEP: f32 = 0.55;
const TILE_SIZE: f32 = 1.0;
/// The fountain's patch of plaza: its own coverage region.
pub const REGION_FOUNTAIN: u32 = 200;
/// The part of the ground a throw can reach (in front of the players): it
/// counts for the meter (the ground behind them can't be painted).
pub const REGION_PLAZA: u32 = 201;
/// More landmark patches, numbered from here (a level's own).
pub const REGION_PATCH: u32 = 202;

#[derive(Clone, Debug)]
pub struct Surface {
    pub name: &'static str,
    pub origin: Vec3,
    pub u: Vec3,
    pub v: Vec3,
    pub n: Vec3,
    pub w: f32,
    pub h: f32,
    /// Paint-atlas texels per metre.
    pub density: f32,
    pub uv_min: Vec2,
    pub uv_max: Vec2,
    pub vertical: bool,
    /// Counts towards the town-colour meter.
    pub meter: bool,
    /// A gable: the top this many metres narrow to a point in the middle
    /// (0: a plain rectangle). Nothing hits the sky beside it.
    pub peak: f32,
}

impl Surface {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        name: &'static str,
        origin: Vec3,
        u: Vec3,
        v: Vec3,
        n: Vec3,
        w: f32,
        h: f32,
        density: f32,
        meter: bool,
    ) -> Self {
        Surface {
            name,
            origin,
            u: u.normalize(),
            v: v.normalize(),
            n: n.normalize(),
            w,
            h,
            density,
            uv_min: Vec2::ZERO,
            uv_max: Vec2::ZERO,
            vertical: n.y.abs() < 0.3,
            meter,
            peak: 0.0,
        }
    }

    /// With a gable of `peak` metres at the top.
    pub fn gabled(self, peak: f32) -> Self {
        Surface { peak, ..self }
    }

    /// The wall is there at surface metres `m` (not the sky beside a gable).
    pub fn solid(&self, m: Vec2) -> bool {
        self.peak <= 0.0
            || m.y >= self.peak
            || (m.x - self.w * 0.5).abs() <= self.w * 0.5 * m.y / self.peak
    }

    /// A world point in surface metres (u, v), and its height above the plane.
    pub fn local(&self, p: Vec3) -> (Vec2, f32) {
        let d = p - self.origin;
        (Vec2::new(d.dot(self.u), d.dot(self.v)), d.dot(self.n))
    }

    pub fn world(&self, m: Vec2) -> Vec3 {
        self.origin + self.u * m.x + self.v * m.y
    }

    /// Atlas uv of surface metres, clamped to the surface.
    pub fn uv(&self, m: Vec2) -> Vec2 {
        let f = (m / Vec2::new(self.w, self.h)).clamp(Vec2::ZERO, Vec2::ONE);
        self.uv_min + f * (self.uv_max - self.uv_min)
    }

    /// Atlas uv per metre.
    pub fn uv_per_m(&self) -> f32 {
        (self.uv_max.x - self.uv_min.x) / self.w
    }

    pub fn inside(&self, m: Vec2, pad: f32) -> bool {
        m.x > -pad && m.y > -pad && m.x < self.w + pad && m.y < self.h + pad
    }

    pub fn area(&self) -> f32 {
        self.w * self.h
    }

    /// The uv rectangle a stamp may use: the surface plus the gutter.
    fn bounds(&self) -> (Vec2, Vec2) {
        let g = Vec2::splat(GUTTER * 0.9 / PAINT_SIZE as f32);
        (self.uv_min - g, self.uv_max + g)
    }

    /// A stamp centred at surface metres `m`, `size` metres, kept inside
    /// the surface's bounds: shrunk if it can't fit, then slid in.
    fn fit(&self, m: Vec2, size: Vec2, angle: f32) -> Option<(Vec2, Vec2)> {
        let k = self.uv_per_m();
        let mut c = self.uv_min + m * k;
        let mut s = size * k;
        let (lo, hi) = self.bounds();
        // The rotated quad's half extent.
        let (sa, ca) = (angle.sin().abs(), angle.cos().abs());
        let half = |s: Vec2| Vec2::new(s.x * ca + s.y * sa, s.x * sa + s.y * ca) * 0.5;
        let room = (hi - lo) * 0.5;
        let h = half(s);
        let shrink = (room.x / h.x).min(room.y / h.y).min(1.0) * 0.999;
        if !(shrink > 0.05) {
            return None;
        }
        s *= shrink.min(1.0);
        let h = half(s);
        c = c.clamp(lo + h, hi - h);
        Some((c, s))
    }
}

/// Packs the surfaces into the atlas, tallest first, in shelves.
pub fn pack(surfaces: &mut [Surface]) -> f32 {
    let size = PAINT_SIZE as f32;
    let mut order: Vec<usize> = (0..surfaces.len()).collect();
    order.sort_by(|a, b| {
        (surfaces[*b].h * surfaces[*b].density).total_cmp(&(surfaces[*a].h * surfaces[*a].density))
    });
    let (mut x, mut y, mut row) = (0.0f32, 0.0f32, 0.0f32);
    let mut used = 0.0;
    for i in order {
        let s = &mut surfaces[i];
        let (pw, ph) = ((s.w * s.density).ceil(), (s.h * s.density).ceil());
        if x + pw + 2.0 * GUTTER > size {
            x = 0.0;
            y += row;
            row = 0.0;
        }
        assert!(
            y + ph + 2.0 * GUTTER <= size,
            "paint atlas overflow at {}",
            s.name
        );
        s.uv_min = Vec2::new(x + GUTTER, y + GUTTER) / size;
        s.uv_max = Vec2::new(x + GUTTER + pw, y + GUTTER + ph) / size;
        x += pw + 2.0 * GUTTER;
        row = row.max(ph + 2.0 * GUTTER);
        used += pw * ph;
    }
    used / (size * size)
}

/// Colour coming back, spreading out from one impact over one surface.
#[derive(Clone, Debug)]
pub struct Grower {
    pub surf: usize,
    pub centre: Vec2,
    /// Distance from the impact to this surface's plane.
    pub dist: f32,
    pub reach: f32,
    pub t0: f32,
    /// Tiles already laid (by grid cell).
    laid: Vec<(i32, i32)>,
    pub seed: u32,
}

/// A drip running down a wall.
#[derive(Clone, Debug)]
pub struct Drip {
    pub surf: usize,
    pub pos: Vec2,
    pub speed: f32,
    pub width: f32,
    pub left: f32,
    pub color: Color,
    pub channel: u8,
    pub delay: f32,
}

/// A recent impact (wet gloss and the glowing colour front in the shader).
#[derive(Clone, Copy, Debug)]
pub struct Impact {
    pub pos: Vec3,
    pub t0: f32,
    pub reach: f32,
}

/// Stamps to send this frame.
#[derive(Default)]
pub struct Stamps {
    pub paint: Vec<Stamp>,
    pub restore: Vec<Stamp>,
}

fn hash(x: u32) -> f32 {
    let mut h = x.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xFFFF) as f32 / 65535.0
}

pub struct PaintWorld {
    pub surfaces: Vec<Surface>,
    pub growers: Vec<Grower>,
    pub drips: Vec<Drip>,
    pub impacts: Vec<Impact>,
    /// Drips stamp at 20 Hz.
    drip_clock: f32,
    /// The parts with a coverage region of their own: the meter's (whole
    /// surfaces, the reachable plaza) and the landmarks' patches.
    pub parts: Vec<Part>,
    /// Where it's still grey (the restore atlas's coverage, kept here too).
    pub greys: Greys,
}

impl PaintWorld {
    /// A world of these surfaces; the meter counts the surfaces flagged
    /// `meter` plus the `extra` parts that count.
    pub fn new(surfaces: Vec<Surface>, extra: Vec<Part>) -> Self {
        let mut parts: Vec<Part> = surfaces
            .iter()
            .enumerate()
            .filter(|(_, s)| s.meter)
            .map(|(i, s)| Part::whole(i, s))
            .collect();
        parts.extend(extra);
        let greys = Greys::new(&parts, &surfaces);
        PaintWorld {
            surfaces,
            growers: Vec::new(),
            drips: Vec::new(),
            impacts: Vec::new(),
            drip_clock: 0.0,
            parts,
            greys,
        }
    }

    pub fn find(&self, name: &str) -> Option<usize> {
        self.surfaces.iter().position(|s| s.name == name)
    }

    pub fn clear(&mut self) {
        self.growers.clear();
        self.drips.clear();
        self.impacts.clear();
        self.greys.clear();
    }

    /// A balloon bursts at `pos` moving `vel`: a splat on every surface
    /// within reach (round a corner too), the colour starting to come back
    /// around it, drips on walls. `seed` varies the shapes; `now` the clock.
    #[allow(clippy::too_many_arguments)]
    pub fn burst(
        &mut self,
        out: &mut Stamps,
        pos: Vec3,
        vel: Vec3,
        color: Color,
        channel: u8,
        seed: u32,
        radius: f32,
        now: f32,
    ) {
        let reach = RESTORE_REACH * radius;
        for si in 0..self.surfaces.len() {
            let s = &self.surfaces[si];
            let (m, dist) = s.local(pos);
            if dist.abs() < reach && s.inside(m, reach) {
                self.growers.push(Grower {
                    surf: si,
                    centre: m,
                    dist,
                    reach,
                    t0: now,
                    laid: Vec::new(),
                    seed: seed.wrapping_add(si as u32 * 31),
                });
            }
            if dist.abs() > radius * 1.1 || !s.inside(m, radius) {
                continue;
            }
            // Fainter and smaller on surfaces the burst only grazed.
            let k = 1.0 - (dist.abs() / (radius * 1.1)).powf(1.5);
            // Oblique impacts stretch along the velocity in the plane.
            let vin = Vec2::new(vel.dot(s.u), vel.dot(s.v));
            let vn = vel.dot(s.n).abs().max(0.5);
            let stretch = (1.0 + vin.length() / vn * 0.25).min(1.8);
            let angle = if vin.length() > 0.1 {
                vin.y.atan2(vin.x)
            } else {
                hash(seed) * std::f32::consts::TAU
            };
            let size = Vec2::new(2.0 * radius * k * stretch, 2.0 * radius * k);
            if let Some((uv, sz)) = s.fit(m, size, angle) {
                out.paint.push(Stamp {
                    uv,
                    size: sz,
                    angle,
                    color,
                    brush: op::BRUSH_SPLAT,
                    seed: seed.wrapping_add(si as u32),
                    channel,
                });
            }
            // Drips run down walls from the lower half of the splat.
            if s.vertical && k > 0.6 {
                let n = 3 + (seed % 4);
                for i in 0..n {
                    let h = |j: u32| hash(seed.wrapping_mul(13).wrapping_add(i * 7 + j));
                    let scale = (radius / 1.25).min(1.2);
                    self.drips.push(Drip {
                        surf: si,
                        pos: m + Vec2::new(
                            (h(0) - 0.5) * radius * 1.3,
                            radius * (0.1 + 0.35 * h(1)),
                        ),
                        speed: 0.9 + 0.8 * h(4),
                        width: (0.07 + 0.08 * h(2)) * scale,
                        left: (0.4 + 1.6 * h(3)) * scale,
                        color,
                        channel,
                        delay: 0.15 + 0.4 * h(5),
                    });
                }
            }
        }
        self.impacts.push(Impact {
            pos,
            t0: now,
            reach,
        });
        if self.impacts.len() > 6 {
            self.impacts.remove(0);
        }
    }

    /// Paint already there when the round starts (or a pre-painted demo):
    /// the splat and its colour, fully grown.
    pub fn seed_splat(
        &mut self,
        out: &mut Stamps,
        surf: usize,
        m: Vec2,
        color: Color,
        channel: u8,
        seed: u32,
        radius: f32,
    ) {
        let s = &self.surfaces[surf];
        let pos = s.world(m) + s.n * 0.05;
        let vel = -s.n * 10.0;
        let (g0, d0) = (self.growers.len(), self.drips.len());
        self.burst(out, pos, vel, color, channel, seed, radius, -100.0);
        // Grown and run at once.
        let grown: Vec<Grower> = self.growers.drain(g0..).collect();
        for mut g in grown {
            grow_tiles(&self.surfaces, &mut self.greys, out, &mut g, 1.0);
        }
        let drips: Vec<Drip> = self.drips.drain(d0..).collect();
        for d in drips {
            let len = d.left;
            if let Some((uv, size)) = self.surfaces[d.surf].fit(
                d.pos + Vec2::new(0.0, len * 0.5),
                Vec2::new(d.width * 1.6, len),
                0.0,
            ) {
                out.paint.push(Stamp {
                    uv,
                    size,
                    angle: 0.0,
                    color: d.color,
                    brush: op::BRUSH_DRIP,
                    seed,
                    channel: d.channel,
                });
            }
        }
        self.impacts.clear();
    }

    /// A splat's colour already there, fully grown, at a world point on a
    /// surface facing `n` (tests and pre-painted demos).
    pub fn seed_splat_at(&mut self, out: &mut Stamps, pos: Vec3, n: Vec3, radius: f32) {
        let g0 = self.growers.len();
        let seed = (pos.x * 131.0 + pos.y * 17.0 + pos.z * 7.0) as i32 as u32;
        self.burst(
            out,
            pos + n * 0.05,
            -n * 10.0,
            Color::WHITE,
            0,
            seed,
            radius,
            -100.0,
        );
        let grown: Vec<Grower> = self.growers.drain(g0..).collect();
        for mut g in grown {
            grow_tiles(&self.surfaces, &mut self.greys, out, &mut g, 1.0);
        }
        self.drips.clear();
        self.impacts.clear();
    }

    /// One frame: growers lay their new tiles, drips run.
    pub fn step(&mut self, out: &mut Stamps, now: f32, dt: f32) {
        let mut growers = std::mem::take(&mut self.growers);
        growers.retain_mut(|g| {
            let f = ((now - g.t0) / RESTORE_SECS).clamp(0.0, 1.0);
            grow_tiles(&self.surfaces, &mut self.greys, out, g, f);
            f < 1.0
        });
        self.growers = growers;

        self.drip_clock += dt;
        if self.drip_clock < 0.05 {
            return;
        }
        let step = std::mem::replace(&mut self.drip_clock, 0.0);
        let surfaces = &self.surfaces;
        self.drips.retain_mut(|d| {
            if d.delay > 0.0 {
                d.delay -= step;
                return true;
            }
            let s = &surfaces[d.surf];
            let run = (d.speed * step).min(d.left);
            let from = d.pos;
            d.pos.y += run;
            d.left -= run;
            d.speed = (d.speed * (1.0 - step * 0.9)).max(0.12);
            d.width *= 1.0 - step * 0.25;
            let done = d.left <= 0.0 || d.pos.y > s.h - 0.05;
            // A streak from where it was to where it is, with a bulb at the end.
            let len = (d.pos.y - from.y).max(d.width);
            let mid = Vec2::new(d.pos.x, (from.y + d.pos.y) * 0.5);
            if let Some((uv, size)) = s.fit(mid, Vec2::new(d.width, len), 0.0) {
                out.paint.push(Stamp {
                    uv,
                    size,
                    angle: 0.0,
                    color: d.color,
                    brush: op::BRUSH_DISC,
                    seed: 0,
                    channel: d.channel,
                });
            }
            if done {
                if let Some((uv, size)) = s.fit(d.pos, Vec2::splat(d.width * 1.4), 0.0) {
                    out.paint.push(Stamp {
                        uv,
                        size,
                        angle: 0.0,
                        color: d.color,
                        brush: op::BRUSH_DISC,
                        seed: 0,
                        channel: d.channel,
                    });
                }
            }
            !done
        });
    }

    /// A paint-wave swath on the plaza (call every ~0.3 m of travel): a
    /// solid band of overlapping discs across the wave's front (`across`
    /// metres wide), with splats at its two edges for a ragged rim. (A row
    /// of splats alone leaves holes between their lobes, each inked.)
    #[allow(clippy::too_many_arguments)]
    pub fn swath(
        &mut self,
        out: &mut Stamps,
        surf: usize,
        pos: Vec3,
        dir: Vec3,
        across: f32,
        color: Color,
        channel: u8,
        seed: u32,
    ) {
        let s = &self.surfaces[surf];
        let side = Vec3::Y.cross(dir).normalize();
        let d = Vec2::new(dir.dot(s.u), dir.dot(s.v));
        let angle = d.y.atan2(d.x);
        let n = (across / 0.45).ceil() as u32;
        for i in 0..=n {
            let t = i as f32 / n as f32 - 0.5;
            let (m, _) = s.local(pos + side * t * across);
            if !s.inside(m, 0.0) {
                continue;
            }
            let edge = i == 0 || i == n;
            let (brush, size) = if edge {
                (op::BRUSH_SPLAT, Vec2::new(0.9, 0.9))
            } else {
                (op::BRUSH_DISC, Vec2::new(0.75, 0.75))
            };
            if let Some((uv, size)) = s.fit(m, size, angle) {
                out.paint.push(Stamp {
                    uv,
                    size,
                    angle,
                    color,
                    brush,
                    seed: seed.wrapping_add(i),
                    channel,
                });
            }
        }
    }

    /// The town-colour meter: the restored share of the parts that count,
    /// area-weighted, from each region's reported coverage (channel 0).
    pub fn meter(&self, coverage: impl Fn(u32) -> Option<f32>) -> f32 {
        let (mut sum, mut area) = (0.0, 0.0);
        for p in self.parts.iter().filter(|p| p.counts) {
            sum += coverage(p.region).unwrap_or(0.0) * p.area();
            area += p.area();
        }
        if area > 0.0 {
            (sum / area).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// The shader's wet-gloss / glowing-front params: each recent impact's
    /// position and start time (game clock); unused ones far away and long ago.
    pub fn impact_params(&self) -> [[f32; 4]; 6] {
        let mut p = [[0.0, -1000.0, 0.0, -1000.0]; 6];
        for (k, i) in self.impacts.iter().enumerate().take(6) {
            p[k] = [i.pos.x, i.pos.y, i.pos.z, i.t0];
        }
        p
    }
}

/// The restore tiles inside the grower's current radius (fraction `f` of
/// the way out) that aren't laid yet (drawn into `greys` too).
fn grow_tiles(surfaces: &[Surface], greys: &mut Greys, out: &mut Stamps, g: &mut Grower, f: f32) {
    let s = &surfaces[g.surf];
    let ease = 1.0 - (1.0 - f).powi(2);
    let r_sphere = g.reach * ease;
    let r = (r_sphere * r_sphere - g.dist * g.dist).max(0.0).sqrt();
    if r <= 0.0 {
        return;
    }
    let n = (r / TILE_STEP).ceil() as i32;
    let (ci, cj) = (
        (g.centre.x / TILE_STEP).round() as i32,
        (g.centre.y / TILE_STEP).round() as i32,
    );
    let k = s.uv_per_m();
    for j in cj - n..=cj + n {
        for i in ci - n..=ci + n {
            if g.laid.contains(&(i, j)) {
                continue;
            }
            let key =
                (i as u32).wrapping_mul(73_856_093) ^ (j as u32).wrapping_mul(19_349_663) ^ g.seed;
            let jitter = Vec2::new(hash(key) - 0.5, hash(key ^ 0x55) - 0.5) * TILE_STEP * 0.6;
            let m = Vec2::new(i as f32, j as f32) * TILE_STEP + jitter;
            // A noisy edge: each tile has its own reach.
            if m.distance(g.centre) > r * (0.85 + 0.2 * hash(key ^ 0xAA)) {
                continue;
            }
            g.laid.push((i, j));
            if !s.inside(m, 0.3) {
                continue;
            }
            let size = Vec2::splat(TILE_SIZE * (0.8 + 0.4 * hash(key ^ 0x33)));
            if let Some((uv, sz)) = s.fit(m, size, hash(key) * std::f32::consts::TAU) {
                let angle = hash(key ^ 0x77) * std::f32::consts::TAU;
                out.restore.push(Stamp {
                    uv,
                    size: sz,
                    angle,
                    color: Color::WHITE,
                    brush: op::BRUSH_SPLAT,
                    seed: key,
                    channel: 0,
                });
                if k > 0.0 {
                    greys.tile(g.surf, (uv - s.uv_min) / k, sz / k, angle, key);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall() -> Surface {
        Surface::new(
            "wall",
            Vec3::new(-6.0, 13.0, -8.0),
            Vec3::X,
            -Vec3::Y,
            Vec3::Z,
            12.0,
            13.0,
            56.0,
            true,
        )
    }

    fn ground() -> Surface {
        Surface::new(
            "ground",
            Vec3::new(-14.0, 0.0, -12.0),
            Vec3::X,
            Vec3::Z,
            Vec3::Y,
            28.0,
            22.0,
            20.0,
            true,
        )
    }

    fn world() -> PaintWorld {
        let mut s = vec![wall(), ground()];
        pack(&mut s);
        PaintWorld::new(s, Vec::new())
    }

    /// The stamp's rotated quad lies inside the surface plus its gutter.
    fn within(s: &Surface, st: &Stamp) -> bool {
        let g = GUTTER / PAINT_SIZE as f32 + 1e-5;
        let (sa, ca) = (st.angle.sin().abs(), st.angle.cos().abs());
        let h = Vec2::new(
            st.size.x * ca + st.size.y * sa,
            st.size.x * sa + st.size.y * ca,
        ) * 0.5;
        st.uv.x - h.x >= s.uv_min.x - g
            && st.uv.x + h.x <= s.uv_max.x + g
            && st.uv.y - h.y >= s.uv_min.y - g
            && st.uv.y + h.y <= s.uv_max.y + g
    }

    #[test]
    fn surfaces_pack_without_overlap() {
        let mut s = vec![wall(), ground(), wall(), ground()];
        let used = pack(&mut s);
        assert!(used > 0.1 && used < 1.0);
        for a in 0..s.len() {
            for b in a + 1..s.len() {
                let (x, y) = (&s[a], &s[b]);
                let apart = x.uv_max.x <= y.uv_min.x
                    || y.uv_max.x <= x.uv_min.x
                    || x.uv_max.y <= y.uv_min.y
                    || y.uv_max.y <= x.uv_min.y;
                assert!(apart, "{a} and {b} overlap");
            }
        }
    }

    #[test]
    fn a_burst_on_a_wall_splats_it_and_the_ground_below() {
        let mut w = world();
        let mut out = Stamps::default();
        // Low on the wall: the burst reaches the plaza too.
        w.burst(
            &mut out,
            Vec3::new(0.0, 0.6, -7.98),
            Vec3::new(0.0, -2.0, -10.0),
            Color::WHITE,
            1,
            7,
            1.25,
            0.0,
        );
        assert_eq!(out.paint.len(), 2);
        assert!(
            out.paint
                .iter()
                .all(|s| s.channel == 1 && s.brush == op::BRUSH_SPLAT)
        );
        assert!(!w.drips.is_empty());
        assert!(w.growers.len() >= 2);
    }

    #[test]
    fn stamps_never_leave_their_surface_and_gutter() {
        let mut w = world();
        let mut out = Stamps::default();
        // Corners and edges of the wall, big balloons.
        for (k, p) in [
            Vec3::new(-5.9, 12.9, -7.98),
            Vec3::new(5.9, 0.2, -7.98),
            Vec3::new(0.0, 12.8, -7.98),
            Vec3::new(-13.8, 0.01, 9.8),
        ]
        .iter()
        .enumerate()
        {
            w.burst(
                &mut out,
                *p,
                Vec3::new(0.0, 0.0, -10.0),
                Color::WHITE,
                0,
                k as u32,
                1.6,
                0.0,
            );
        }
        for t in 0..60 {
            w.step(&mut out, t as f32 * 0.05, 0.05);
        }
        let surf_of = |st: &Stamp, w: &PaintWorld| w.surfaces.iter().any(|s| within(s, st));
        assert!(
            out.paint.iter().all(|st| surf_of(st, &w)),
            "a paint stamp left its region"
        );
        // The restore atlas has the same layout (uv), so the same check.
        assert!(!out.restore.is_empty());
        assert!(
            out.restore.iter().all(|st| surf_of(st, &w)),
            "a restore tile left its region"
        );
    }

    #[test]
    fn the_colour_spreads_over_time_and_then_stops() {
        let mut w = world();
        let mut out = Stamps::default();
        w.burst(
            &mut out,
            Vec3::new(0.0, 5.0, -7.98),
            Vec3::new(0.0, 0.0, -10.0),
            Color::WHITE,
            0,
            3,
            2.5,
            0.0,
        );
        let mut counts = Vec::new();
        for k in 1..=60 {
            let before = out.restore.len();
            w.step(&mut out, k as f32 * 0.05, 0.05);
            counts.push(out.restore.len() - before);
        }
        assert!(counts[..20].iter().sum::<usize>() > 10);
        assert!(w.growers.is_empty(), "growers finish after RESTORE_SECS");
        assert_eq!(counts[55..].iter().sum::<usize>(), 0);
    }

    #[test]
    fn the_meter_weights_surfaces_by_area() {
        let w = world();
        // The ground (bigger) fully restored, the wall not at all.
        let m = w.meter(|r| Some(if r == 1 { 1.0 } else { 0.0 }));
        let expect = 28.0 * 22.0 / (28.0 * 22.0 + 12.0 * 13.0);
        assert!((m - expect).abs() < 1e-4);
        assert_eq!(w.meter(|_| None), 0.0);
    }

    #[test]
    fn a_seeded_splat_is_fully_grown_and_dry() {
        let mut w = world();
        let mut out = Stamps::default();
        w.seed_splat(&mut out, 0, Vec2::new(6.0, 6.0), Color::WHITE, 2, 9, 1.2);
        assert!(w.growers.is_empty() && w.drips.is_empty() && w.impacts.is_empty());
        assert!(out.restore.len() > 20);
        assert!(out.paint.iter().any(|s| s.brush == op::BRUSH_DRIP));
    }
}
