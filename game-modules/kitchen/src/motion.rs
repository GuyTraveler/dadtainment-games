//! The cooks' moves, from their hands: a chop (a hand swung down), a flick
//! (a hand flicked up: flipping with the spatula), stirring (hands moving
//! round), and where each hand is (for carrying things).
//!
//! Speeds are measured in the player's own shoulder widths per second, so a
//! small child far from the camera chops as easily as a grown-up close to
//! it. Each move has a short rest after it, so one swing is one chop.

use dadtainment_sdk::{Ctx, Vec2, landmark};

/// Kitchen Crew is for one or two cooks (a station each).
pub const MAX_PLAYERS: usize = 2;

/// A swing this fast (shoulder widths per second) counts.
const SWING: f32 = 4.0;
/// A flick up (the spatula's flip) this fast counts: gentler than a chop,
/// so a small upward toss from a child is enough (holding the blade under
/// the pancake flips it too).
const FLICK: f32 = 2.2;
/// Rest after a move before the next counts.
const REST_SECS: f32 = 0.32;
/// Hands moving slower than this aren't stirring.
const STIR_MIN: f32 = 1.2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Move {
    Chop,
}

#[derive(Clone, Copy, Default)]
struct Hand {
    pos: Option<Vec2>,
    vel: Vec2,
}

#[derive(Clone, Copy, Default)]
struct Mover {
    hands: [Hand; 2],
    /// Shoulder width (world units).
    scale: f32,
    rest: f32,
    flick_rest: f32,
    /// Hand travel this frame (shoulder widths), while stirring speed.
    stir: f32,
    /// Autoplay: seconds to the bot's next move.
    bot: f32,
}

#[derive(Default)]
pub struct Motion {
    movers: [Mover; MAX_PLAYERS],
    seed: u32,
}

impl Motion {
    /// Reads everyone's hands (once a frame).
    pub fn track(&mut self, ctx: &Ctx) {
        let dt = ctx.dt().max(1e-3);
        for slot in 0..MAX_PLAYERS {
            let m = &mut self.movers[slot];
            m.rest = (m.rest - dt).max(0.0);
            m.flick_rest = (m.flick_rest - dt).max(0.0);
            m.bot -= dt;
            m.stir = 0.0;
            let Some(body) = ctx.player(slot) else {
                m.hands = [Hand::default(); 2];
                continue;
            };
            if let (Some(l), Some(r)) = (
                body.joint(landmark::LEFT_SHOULDER),
                body.joint(landmark::RIGHT_SHOULDER),
            ) {
                let w = l.distance(r).clamp(60.0, 420.0);
                m.scale = if m.scale == 0.0 {
                    w
                } else {
                    m.scale + (w - m.scale) * 0.1
                };
            } else if m.scale == 0.0 {
                m.scale = 170.0;
            }
            let scale = m.scale;
            for (k, joint) in [landmark::LEFT_WRIST, landmark::RIGHT_WRIST]
                .into_iter()
                .enumerate()
            {
                let h = &mut m.hands[k];
                match (body.joint(joint), h.pos) {
                    (Some(p), Some(prev)) => {
                        let raw = (p - prev) / dt;
                        h.vel = h.vel * 0.45 + raw * 0.55;
                        h.pos = Some(p);
                        let speed = h.vel.length() / scale;
                        if speed > STIR_MIN {
                            m.stir += speed * dt;
                        }
                    }
                    (p, _) => {
                        h.pos = p;
                        h.vel = Vec2::ZERO;
                    }
                }
            }
        }
    }

    fn rand(&mut self) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Whether `slot` just made `mv` (bots in autoplay make it every so
    /// often). Call only while the move is wanted: a move made counts once.
    pub fn did(&mut self, ctx: &Ctx, slot: usize, mv: Move) -> bool {
        if ctx.autoplay() {
            if self.movers[slot].bot <= 0.0 {
                let wait = 0.5 + 0.4 * self.rand();
                self.movers[slot].bot = wait;
                return true;
            }
            return false;
        }
        let m = &mut self.movers[slot];
        if m.rest > 0.0 {
            return false;
        }
        let th = SWING * m.scale;
        let hit = m.hands.iter().any(|h| {
            let v = h.vel;
            h.pos.is_some()
                && match mv {
                    Move::Chop => v.y < -th && v.y.abs() > v.x.abs(),
                }
        });
        if hit {
            m.rest = REST_SECS;
        }
        hit
    }

    /// Whether hand `hand` of `slot` just flicked up (the bots too: their
    /// simulated hands really flick).
    pub fn flicked(&mut self, slot: usize, hand: usize) -> bool {
        let m = &mut self.movers[slot];
        let h = m.hands[hand];
        if m.flick_rest > 0.0 || h.pos.is_none() {
            return false;
        }
        let hit = h.vel.y > FLICK * m.scale && h.vel.y > h.vel.x.abs() * 0.8;
        if hit {
            m.flick_rest = REST_SECS;
        }
        hit
    }

    /// How much `slot` stirred this frame (shoulder widths of hand travel;
    /// bots stir steadily).
    pub fn stirred(&self, ctx: &Ctx, slot: usize) -> f32 {
        if ctx.autoplay() {
            return if ctx.player(slot).is_some() {
                3.0 * ctx.dt()
            } else {
                0.0
            };
        }
        self.movers[slot].stir
    }

    /// Where hand `hand` (0 left, 1 right) of `slot` is, if seen.
    pub fn hand(&self, slot: usize, hand: usize) -> Option<Vec2> {
        self.movers[slot].hands[hand].pos
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flick_counts_once() {
        let mut m = Motion::default();
        m.movers[0].scale = 170.0;
        m.movers[0].hands[1] = Hand {
            pos: Some(Vec2::ZERO),
            vel: Vec2::new(0.0, 900.0),
        };
        assert!(m.flicked(0, 1));
        assert!(!m.flicked(0, 1), "rests after a flick");
        m.movers[0].flick_rest = 0.0;
        m.movers[0].hands[1].vel = Vec2::new(0.0, 200.0);
        assert!(!m.flicked(0, 1), "a slow lift isn't a flick");
    }
}
