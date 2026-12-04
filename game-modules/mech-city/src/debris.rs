//! Flying debris and dust: fixed pools, recycled oldest-first, so a frame
//! never holds more than the tier's caps however wild the smashing gets.
//!
//! Each pool is drawn as one instanced group built at full size on the
//! title screen (nothing is allocated mid-play); unused slots are scaled to
//! nothing. Debris is simple ballistics: gravity, a bounce or two on the
//! street, friction, a spin that settles, then it shrinks away. Dust puffs
//! billow up and out, grow, and sink.

use dadtainment_sdk::scene3d::{Quat, Tf3, Vec3};

use crate::city::Rand;

const GRAVITY: f32 = 9.8 * 1.6; // a touch quicker reads better at this scale
const DEBRIS_LIFE: f32 = 3.2;
const DUST_LIFE: f32 = 2.4;

#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub pos: Vec3,
    pub vel: Vec3,
    pub rot: Quat,
    pub spin: Vec3,
    pub size: f32,
    pub age: f32,
    pub life: f32,
    /// Which slot it's drawn in.
    pub slot: usize,
}

/// A fixed-capacity pool: `spawn` takes a free slot or recycles the
/// oldest live one.
#[derive(Clone, Debug)]
pub struct Pool {
    pub live: Vec<Piece>,
    pub cap: usize,
    /// Slots that changed since the last draw (their range), to send only
    /// what moved.
    pub dirty: Option<(usize, usize)>,
    free: Vec<usize>,
    hidden: Vec<usize>,
}

impl Pool {
    pub fn new(capacity: usize) -> Pool {
        Pool {
            live: Vec::with_capacity(capacity),
            cap: capacity,
            dirty: None,
            free: (0..capacity).rev().collect(),
            hidden: Vec::new(),
        }
    }

    /// Lowers (or raises, up to the built size) how many may be live.
    pub fn set_cap(&mut self, cap: usize) {
        self.cap = cap;
        while self.live.len() > self.cap {
            self.retire(0);
        }
    }

    fn mark(&mut self, slot: usize) {
        self.dirty = Some(match self.dirty {
            None => (slot, slot),
            Some((a, b)) => (a.min(slot), b.max(slot)),
        });
    }

    fn retire(&mut self, i: usize) {
        let p = self.live.remove(i);
        self.free.push(p.slot);
        self.hidden.push(p.slot);
        self.mark(p.slot);
    }

    pub fn spawn(&mut self, mut p: Piece) {
        if self.cap == 0 {
            return;
        }
        if self.live.len() >= self.cap || self.free.is_empty() {
            // The oldest goes (it's the one nearest its end anyway).
            let oldest = (0..self.live.len())
                .max_by(|&a, &b| {
                    (self.live[a].age / self.live[a].life)
                        .total_cmp(&(self.live[b].age / self.live[b].life))
                })
                .unwrap_or(0);
            self.retire(oldest);
        }
        p.slot = self.free.pop().unwrap();
        self.mark(p.slot);
        self.live.push(p);
    }

    /// The transforms to draw for slots `first..=last`, given each live
    /// piece's (or hidden slot's) transform.
    pub fn transforms(
        &mut self,
        total: usize,
        mut tf: impl FnMut(&Piece) -> Tf3,
    ) -> Option<(usize, Vec<Tf3>)> {
        let (a, b) = self.dirty.take()?;
        let b = b.min(total - 1);
        let mut out = vec![
            Tf3 {
                scale: Vec3::ZERO,
                ..Tf3::IDENTITY
            };
            b + 1 - a
        ];
        for p in &self.live {
            if (a..=b).contains(&p.slot) {
                out[p.slot - a] = tf(p);
            }
        }
        self.hidden.clear();
        Some((a, out))
    }

    /// Ballistic debris: falls, bounces on the street (y = 0), settles,
    /// shrinks away at the end of its life.
    pub fn step_debris(&mut self, dt: f32) {
        let mut i = 0;
        while i < self.live.len() {
            let p = &mut self.live[i];
            p.age += dt;
            if p.age >= p.life {
                self.retire(i);
                continue;
            }
            p.vel.y -= GRAVITY * dt;
            p.vel *= (-0.15 * dt).exp();
            p.pos += p.vel * dt;
            let r = p.size * 0.5;
            if p.pos.y < r {
                p.pos.y = r;
                if p.vel.y < -2.0 {
                    p.vel.y = -p.vel.y * 0.3;
                } else {
                    p.vel.y = 0.0;
                }
                p.vel.x *= 0.6;
                p.vel.z *= 0.6;
                p.spin *= 0.6;
            }
            let ang = p.spin * dt;
            if ang.length_squared() > 1e-8 {
                p.rot = Quat::from_scaled_axis(ang) * p.rot;
            }
            let slot = p.slot;
            self.mark(slot);
            i += 1;
        }
    }

