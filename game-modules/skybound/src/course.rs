//! The flight: one route through the sky archipelago, the same every
//! time (players learn it, and know where the grotto is), and what lies
//! along it.
//!
//! The flock flies along the route; each flyer steers within a corridor
//! around it (flock.rs). The route climbs out of a cloud bank, follows a
//! river of wisps, threads ring arches, dives under the Great Island
//! through its glowing grotto, runs under the aurora and glides home to
//! the nest island, where the family photo is taken.
//!
//! Units are metres; the route starts at the origin heading -Z.

use dadtainment_sdk::scene3d::Vec3;

/// The route's length (m): about 2 1/2 minutes at the flock's speed
/// ("2 possibly 3 minute levels").
pub const LENGTH: f32 = 3500.0;
/// Where the route passes under the Great Island (m).
pub const GREAT_AT: f32 = 2100.0;
/// Route samples every this many metres.
const STEP: f32 = 2.0;
/// The corridor around the route a flyer can roam (m, either side; up and
/// down).
pub const HALF_WIDTH: f32 = 26.0;
pub const HALF_HEIGHT: f32 = 16.0;

/// The cloud sea: its base, and its tops (low and high), in metres.
pub const CLOUD_BASE: f32 = -260.0;
pub const CLOUD_TOP_LO: f32 = -60.0;
pub const CLOUD_TOP_HI: f32 = -5.0;
/// The cloud bank the flight starts in: centre (x, z), radius, top.
pub const BANK: [f32; 4] = [0.0, -150.0, 520.0, 58.0];

/// The parts of the flight (for the caption that names each).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Climb,
    WispRiver,
    RingArches,
    DeepDive,
    AuroraRun,
    Home,
}

impl Part {
    pub fn at(s: f32) -> Part {
        match s {
            s if s < 300.0 => Part::Climb,
            s if s < 950.0 => Part::WispRiver,
            s if s < 1750.0 => Part::RingArches,
            s if s < 2400.0 => Part::DeepDive,
            s if s < 3150.0 => Part::AuroraRun,
            _ => Part::Home,
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Part::Climb => "Flap to climb!",
            Part::WispRiver => "The Wisp River",
            Part::RingArches => "The Ring Arches",
            Part::DeepDive => "Under the Great Island",
            Part::AuroraRun => "The Aurora Run",
            Part::Home => "Home to the nest",
        }
    }
}

/// A point on the route.
#[derive(Clone, Copy, Debug)]
pub struct Pt {
    pub pos: Vec3,
    /// Horizontal heading (unit).
    pub fwd: Vec3,
    /// To the right of the heading (unit, horizontal).
    pub right: Vec3,
    /// The route's climb (dy/ds).
    pub slope: f32,
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The route's height at s.
fn altitude(s: f32) -> f32 {
    let cruise = 90.0 + 14.0 * (s / 310.0).sin();
    let climb = smooth(0.0, 330.0, s) * cruise;
    let dive = smooth(1750.0, 1950.0, s) - smooth(2220.0, 2440.0, s);
    let home = smooth(3100.0, 3480.0, s);
    let base = climb + (32.0 - cruise) * dive;
    base + (68.0 - base) * home
}

/// The heading's turning (radians) at s: long, gentle curves.
fn heading(s: f32) -> f32 {
    0.38 * (s / 640.0).sin() + 0.22 * (s / 233.0 + 1.3).sin() * smooth(300.0, 600.0, s)
}

pub struct Wisp {
    pub s: f32,
    pub x: f32,
    pub y: f32,
}

pub struct Ring {
    pub s: f32,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IslandKind {
    Plain,
    /// Over the dive: the route passes under it, through its grotto.
    Great,
    /// At the end: the flock lands on it for the photo.
    Nest,
}

pub struct Island {
    pub pos: Vec3,
    pub r: f32,
    pub kind: IslandKind,
    pub seed: u32,
}

pub struct Course {
    pts: Vec<Pt>,
    pub wisps: Vec<Wisp>,
    pub rings: Vec<Ring>,
    pub islands: Vec<Island>,
}

fn rnd(seed: u32, i: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B1) ^ i.wrapping_mul(0x85EB_CA77);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x & 0xff_ffff) as f32 / 16_777_215.0
}

