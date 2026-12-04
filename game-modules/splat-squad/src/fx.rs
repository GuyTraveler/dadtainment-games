//! What flies: balloons on their arcs, paint droplets, the paint wave and
//! the fountain's water. Plain simulation (no drawing), so the rules are
//! tested on their own; lib.rs moves the nodes.

use dadtainment_sdk::scene3d::Vec3;

use crate::paint::Surface;

/// Near a level's fountain (if it has one), low enough to be in its bowl.
fn in_fountain(fountain: Option<Vec3>, p: Vec3, r: f32) -> bool {
    fountain.is_some_and(|f| Vec3::new(p.x - f.x, 0.0, p.z - f.z).length() < r)
}

/// Arcade gravity (m/s²): a little floatier than real, so arcs read.
pub const GRAVITY: f32 = 9.0;
/// A throw's reach: power 0 lobs this far, power 1 this much further.
pub const RANGE_MIN: f32 = 4.0;
pub const RANGE_SPAN: f32 = 16.0;
/// Past a wall, every metre of extra reach climbs it this much.
pub const CLIMB: f32 = 1.3;
pub const FOUNTAIN_R: f32 = 2.6;

/// Where a throw lands: aim from the hand's path (yaw), power picks how
/// far. A throw that reaches a wall climbs it, so power picks the storey.
pub fn throw_target(from: Vec3, yaw: f32, power: f32, surfaces: &[Surface]) -> Vec3 {
    let dir = Vec3::new(yaw.sin(), 0.0, -yaw.cos());
    let range = RANGE_MIN + power.clamp(0.0, 1.0) * RANGE_SPAN;
    let p0 = Vec3::new(from.x, 0.0, from.z);
    let mut best: Option<(f32, Vec3, f32)> = None;
    for s in surfaces.iter().filter(|s| s.vertical) {
        let dn = dir.dot(s.n);
        if dn >= -0.05 {
            continue;
        }
        let t = (s.origin - p0).dot(s.n) / dn;
        if t <= 0.0 || t > range {
            continue;
        }
        let q = p0 + dir * t;
        let (m, _) = s.local(q);
        if m.x < 0.0 || m.x > s.w || best.is_some_and(|b| t >= b.0) {
            continue;
        }
        best = Some((t, q, s.origin.y - 0.6));
    }
    match best {
        Some((t, q, top)) => q + Vec3::Y * (1.0 + (range - t) * CLIMB).min(top),
        None => p0 + dir * range,
    }
}

/// The launch velocity that carries a balloon from `from` to `to` (a
/// flight time that grows with distance, so long throws arc higher).
pub fn launch(from: Vec3, to: Vec3) -> Vec3 {
    let tf = 0.5 + to.distance(from) * 0.035;
    (to - from) / tf + Vec3::Y * 0.5 * GRAVITY * tf
}

/// The first paint surface the segment a->b crosses (front to back):
/// (surface, point). The hall's front is a gable: nothing above its roofline.
pub fn hit_surface(surfaces: &[Surface], a: Vec3, b: Vec3) -> Option<(usize, Vec3)> {
    let mut best: Option<(f32, usize, Vec3)> = None;
    for (i, s) in surfaces.iter().enumerate() {
        if s.name == "ground" || s.name.starts_with("card") {
            continue;
        }
        let da = (a - s.origin).dot(s.n);
        let db = (b - s.origin).dot(s.n);
        if da > 0.0 && db <= 0.0 {
            let f = da / (da - db);
            let q = a.lerp(b, f);
            let (m, _) = s.local(q);
            if !s.inside(m, 0.0) || !s.solid(m) {
                continue;
            }
            if best.is_none_or(|bb| f < bb.0) {
                best = Some((f, i, q));
            }
        }
    }
    best.map(|(_, i, q)| (i, q))
}

/// What a balloon hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Wall { surf: usize, at: Vec3 },
    Ground { at: Vec3 },
    Fountain { at: Vec3 },
}