    /// Dust: rises and spreads, slowing; grows.
    pub fn step_dust(&mut self, dt: f32) {
        let mut i = 0;
        while i < self.live.len() {
            let p = &mut self.live[i];
            p.age += dt;
            if p.age >= p.life {
                self.retire(i);
                continue;
            }
            p.vel *= (-1.3 * dt).exp();
            p.vel.y += 0.6 * dt;
            p.pos += p.vel * dt;
            let slot = p.slot;
            self.mark(slot);
            i += 1;
        }
    }
}

/// How a piece of debris is drawn: its size shrinks to nothing at the end.
pub fn debris_tf(p: &Piece) -> Tf3 {
    let k = 1.0 - ((p.age - p.life * 0.75) / (p.life * 0.25)).clamp(0.0, 1.0);
    Tf3 {
        pos: p.pos,
        rot: p.rot,
        scale: Vec3::splat(p.size * k),
    }
}

/// How a dust puff is drawn: facing the camera, growing, then shrinking
/// into the ground as it thins.
pub fn dust_tf(p: &Piece, cam: Quat) -> Tf3 {
    let f = p.age / p.life;
    let grow = p.size * (0.5 + 1.2 * f.sqrt());
    let fade = 1.0 - ((f - 0.6) / 0.4).clamp(0.0, 1.0);
    Tf3 {
        pos: p.pos,
        rot: cam * Quat::from_rotation_z(p.spin.x + f * p.spin.y),
        scale: Vec3::splat(grow * (0.35 + 0.65 * fade)),
    }
}

/// A burst of chunks from a hit at `at`, flying out along `out` (the
/// wall's outward direction) and up.
pub fn burst(pool: &mut Pool, r: &mut Rand, at: Vec3, out: Vec3, count: usize, size: f32) {
    for _ in 0..count {
        let spread = Vec3::new(r.r(-1.0, 1.0), r.r(0.2, 1.0), r.r(-1.0, 1.0));
        let vel = (out * r.r(4.0, 11.0) + spread * r.r(3.0, 7.0)) * (1.0 + size * 0.1);
        pool.spawn(Piece {
            pos: at + spread * 0.6,
            vel,
            rot: Quat::from_rotation_x(r.r(0.0, 6.0)) * Quat::from_rotation_y(r.r(0.0, 6.0)),
            spin: Vec3::new(r.r(-4.0, 4.0), r.r(-4.0, 4.0), r.r(-4.0, 4.0)),
            size: size * r.r(0.5, 1.2),
            age: 0.0,
            life: DEBRIS_LIFE * r.r(0.7, 1.0),
            slot: 0,
        });
    }
}

/// Dust puffs round a point: a ring (`ring` > 0) or a plume.
pub fn puff(pool: &mut Pool, r: &mut Rand, at: Vec3, count: usize, size: f32, ring: f32) {
    for i in 0..count {
        let a = i as f32 / count.max(1) as f32 * std::f32::consts::TAU + r.r(-0.3, 0.3);
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let vel = if ring > 0.0 {
            dir * ring * r.r(0.7, 1.2) + Vec3::Y * r.r(0.5, 2.0)
        } else {
            dir * r.r(1.0, 3.0) + Vec3::Y * r.r(2.0, 5.0)
        };
        pool.spawn(Piece {
            pos: at + dir * r.r(0.0, 1.5),
            vel,
            rot: Quat::IDENTITY,
            spin: Vec3::new(r.r(0.0, 6.0), r.r(-1.0, 1.0), 0.0),
            size: size * r.r(0.7, 1.3),
            age: 0.0,
            life: DUST_LIFE * r.r(0.7, 1.1),
            slot: 0,
        });
    }
}

