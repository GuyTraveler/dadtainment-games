//! A round's pace: its length, how much of the town a squad paints before
//! the rest floods with colour (scaled to the players), and the autoplay
//! painter, who plays like a child: turns towards some grey (or anywhere),
//! throws every couple of seconds, now and then sends a wave.
//!
//! The timing tests play whole rounds of every level with one and two of
//! these bots, without an engine (greys.rs keeps the coverage), and check
//! that a level takes two to three minutes.

use dadtainment_sdk::scene3d::Vec3;

use crate::aim::{YAW_PER_TURN, resolve};
use crate::fx::{self, hash};
use crate::gesture::Move;
use crate::level::Kind;
use crate::paint::PaintWorld;

/// The longest a round goes on (it ends when the town is painted).
pub const ROUND_SECS: f32 = 180.0;
/// The last stretch is golden: mega balloons.
pub const GOLDEN_SECS: f32 = 60.0;
/// A splat's radius (metres; the colour spreads RESTORE_REACH times as
/// far), and a mega balloon's.
pub const SPLAT_RADIUS: f32 = 1.45;
pub const MEGA_RADIUS: f32 = 1.9;
/// A wave lays a little colour every this many metres it rolls, and a
/// splash where it breaks.
pub const WAVE_GROW_EVERY: f32 = 2.2;
pub const WAVE_GROW_R: f32 = 0.6;
pub const WAVE_BREAK_R: f32 = 1.4;

/// The share of the town (the meter's parts) a squad of `players` paints
/// before the rest floods with colour: the round's goal. Fewer players,
/// less to paint. (A level with less wall to paint asks a little more of
/// it: `Kind::goal_scale`.)
pub fn goal(kind: Kind, players: usize) -> f32 {
    let base = match players {
        0 | 1 => 0.6,
        _ => 0.78,
    };
    (base * kind.goal_scale()).min(0.92)
}

/// The meter shown: the way to the goal (0..1).
pub fn progress(meter: f32, goal: f32) -> f32 {
    (meter / goal).clamp(0.0, 1.0)
}

/// Where a player's throwing hand is, before the engine says.
pub fn hand_at(spot: Vec3, right: bool) -> Vec3 {
    spot + Vec3::new(if right { 0.35 } else { -0.35 }, 2.0, 0.1)
}

/// An autoplay painter.
#[derive(Clone, Debug)]
pub struct Bot {
    seed: u32,
    n: u32,
    next: f32,
    /// Its turn now and where it's turning to (-1 .. 1).
    pub turn: f32,
    want: f32,
    /// Throws left at this direction.
    stay: u32,
}

/// How fast a bot turns (turn units a second: a child turns round in
/// about half a second).
const TURN_RATE: f32 = 2.2;

impl Bot {
    pub fn new(seed: u32) -> Bot {
        Bot {
            seed,
            n: 0,
            next: 0.8 + hash(seed) * 0.8,
            turn: 0.0,
            want: 0.0,
            stay: 0,
        }
    }

    fn h(&self, k: u32) -> f32 {
        hash(self.seed.wrapping_mul(7919).wrapping_add(self.n * 31 + k))
    }

    /// One frame at `clock` (seconds into the round): it turns, and makes
    /// a move now and then. `spot`: where it stands.
    pub fn step(&mut self, clock: f32, dt: f32, spot: Vec3, world: &PaintWorld) -> Option<Move> {
        if self.stay == 0 {
            self.n += 1;
            self.stay = 1 + (self.h(1) * 3.0) as u32;
            // Mostly towards some grey it can see, sometimes anywhere.
            let greys: Vec<Vec3> = world
                .greys
                .grey_blocks()
                .map(|b| b.1)
                .filter(|c| (c.z - spot.z) < -3.0)
                .collect();
            let yaw = if !greys.is_empty() && self.h(2) < 0.65 {
                let c = greys[((self.h(3) * greys.len() as f32) as usize).min(greys.len() - 1)];
                (c.x - spot.x).atan2(-(c.z - spot.z))
            } else {
                (self.h(4) - 0.5) * 2.0
            };
            self.want = (yaw / YAW_PER_TURN).clamp(-1.0, 1.0);
        }
        let d = self.want - self.turn;
        self.turn += d.clamp(-TURN_RATE * dt, TURN_RATE * dt);
        if clock < self.next || (self.want - self.turn).abs() > 0.08 {
            return None;
        }
        self.n += 1;
        self.stay -= 1;
        self.next = clock + 1.6 + 1.4 * self.h(5);
        if self.n % 6 == 5 {
            Some(Move::Push)
        } else {
            Some(Move::Throw {
                power: 0.35 + 0.6 * self.h(6),
                right: self.h(7) < 0.75,
            })
        }
    }
}