impl Course {
    pub fn new() -> Course {
        let n = (LENGTH / STEP) as usize + 2;
        let mut pts = Vec::with_capacity(n);
        let (mut x, mut z) = (0.0f32, 0.0f32);
        for i in 0..n {
            let s = i as f32 * STEP;
            let h = heading(s);
            let fwd = Vec3::new(-h.sin(), 0.0, -h.cos());
            let y = altitude(s);
            let slope = (altitude(s + 1.0) - altitude(s - 1.0)) * 0.5;
            pts.push(Pt {
                pos: Vec3::new(x, y, z),
                fwd,
                right: fwd.cross(Vec3::Y),
                slope,
            });
            x += fwd.x * STEP;
            z += fwd.z * STEP;
        }
        let mut c = Course {
            pts,
            wisps: Vec::new(),
            rings: Vec::new(),
            islands: Vec::new(),
        };
        c.lay_out();
        c
    }

    /// The route at s (clamped to its ends), interpolated.
    pub fn at(&self, s: f32) -> Pt {
        let f = (s.max(0.0) / STEP).min((self.pts.len() - 2) as f32);
        let i = f as usize;
        let k = f - i as f32;
        let (a, b) = (self.pts[i], self.pts[i + 1]);
        let fwd = a.fwd.lerp(b.fwd, k).normalize();
        Pt {
            pos: a.pos.lerp(b.pos, k),
            fwd,
            right: fwd.cross(Vec3::Y),
            slope: a.slope + (b.slope - a.slope) * k,
        }
    }

    /// A point in the corridor: x to the right of the route, y above it.
    pub fn place(&self, s: f32, x: f32, y: f32) -> Vec3 {
        let p = self.at(s);
        p.pos + p.right * x + Vec3::Y * y
    }

    /// The guide line through the corridor (x across, y up, metres): the
    /// path the guiding bird flies and the flock eases back to. It sways
    /// gently (never faster than about 2.5 m/s across at flight speed), and
    /// every wisp pattern and ring sits on it or within easy reach of it.
    pub fn line(&self, s: f32) -> (f32, f32) {
        let env = smooth(330.0, 480.0, s) * (1.0 - smooth(3150.0, 3400.0, s));
        (
            env * 8.0 * (s / 95.0).sin(),
            env * 2.5 * (s / 170.0 + 0.7).sin(),
        )
    }

