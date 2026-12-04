//! The dyno (the set piece): from a rest ledge the next holds are out of
//! reach, so the climber leaps for them. The player squats down low (the
//! load) and springs up with both arms high (the leap); feet stay on the
//! floor, and no prompt ever says "jump". Pure, tested with the bot's body
//! and the SDK's idle corpus.
//!
//! In the player's torso lengths (TL), from the shoulders' middle:
//! - **standing height**: the shoulders' height when standing, learnt (it
//!   follows up quickly and down only slowly, so a squat doesn't drag it);
//! - **loaded**: the shoulders [`LOAD`] TL or more under it for
//!   [`LOAD_HOLD`] s (a small child's easy squat is about 0.3);
//! - **the leap**: within [`SPRING`] s of the load (long: a squat once
//!   reached stays counted while the player gets ready), risen again (under
//!   [`RISEN`] TL down) with both wrists [`ARMS`] TL or more over the
//!   shoulders.
//!
//! Positive only: after a while ([`ASSIST`] s) both arms up alone is
//! enough, and later still the game makes the leap itself.

use dadtainment_sdk::{Body, landmark as lm};

pub const LOAD: f32 = 0.22;
pub const LOAD_HOLD: f32 = 0.25;
pub const SPRING: f32 = 4.0;
pub const RISEN: f32 = 0.12;
pub const ARMS: f32 = 0.3;
pub const ASSIST: f32 = 9.0;

#[derive(Clone, Debug, Default)]
pub struct DynoReader {
    stand: Option<f32>,
    /// The legs' standing length (hips over ankles, TL).
    leg: Option<f32>,
    low_for: f32,
    loaded_at: Option<f32>,
    t: f32,
    /// How deep the squat is now (0..1 of a full load), for the cue.
    pub depth: f32,
}

impl DynoReader {
    pub fn new() -> DynoReader {
        DynoReader::default()
    }

    /// The squat is reached and still counted (the spring's cue stays up
    /// while the player rises for it).
    pub fn loaded(&self) -> bool {
        self.loaded_at.is_some_and(|t| self.t - t <= SPRING)
    }