/// A whole round without an engine: bots throwing and sending waves from
/// `spots`, the colour spreading, until the goal (Some(seconds)) or the
/// time is up (None).
pub fn simulate(
    world: &mut PaintWorld,
    fountain: Option<Vec3>,
    spots: &[Vec3],
    goal: f32,
    seed: u32,
) -> Option<f32> {
    let dt = 1.0 / 30.0;

    let mut bots: Vec<Bot> = (0..spots.len())
        .map(|k| Bot::new(seed * 13 + k as u32 * 101 + 1))
        .collect();
    let mut balloons: Vec<fx::Balloon> = Vec::new();
    let mut waves: Vec<fx::Wave> = Vec::new();
    let mut out = crate::paint::Stamps::default();
    let mut t = 0.0;
    let mut k = 0u32;
    while t < ROUND_SECS {
        let golden = t > ROUND_SECS - GOLDEN_SECS;
        for (slot, bot) in bots.iter_mut().enumerate() {
            let spot = spots[slot];
            let Some(m) = bot.step(t, dt, spot, world) else {
                continue;
            };
            k += 1;
            let yaw = (bot.turn * YAW_PER_TURN).clamp(-crate::aim::YAW_MAX, crate::aim::YAW_MAX);
            match m {
                Move::Throw { power, right } => {
                    let hand = hand_at(spot, right);
                    let shot = resolve(spot, hand, yaw, power, world);
                    balloons.push(fx::Balloon {
                        pos: hand,
                        vel: fx::launch(hand, shot.target),
                        slot,
                        age: 0.0,
                        seed: seed ^ k,
                        mega: golden,
                    });
                }
                Move::Push => waves.push(fx::Wave::new(
                    spot + Vec3::new(0.0, 0.0, -0.8),
                    yaw,
                    slot,
                    seed ^ k,
                )),
            }
        }
        let mut bursts = Vec::new();
        balloons.retain_mut(|b| match b.step(dt, &world.surfaces, fountain) {
            Some(hit) => {
                let n = match hit {
                    fx::Hit::Wall { surf, .. } => world.surfaces[surf].n,
                    _ => Vec3::Y,
                };
                bursts.push((
                    hit.at() + n * 0.02,
                    b.vel,
                    b.slot,
                    b.seed,
                    if b.mega { MEGA_RADIUS } else { SPLAT_RADIUS },
                ));
                false
            }
            None => true,
        });
        waves.retain_mut(|w| {
            let broke = w.step(dt, &world.surfaces, fountain);
            if w.travelled >= w.next_grow {
                w.next_grow += WAVE_GROW_EVERY;
                bursts.push((
                    w.pos + Vec3::Y * 0.05,
                    Vec3::new(0.0, -6.0, -3.0),
                    w.slot,
                    w.seed ^ w.next_grow as u32,
                    WAVE_GROW_R,
                ));
            }
            match broke {
                Some((at, n)) => {
                    bursts.push((at + n * 0.02, w.dir * 8.0, w.slot, w.seed, WAVE_BREAK_R));
                    false
                }
                None => true,
            }
        });
        for (at, vel, slot, s, r) in bursts {
            world.burst(
                &mut out,
                at,
                vel,
                dadtainment_sdk::Color::WHITE,
                slot as u8,
                s,
                r,
                t,
            );
        }
        world.step(&mut out, t, dt);
        out.paint.clear();
        out.restore.clear();
        if world.greys.meter() >= goal {
            return Some(t);
        }
        t += dt;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aim::tests::world;
    use crate::town::PLAYER_Z;

    /// Where the players stand (as the game places them).
    fn spots(n: usize) -> Vec<Vec3> {
        match n {
            1 => vec![Vec3::new(0.0, 0.0, PLAYER_Z)],
            _ => vec![
                Vec3::new(-1.05, 0.0, PLAYER_Z),
                Vec3::new(1.05, 0.0, PLAYER_Z),
            ],
        }
    }

    #[test]
    fn every_level_takes_two_to_three_minutes_for_one_or_two_painters() {
        let mut report = Vec::new();
        let mut means = Vec::new();
        for kind in Kind::ALL {
            let town = kind.build();
            let fountain = town.fountain.map(|f| f.0);
            for players in [1usize, 2] {
                let mut times = Vec::new();
                for seed in 1..=3u32 {
                    let mut w = world(kind);
                    // (A round that runs out of time counts as its full length.)
                    times.push(
                        simulate(&mut w, fountain, &spots(players), goal(kind, players), seed)
                            .unwrap_or(ROUND_SECS + 1.0),
                    );
                }
                let mean = times.iter().sum::<f32>() / times.len() as f32;
                report.push(format!(
                    "{:17} {players} player{}: {:5.1} s  (runs {:?})",
                    kind.name(),
                    if players == 1 { " " } else { "s" },
                    mean,
                    times.iter().map(|t| t.round() as u32).collect::<Vec<_>>()
                ));
                means.push((
                    kind.name(),
                    players,
                    mean,
                    times.iter().copied().fold(0.0, f32::max),
                ));
            }
        }
        println!("{}", report.join("\n"));
        for (name, players, mean, worst) in means {
            assert!(
                (105.0..=165.0).contains(&mean),
                "{name} with {players}: {mean:.0} s on average"
            );
            assert!(
                worst <= ROUND_SECS,
                "{name} with {players}: a round ran out of time"
            );
        }
    }

    #[test]
    fn a_bot_turns_before_it_throws_and_sometimes_sends_a_wave() {
        let w = world(Kind::Square);
        let mut bot = Bot::new(3);
        let spot = Vec3::new(0.0, 0.0, PLAYER_Z);
        let (mut throws, mut pushes, mut t) = (0, 0, 0.0);
        let mut turns = Vec::new();
        while t < 60.0 {
            match bot.step(t, 1.0 / 30.0, spot, &w) {
                Some(Move::Throw { power, .. }) => {
                    assert!((0.3..=1.0).contains(&power));
                    throws += 1;
                    turns.push(bot.turn);
                }
                Some(Move::Push) => pushes += 1,
                None => {}
            }
            t += 1.0 / 30.0;
        }
        // About one move every two and a half seconds.
        assert!(
            (18..=32).contains(&(throws + pushes)),
            "{throws} throws, {pushes} waves"
        );
        assert!(pushes >= 2);
        // It aims all over, not just straight.
        assert!(
            turns.iter().any(|t| *t < -0.3) && turns.iter().any(|t| *t > 0.3),
            "{turns:?}"
        );
    }
}