    fn lay_out(&mut self) {
        let on = |c: &Course, s: f32, dx: f32, dy: f32| {
            let (x, y) = c.line(s);
            Wisp {
                s,
                x: x + dx,
                y: y + dy,
            }
        };
        // The Wisp River: a long ribbon weaving lightly across the line.
        let mut s = 360.0;
        while s < 950.0 {
            let w = on(self, s, 5.0 * (s / 40.0).sin(), 1.2 * (s / 23.0).sin());
            self.wisps.push(w);
            s += 8.0;
        }
        // The Ring Arches: rings on the line as it sways, wisps between.
        let mut s = 1000.0;
        while s < 1750.0 {
            let (x, y) = self.line(s);
            self.rings.push(Ring { s, x, y });
            for j in 1..5u32 {
                let side = if j.is_multiple_of(2) { 1.0 } else { -1.0 };
                let w = on(self, s + j as f32 * 25.0, side * 3.5, 0.0);
                self.wisps.push(w);
            }
            s += 125.0;
        }
        // The Deep Dive: a slow helix of wisps round the line in the grotto.
        let mut s = 1960.0;
        while s < 2240.0 {
            let a = (s - 1960.0) / 200.0 * std::f32::consts::TAU;
            let w = on(self, s, 4.0 * a.cos(), 2.5 * a.sin());
            self.wisps.push(w);
            s += 6.0;
        }
        // The Aurora Run: rings on the line, arcs of wisps sweeping from
        // side to side over the top between them.
        let mut s = 2440.0;
        while s < 3100.0 {
            let (x, y) = self.line(s);
            self.rings.push(Ring { s, x, y });
            let side = if self.rings.len().is_multiple_of(2) {
                1.0
            } else {
                -1.0
            };
            for j in 0..8 {
                let a = j as f32 / 7.0 * std::f32::consts::PI;
                let w = on(
                    self,
                    s + 20.0 + j as f32 * 15.0,
                    side * 5.0 * a.cos(),
                    3.0 * a.sin(),
                );
                self.wisps.push(w);
            }
            s += 150.0;
        }
        // Home: a last few straight on, toward the nest.
        let mut s = 3160.0;
        while s < 3450.0 {
            let w = on(self, s, 0.0, 0.0);
            self.wisps.push(w);
            s += 15.0;
        }
        // A few strays off to the side, for the curious (a small detour:
        // out of reach of someone just following the line).
        for i in 0..40 {
            let s = 400.0 + rnd(5, i) * 2700.0;
            let side = if i.is_multiple_of(2) { 1.0 } else { -1.0 };
            let w = on(
                self,
                s,
                side * (7.5 + rnd(6, i) * 4.0),
                (rnd(7, i) - 0.5) * 8.0,
            );
            self.wisps.push(w);
        }
        self.wisps.sort_by(|a, b| a.s.total_cmp(&b.s));

        // Islands: the two set pieces, then the archipelago along the way.
        let great = self.at(GREAT_AT);
        self.islands.push(Island {
            pos: great.pos + Vec3::Y * 250.0,
            r: 190.0,
            kind: IslandKind::Great,
            seed: 101,
        });
        let end = self.at(LENGTH);
        self.islands.push(Island {
            pos: end.pos + end.fwd * 14.0 - Vec3::Y * 1.0,
            r: 46.0,
            kind: IslandKind::Nest,
            seed: 202,
        });
        let mut i = 0u32;
        let mut s = 120.0;
        while s < LENGTH + 600.0 {
            i += 1;
            let p = self.at(s.min(LENGTH));
            let side = if i.is_multiple_of(2) { 1.0 } else { -1.0 };
            let r = 22.0 + rnd(11, i).powf(1.5) * 130.0;
            let lateral = side * (r + 60.0 + rnd(12, i) * 380.0);
            let y = p.pos.y - 120.0 + rnd(13, i) * 190.0;
            let pos = p.pos + p.right * lateral + p.fwd * (rnd(14, i) - 0.5) * 80.0;
            self.try_island(Vec3::new(pos.x, y.max(CLOUD_TOP_LO + 10.0), pos.z), r, i);
            s += 70.0 + rnd(15, i) * 90.0;
        }
        // The far archipelago: big islands kilometres off, for depth.
        for j in 0..26u32 {
            let s = rnd(21, j) * LENGTH;
            let p = self.at(s);
            let side = if j.is_multiple_of(2) { 1.0 } else { -1.0 };
            let r = 120.0 + rnd(22, j) * 260.0;
            let pos = p.pos + p.right * side * (900.0 + rnd(23, j) * 4000.0);
            self.try_island(
                Vec3::new(pos.x, p.pos.y - 100.0 + rnd(24, j) * 450.0, pos.z),
                r,
                500 + j,
            );
        }
    }

    /// Adds an island if it keeps clear of the corridor and of the others.
    fn try_island(&mut self, pos: Vec3, r: f32, seed: u32) -> bool {
        if self.near_route(pos, r + HALF_WIDTH + 30.0) {
            return false;
        }
        if self
            .islands
            .iter()
            .any(|o| Vec3::new(o.pos.x - pos.x, 0.0, o.pos.z - pos.z).length() < (o.r + r) * 1.4)
        {
            return false;
        }
        self.islands.push(Island {
            pos,
            r,
            kind: IslandKind::Plain,
            seed,
        });
        true
    }