/// Dust puffs set round a circle of `radius` about `centre` (at its
/// height), rolling outward at `speed` (the old works settling).
pub fn ring(
    pool: &mut Pool,
    r: &mut Rand,
    centre: Vec3,
    radius: f32,
    count: usize,
    size: f32,
    speed: f32,
) {
    for i in 0..count {
        let a = (i as f32 + r.r(-0.3, 0.3)) / count.max(1) as f32 * std::f32::consts::TAU;
        let dir = Vec3::new(a.sin(), 0.0, a.cos());
        pool.spawn(Piece {
            pos: centre + dir * radius,
            vel: dir * speed * r.r(0.7, 1.2) + Vec3::Y * r.r(0.6, 2.0),
            rot: Quat::IDENTITY,
            spin: Vec3::new(r.r(0.0, 6.0), r.r(-1.0, 1.0), 0.0),
            size: size * r.r(0.75, 1.25),
            age: 0.0,
            life: DUST_LIFE * r.r(0.8, 1.15),
            slot: 0,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece() -> Piece {
        Piece {
            pos: Vec3::new(0.0, 10.0, 0.0),
            vel: Vec3::ZERO,
            rot: Quat::IDENTITY,
            spin: Vec3::ZERO,
            size: 1.0,
            age: 0.0,
            life: 3.0,
            slot: 0,
        }
    }

    #[test]
    fn the_pool_never_exceeds_its_cap_and_recycles_the_oldest() {
        let mut pool = Pool::new(10);
        for i in 0..25 {
            let mut p = piece();
            p.age = i as f32 * 0.01;
            pool.spawn(p);
            pool.step_debris(0.01);
            assert!(pool.live.len() <= 10);
        }
        // The survivors are the newest: every slot distinct.
        let mut slots: Vec<usize> = pool.live.iter().map(|p| p.slot).collect();
        slots.sort();
        slots.dedup();
        assert_eq!(slots.len(), pool.live.len());
        assert!(slots.iter().all(|&s| s < 10));
    }

    #[test]
    fn a_lower_cap_drops_the_extra_at_once() {
        let mut pool = Pool::new(40);
        for _ in 0..40 {
            pool.spawn(piece());
        }
        pool.set_cap(12);
        assert_eq!(pool.live.len(), 12);
        for _ in 0..30 {
            pool.spawn(piece());
        }
        assert_eq!(pool.live.len(), 12);
        pool.set_cap(0);
        pool.spawn(piece());
        assert!(pool.live.is_empty(), "a zero cap spawns nothing");
    }

    #[test]
    fn debris_falls_bounces_settles_and_expires() {
        let mut pool = Pool::new(4);
        pool.spawn(Piece {
            vel: Vec3::new(5.0, 6.0, 0.0),
            ..piece()
        });
        let mut lowest = f32::MAX;
        for _ in 0..60 {
            pool.step_debris(1.0 / 30.0);
            if let Some(p) = pool.live.first() {
                lowest = lowest.min(p.pos.y);
            }
        }
        assert!(lowest >= 0.49, "never under the street: {lowest}");
        let p = pool.live[0];
        assert!(p.vel.length() < 3.0, "settling: {:?}", p.vel);
        for _ in 0..90 {
            pool.step_debris(1.0 / 30.0);
        }
        assert!(pool.live.is_empty());
    }

    #[test]
    fn only_moved_slots_are_sent() {
        let mut pool = Pool::new(50);
        assert!(pool.transforms(50, debris_tf).is_none(), "nothing to send");
        pool.spawn(piece());
        let (first, tfs) = pool.transforms(50, debris_tf).unwrap();
        assert_eq!((first, tfs.len()), (pool.live[0].slot, 1));
        assert!(pool.transforms(50, debris_tf).is_none());
    }

    #[test]
    fn bursts_and_puffs_stay_within_the_cap() {
        let mut pool = Pool::new(30);
        let mut r = Rand::new(1);
        for _ in 0..10 {
            burst(
                &mut pool,
                &mut r,
                Vec3::new(0.0, 8.0, 0.0),
                Vec3::Z,
                14,
                1.2,
            );
        }
        assert_eq!(pool.live.len(), 30);
        let mut dust = Pool::new(12);
        for _ in 0..5 {
            puff(&mut dust, &mut r, Vec3::ZERO, 10, 4.0, 6.0);
        }
        assert_eq!(dust.live.len(), 12);
    }
}