    /// A frame; true when the leap fires. `waited`: seconds the cue has
    /// been up (the assist).
    pub fn read(&mut self, b: Option<&Body>, dt: f32, waited: f32) -> bool {
        self.t += dt;
        let Some(b) = b else { return false };
        let j = |i: usize| b.joint(i);
        let (Some(ls), Some(rs)) = (j(lm::LEFT_SHOULDER), j(lm::RIGHT_SHOULDER)) else {
            return false;
        };
        let sh = (ls + rs) * 0.5;
        // The torso (or, hips out of view, the shoulders' width).
        let tl = match (j(lm::LEFT_HIP), j(lm::RIGHT_HIP)) {
            (Some(lh), Some(rh)) => sh.distance((lh + rh) * 0.5),
            _ => ls.distance(rs) * 1.4,
        }
        .max(1.0);
        let y = sh.y / tl;
        // (Standing height learnt only with the arms down: raised arms lift
        // the shoulders, and their coming down isn't a squat.)
        let arms_low = [lm::LEFT_WRIST, lm::RIGHT_WRIST]
            .iter()
            .all(|&w| j(w).is_none_or(|w| w.y < sh.y));
        let stand = match self.stand {
            None => y,
            Some(s) if y > s && arms_low => s + (y - s) * (1.0 - (-dt / 0.3).exp()),
            Some(s) if y > s => s,
            Some(s) => s + (y - s) * (1.0 - (-dt / 12.0).exp()),
        };
        self.stand = Some(stand);
        let down = stand - y;
        self.depth = (down / LOAD).clamp(0.0, 1.0);
        // A real squat bends the knees: the hips come down toward the
        // ankles too (when the legs are seen); a dip of the shoulders alone
        // (a shrug, a lean, arms coming down) is not one.
        let legs = match (
            j(lm::LEFT_HIP),
            j(lm::RIGHT_HIP),
            j(lm::LEFT_ANKLE),
            j(lm::RIGHT_ANKLE),
        ) {
            (Some(a), Some(b), Some(c), Some(d)) => Some(((a.y + b.y) - (c.y + d.y)) * 0.5 / tl),
            _ => None,
        };
        let bent = match legs {
            Some(l) => {
                let s = self.leg.map_or(l, |s: f32| {
                    if l > s {
                        s + (l - s) * (1.0 - (-dt / 0.3).exp())
                    } else {
                        s + (l - s) * (1.0 - (-dt / 12.0).exp())
                    }
                });
                self.leg = Some(s);
                s - l >= LOAD * 0.6
            }
            None => true,
        };
        if down >= LOAD && arms_low && bent {
            self.low_for += dt;
            if self.low_for >= LOAD_HOLD {
                self.loaded_at = Some(self.t);
            }
        } else {
            self.low_for = 0.0;
        }
        let arms = [lm::LEFT_WRIST, lm::RIGHT_WRIST]
            .iter()
            .all(|&w| j(w).is_some_and(|w| (w.y - sh.y) / tl >= ARMS));
        let sprung = self.loaded_at.is_some_and(|t| self.t - t <= SPRING) && down < RISEN && arms;
        if sprung || (waited > ASSIST && arms && down < RISEN) {
            self.loaded_at = None;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bot::{ClimbBot, Want, Who};
    use dadtainment_sdk::gestures::synth::{Act, Condition, Idle, Light, Performer, Size, Spot};

    /// The bot squats and springs with both arms up: the leap fires, for
    /// a small child, a child and a grown-up, within a few seconds.
    #[test]
    fn a_squat_and_spring_is_a_leap_for_every_size() {
        for who in [Who::SmallChild, Who::Child, Who::Adult] {
            let mut bot = ClimbBot::new(who, 4, 1.0);
            let mut r = DynoReader::new();
            let (mut t, dt) = (0.0f32, 1.0 / 30.0);
            // Standing a moment, then the dyno.
            let mut fired = None;
            while t < 8.0 && fired.is_none() {
                bot.drive(if t < 1.0 { Want::Rest } else { Want::Dyno }, dt);
                if r.read(Some(&bot.body(0)), dt, t - 1.0) {
                    fired = Some(t);
                }
                t += dt;
            }
            eprintln!("{who:?}: the leap at {fired:?} s");
            assert!(
                fired.is_some_and(|f| f > 1.0 && f < 5.0),
                "{who:?}: no leap"
            );
        }
    }

    /// Standing about, a squat alone, both arms up alone: never a leap
    /// (until the assist allows arms up alone).
    #[test]
    fn standing_about_or_half_the_move_is_never_a_leap() {
        let mut takes = 0;
        for size in Size::ALL {
            for light in [Light::Bright, Light::Dim] {
                let mut acts: Vec<Act> = Idle::ALL
                    .iter()
                    .filter(|&&i| i != Idle::WalkIn)
                    .map(|&i| Act::Idle(i))
                    .collect();
                acts.push(Act::Gesture(dadtainment_sdk::gestures::Gesture::Squat));
                acts.push(Act::Gesture(dadtainment_sdk::gestures::Gesture::ArmsUp));
                for (n, act) in acts.into_iter().enumerate() {
                    let cond = Condition {
                        size,
                        near: false,
                        spot: Spot::Centre,
                        jitter: 2.0,
                        light,
                        tempo: 1.0,
                        distortion: -0.07,
                    };
                    let mut p = Performer::new(cond, act, 30 + n as u64);
                    let mut r = DynoReader::new();
                    let (mut t, dt) = (0.0, 1.0 / 60.0);
                    while t < p.length().max(6.0) {
                        assert!(
                            !r.read(p.pose(t).as_ref(), dt, 0.0),
                            "{} {act:?}: a leap",
                            cond.label()
                        );
                        t += dt;
                    }
                    takes += 1;
                }
            }
        }
        eprintln!("{takes} takes, no leap");
    }
}