    /// Whether anything of an island this wide at pos comes within `clear`
    /// of the route (islands hang down to ~1.2 r below their rim).
    fn near_route(&self, pos: Vec3, clear: f32) -> bool {
        self.pts.iter().step_by(5).any(|p| {
            let flat = Vec3::new(p.pos.x - pos.x, 0.0, p.pos.z - pos.z).length();
            let dy = p.pos.y - pos.y;
            flat < clear && dy > -clear * 1.2 - 20.0 && dy < clear * 0.4 + 20.0
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_route_is_the_same_every_time() {
        let (a, b) = (Course::new(), Course::new());
        assert_eq!(a.islands.len(), b.islands.len());
        assert_eq!(a.wisps.len(), b.wisps.len());
        assert!((a.at(GREAT_AT).pos - b.at(GREAT_AT).pos).length() < 1e-4);
    }

    #[test]
    fn the_route_starts_in_the_bank_and_climbs_out() {
        let c = Course::new();
        assert!(c.at(0.0).pos.y < BANK[3] - 20.0);
        assert!(c.at(400.0).pos.y > BANK[3] + 5.0);
    }

    #[test]
    fn the_route_stays_above_the_cloud_sea_after_the_climb() {
        let c = Course::new();
        let mut s = 400.0;
        while s < LENGTH {
            assert!(c.at(s).pos.y - HALF_HEIGHT > CLOUD_TOP_LO, "s {s}");
            s += 25.0;
        }
    }

    #[test]
    fn rings_and_wisps_are_in_the_corridor() {
        let c = Course::new();
        assert!(c.rings.len() >= 10);
        assert!(c.wisps.len() >= 200);
        for r in &c.rings {
            assert!(r.x.abs() + 6.0 < HALF_WIDTH && r.y.abs() + 6.0 < HALF_HEIGHT * 1.2);
        }
        for w in &c.wisps {
            assert!(w.x.abs() < HALF_WIDTH && w.y.abs() < HALF_HEIGHT && w.s > 0.0 && w.s < LENGTH);
        }
    }

    #[test]
    fn everything_is_within_easy_reach_of_the_line() {
        let c = Course::new();
        let near = |s: f32, x: f32, y: f32, d: f32| {
            let (lx, ly) = c.line(s);
            (x - lx).hypot(y - ly) <= d
        };
        for r in &c.rings {
            assert!(near(r.s, r.x, r.y, 0.01), "ring at {}", r.s);
        }
        // All but the strays within 6 m (a flyer's reach is 5: a small
        // nudge of the arms); strays within 12.
        let close = c.wisps.iter().filter(|w| near(w.s, w.x, w.y, 6.0)).count();
        assert!(close + 40 >= c.wisps.len(), "{close} of {}", c.wisps.len());
        assert!(c.wisps.iter().all(|w| near(w.s, w.x, w.y, 12.0)));
        // The line sways gently: under 3 m/s across at 27 m/s.
        let mut s = 0.0;
        while s < LENGTH {
            let (a, b) = (c.line(s).0, c.line(s + 1.0).0);
            assert!((b - a).abs() * 27.0 < 3.0, "s {s}");
            s += 5.0;
        }
    }

    #[test]
    fn plain_islands_keep_clear_of_the_corridor() {
        let c = Course::new();
        assert!(c.islands.len() > 30);
        for isl in c.islands.iter().filter(|i| i.kind == IslandKind::Plain) {
            assert!(
                !c.near_route(isl.pos, isl.r + HALF_WIDTH + 20.0),
                "island at {:?}",
                isl.pos
            );
        }
    }

    #[test]
    fn the_great_island_arches_over_the_dive() {
        let c = Course::new();
        let g = c
            .islands
            .iter()
            .find(|i| i.kind == IslandKind::Great)
            .unwrap();
        let p = c.at(GREAT_AT);
        // Its underside (down to ~1.2 r) stays above the corridor's top.
        assert!(
            g.pos.y - g.r * 1.17 > p.pos.y + HALF_HEIGHT,
            "{} vs {}",
            g.pos.y - g.r * 1.17,
            p.pos.y
        );
    }

    #[test]
    fn parts_follow_each_other() {
        assert_eq!(Part::at(0.0), Part::Climb);
        assert_eq!(Part::at(GREAT_AT), Part::DeepDive);
        assert_eq!(Part::at(LENGTH), Part::Home);
    }
}