impl Hit {
    pub fn at(&self) -> Vec3 {
        match *self {
            Hit::Wall { at, .. } | Hit::Ground { at } | Hit::Fountain { at } => at,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Balloon {
    pub pos: Vec3,
    pub vel: Vec3,
    pub slot: usize,
    pub age: f32,
    pub seed: u32,
    /// Golden minute: a mega balloon (a bigger splat).
    pub mega: bool,
}

impl Balloon {
    /// Moves it on (in small steps, so it can't tunnel through a wall);
    /// what it hit, if anything (`fountain`: the level's, if any).
    pub fn step(&mut self, dt: f32, surfaces: &[Surface], fountain: Option<Vec3>) -> Option<Hit> {
        self.age += dt;
        let steps = (dt / 0.01).ceil().max(1.0) as usize;
        let h = dt / steps as f32;
        for _ in 0..steps {
            let a = self.pos;
            self.vel.y -= GRAVITY * h;
            let b = a + self.vel * h;
            if let Some((surf, at)) = hit_surface(surfaces, a, b) {
                return Some(Hit::Wall { surf, at });
            }
            if b.y < 0.75 && in_fountain(fountain, b, FOUNTAIN_R) {
                return Some(Hit::Fountain { at: b });
            }
            if b.y <= 0.0 {
                let f = a.y / (a.y - b.y).max(1e-4);
                return Some(Hit::Ground { at: a.lerp(b, f) });
            }
            self.pos = b;
        }
        // Lost far away (thrown off the square): gone.
        if self.age > 6.0 {
            return Some(Hit::Ground { at: self.pos });
        }
        None
    }
}

/// A paint droplet flung from a burst: falls and leaves a small splat
/// where it lands on the plaza.
#[derive(Clone, Copy, Debug)]
pub struct Drop {
    pub pos: Vec3,
    pub vel: Vec3,
    pub size: f32,
    pub stamps: bool,
}

pub fn hash(x: u32) -> f32 {
    let mut h = x.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xFFFF) as f32 / 65535.0
}

/// A burst's spray: drops flung out from the surface, and a fast flat
/// sheet along it (the splash's crown).
pub fn spray(at: Vec3, normal: Vec3, vel: Vec3, n: usize, seed: u32) -> Vec<Drop> {
    let t1 = normal.any_orthonormal_vector();
    let t2 = normal.cross(t1);
    let mut out = Vec::with_capacity(n);
    for i in 0..n as u32 {
        let h = |k: u32| hash(seed.wrapping_mul(31).wrapping_add(i * 7 + k));
        let a = h(0) * std::f32::consts::TAU;
        let side = t1 * a.cos() + t2 * a.sin();
        let sheet = i % 3 == 0;
        let v = if sheet {
            side * (5.0 + 4.0 * h(1)) + normal * (0.8 + 1.2 * h(2))
        } else {
            normal * (1.5 + 4.0 * h(2)) + side * (2.0 + 5.0 * h(1)) + vel * 0.08 + Vec3::Y * 1.5
        };
        let size = if sheet {
            0.06 + 0.06 * h(3)
        } else {
            0.03 + 0.07 * h(3) * h(3)
        };
        out.push(Drop {
            pos: at + normal * 0.1,
            vel: v,
            size,
            stamps: h(4) > 0.35,
        });
    }
    out
}

impl Drop {
    /// Moves it; true once it has landed (y <= floor).
    pub fn step(&mut self, dt: f32, floor: f32) -> bool {
        self.vel.y -= GRAVITY * dt;
        self.pos += self.vel * dt;
        self.pos.y <= floor
    }
}

/// A rolling paint wave (the two-hand push): rises, rolls forward, and
/// breaks on the fountain or the first wall.
#[derive(Clone, Debug)]
pub struct Wave {
    pub pos: Vec3,
    pub dir: Vec3,
    pub slot: usize,
    pub width: f32,
    pub age: f32,
    pub travelled: f32,
    pub seed: u32,
    /// Next swath / colour growth along its path (metres travelled).
    pub next_swath: f32,
    pub next_grow: f32,
}

pub const WAVE_SPEED: f32 = 7.5;
pub const WAVE_REACH: f32 = 15.0;

impl Wave {
    /// A wave from `at`, rolling the way the player faces (`yaw`: 0 straight
    /// at the town, + to the right).
    pub fn new(at: Vec3, yaw: f32, slot: usize, seed: u32) -> Wave {
        Wave {
            pos: at,
            dir: Vec3::new(yaw.sin(), 0.0, -yaw.cos()),
            slot,
            width: 3.2,
            age: 0.0,
            travelled: 0.0,
            seed,
            next_swath: 0.0,
            next_grow: 1.0,
        }
    }

    /// Its height (0..1 of full): rises fast, shrinks near the end.
    pub fn height(&self) -> f32 {
        (self.age / 0.25).min(1.0) * (1.0 - (self.travelled / (WAVE_REACH + 1.0)).powi(3)).max(0.2)
    }

    /// Rolls on; Some(where it breaks, the surface's normal) when it does.
    pub fn step(
        &mut self,
        dt: f32,
        surfaces: &[Surface],
        fountain: Option<Vec3>,
    ) -> Option<(Vec3, Vec3)> {
        self.age += dt;
        let step = WAVE_SPEED * dt;
        self.pos += self.dir * step;
        self.travelled += step;
        let front = self.pos + self.dir + Vec3::Y * 0.5;
        if let Some((s, at)) = hit_surface(surfaces, self.pos + Vec3::Y * 0.5, front) {
            return Some((at, surfaces[s].n));
        }
        if in_fountain(fountain, front, FOUNTAIN_R) || self.travelled > WAVE_REACH {
            return Some((front - self.dir * 0.3, -self.dir));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::Kind;
    use crate::paint::pack;
    use crate::town::{FOUNTAIN, PLAYER_Z};

    fn surfaces() -> Vec<Surface> {
        let mut t = Kind::Square.build();
        pack(&mut t.surfaces);
        t.surfaces
    }

    #[test]
    fn power_picks_the_storey_of_the_hall() {
        let s = surfaces();
        let from = Vec3::new(0.0, 2.0, PLAYER_Z);
        let low = throw_target(from, 0.0, 0.62, &s);
        let high = throw_target(from, 0.0, 0.85, &s);
        assert!(
            (low.z - -8.0).abs() < 0.01 && (high.z - -8.0).abs() < 0.01,
            "both reach the hall: {low} {high}"
        );
        assert!(low.y > 1.0 && low.y < 5.0, "low {low}");
        assert!(high.y > low.y + 3.0, "high {high}");
        // A soft lob lands on the plaza.
        let lob = throw_target(from, 0.0, 0.1, &s);
        assert_eq!(lob.y, 0.0);
        assert!(lob.z > -8.0);
    }

    #[test]
    fn a_thrown_balloon_flies_to_its_target_and_bursts_there() {
        let s = surfaces();
        let from = Vec3::new(-1.9, 2.0, PLAYER_Z);
        let to = throw_target(from, 0.12, 0.7, &s);
        let mut b = Balloon {
            pos: from,
            vel: launch(from, to),
            slot: 0,
            age: 0.0,
            seed: 1,
            mega: false,
        };
        let mut hit = None;
        for _ in 0..400 {
            if let Some(h) = b.step(1.0 / 60.0, &s, Some(FOUNTAIN)) {
                hit = Some(h);
                break;
            }
        }
        match hit {
            Some(Hit::Wall { surf, at }) => {
                assert_eq!(s[surf].name, "hall");
                assert!(at.distance(to) < 0.5, "{at} vs {to}");
            }
            other => panic!("expected the hall, got {other:?}"),
        }
    }

    #[test]
    fn nothing_hits_the_sky_above_the_halls_roofline() {
        let s = surfaces();
        // Through the hall's front plane above the eaves, beside the gable.
        assert!(
            hit_surface(&s, Vec3::new(5.5, 11.5, -7.0), Vec3::new(5.5, 11.5, -9.0))
                .is_none_or(|(i, _)| s[i].name != "hall")
        );
        assert!(hit_surface(&s, Vec3::new(0.0, 11.5, -7.0), Vec3::new(0.0, 11.5, -9.0)).is_some());
    }

    #[test]
    fn a_wave_rolls_and_breaks_on_the_hall_or_the_fountain() {
        let s = surfaces();
        for (x, near_fountain) in [(0.0, false), (-7.0, true)] {
            let mut w = Wave::new(Vec3::new(x, 0.0, PLAYER_Z - 0.8), 0.0, 0, 1);
            let mut broke = None;
            for _ in 0..600 {
                if let Some(b) = w.step(1.0 / 60.0, &s, Some(FOUNTAIN)) {
                    broke = Some(b);
                    break;
                }
            }
            let (at, _) = broke.expect("it breaks");
            if near_fountain {
                assert!(
                    Vec3::new(at.x - FOUNTAIN.x, 0.0, at.z - FOUNTAIN.z).length()
                        < FOUNTAIN_R + 1.5,
                    "{at}"
                );
            } else {
                assert!((at.z - -8.0).abs() < 0.6, "{at}");
            }
        }
    }

    #[test]
    fn spray_flies_out_of_the_wall_and_lands() {
        let drops = spray(
            Vec3::new(0.0, 3.0, -8.0),
            Vec3::Z,
            Vec3::new(0.0, 0.0, -10.0),
            30,
            9,
        );
        assert_eq!(drops.len(), 30);
        let mut landed = 0;
        for mut d in drops {
            assert!(d.vel.z > -0.5, "out of the wall, not into it");
            for _ in 0..300 {
                if d.step(1.0 / 60.0, 0.0) {
                    landed += 1;
                    break;
                }
            }
        }
        assert_eq!(landed, 30);
    }
}
