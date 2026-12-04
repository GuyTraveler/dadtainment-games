//! Which hand holds a table-tennis paddle, kept steady on a phone camera.
//!
//! 2026-11-09: the paddle jumped from hand to hand during play instead of
//! staying in one hand. It used to go to
//! whichever hand was nearer the ball. Now:
//!
//! - **The hands are followed by where they are, not by their labels.**
//!   MoveNet now and then puts the left wrist's label on the right wrist
//!   (and back) for a frame or two. Each frame the two wrists seen are
//!   matched to the two hands by which way round is nearer where the hands
//!   were going; the labels are believed again only when that isn't clear
//!   or the hands haven't been seen for a moment.
//! - **The paddle hand is chosen once**: the first hand to swing (at the
//!   match's start, or a new player's), until then a right-hander's guess.
//! - **It stays there**: it moves to the other hand only when that hand is
//!   clearly being used, swing after swing, for a few seconds while the
//!   paddle hand is idle. Jitter, a swapped label or one swing with the
//!   other hand never moves it.
//!
//! Speeds are in torso lengths a second over a fifth of a second, so a
//! child far away and a grown-up near read alike and a frame's jitter
//! (0.02 to 0.07 of a torso on the phone) reads as about 1 at most.

use std::collections::VecDeque;

use dadtainment_sdk::{Body, Vec2, landmark as lm};

/// Hand speeds are measured over this long (s).
const SPEED_WINDOW: f32 = 0.2;
/// A hand moving at least this fast is swinging (torso lengths a second).
pub const SWINGING: f32 = 2.5;
/// The first swing (choosing the hand) is kept up this long (s).
const FIRST_SWING: f32 = 0.1;
/// Under this it's idle (a still hand's jitter on the phone reads up to
/// about 1).
const IDLE: f32 = 1.3;
/// The other hand swinging while the paddle hand idles, this long in all
/// (s), moves the paddle to it: a few swings over several seconds...
const SWITCH_AFTER: f32 = 2.0;
/// ...as that evidence fades this fast while neither says anything (1/s),
/// and is gone at once when the paddle hand swings.
const FADE: f32 = 0.05;
/// The other way round has to be this much nearer (torso lengths, both
/// hands' distances together) to believe the labels swapped.
const SWAP_MARGIN: f32 = 0.3;
/// A swap lasts this long at most (s): MoveNet's last a frame or three.
const MAX_SWAP: f32 = 0.15;
/// A hand not seen this long (s) is placed by its label again.
const STALE: f32 = 0.4;
/// A typical torso on the phone (world units), before one is seen.
const TORSO: f32 = 190.0;

#[derive(Clone, Debug)]
pub struct Grip {
    /// The wrists' labels are on the other hands now (MoveNet's left wrist
    /// is the player's right hand, and the other way round).
    swapped: bool,
    swapped_at: f32,
    /// Each hand (0 their left, 1 their right): where it's been lately
    /// (time, screen).
    tracks: [VecDeque<(f32, Vec2)>; 2],
    /// The paddle's hand (0 left, 1 right).
    pub hand: usize,
    /// Chosen by a swing (until then the guess).
    chosen: bool,
    /// The other hand's case for the paddle (s).
    evidence: f32,
    /// How long each hand has been swinging, unbroken (s).
    swinging_for: [f32; 2],
    /// The player's torso (world units), smoothed.
    pub torso: f32,
}

impl Default for Grip {
    fn default() -> Self {
        Grip {
            swapped: false,
            swapped_at: 0.0,
            tracks: [VecDeque::new(), VecDeque::new()],
            hand: 1,
            chosen: false,
            evidence: 0.0,
            swinging_for: [0.0; 2],
            torso: TORSO,
        }
    }
}

impl Grip {
    /// Forget the player (someone else is on this side now).
    pub fn reset(&mut self) {
        *self = Grip::default();
    }

    /// A new match: the paddle goes to the hand that swings first (it stays
    /// where it is until then).
    pub fn reopen(&mut self) {
        self.chosen = false;
        self.evidence = 0.0;
    }

    #[cfg(test)]
    pub fn chosen(&self) -> bool {
        self.chosen
    }

    /// Which wrist label each hand has now: `[their left's, their right's]`
    /// as indices 0 (the LEFT_ labels) or 1 (the RIGHT_ ones).
    pub fn labels(&self) -> [usize; 2] {
        if self.swapped { [1, 0] } else { [0, 1] }
    }

    /// Where hand `k` (0 left, 1 right) was last seen, and when.
    #[cfg(test)]
    pub fn last(&self, k: usize) -> Option<(f32, Vec2)> {
        self.tracks[k].back().copied()
    }

    /// Hand `k`'s speed (torso lengths a second over the last fifth of a
    /// second; 0 until it has been seen that long).
    pub fn speed(&self, k: usize) -> f32 {
        let tr = &self.tracks[k];
        let Some(&(t1, _)) = tr.back() else {
            return 0.0;
        };
        let Some(first) = tr.iter().position(|(t, _)| t1 - t <= SPEED_WINDOW + 1e-4) else {
            return 0.0;
        };
        let n = tr.len();
        if t1 - tr[first].0 < SPEED_WINDOW * 0.6 || n - first < 4 {
            return 0.0;
        }
        // The slowest of the window's ends a frame either way: one stray
        // sample (a swap missed) at either end doesn't make a swing.
        let mut slowest = f32::MAX;
        for a in [first, first + 1] {
            for b in [n - 2, n - 1] {
                let ((ta, pa), (tb, pb)) = (tr[a], tr[b]);
                slowest = slowest.min(pb.distance(pa) / (tb - ta).max(1e-3));
            }
        }
        slowest / self.torso
    }

    /// Where hand `k` may be at `t`: where it was last, and that carried on
    /// at its recent velocity a short way (a swing turning round is
    /// nearer the first); None if it's not been seen lately.
    fn predict(&self, k: usize, t: f32) -> Option<[Vec2; 2]> {
        let tr = &self.tracks[k];
        let &(t1, p1) = tr.back()?;
        if t - t1 > STALE {
            return None;
        }
        let v = tr
            .iter()
            .find(|(s, _)| t1 - s <= 0.1 + 1e-4)
            .filter(|(s, _)| t1 - s > 0.02)
            .map_or(Vec2::ZERO, |&(s, p)| (p1 - p) / (t1 - s));
        Some([p1, p1 + v * (t - t1).min(0.1)])
    }

    /// A new pose at time `t` (`dt` after the last): follows both hands,
    /// then chooses or keeps the paddle's hand. Returns the labels each
    /// hand has now (see [`Grip::labels`]).
    pub fn update(&mut self, body: &Body, t: f32, dt: f32) -> [usize; 2] {
        if let (Some(ls), Some(rs), Some(lh), Some(rh)) = (
            body.joint(lm::LEFT_SHOULDER),
            body.joint(lm::RIGHT_SHOULDER),
            body.joint(lm::LEFT_HIP),
            body.joint(lm::RIGHT_HIP),
        ) {
            let torso = ((ls + rs) * 0.5).distance((lh + rh) * 0.5).max(40.0);
            self.torso += (torso - self.torso) * (dt * 3.0).min(1.0);
        }
        let w = [body.joint(lm::LEFT_WRIST), body.joint(lm::RIGHT_WRIST)];
        self.match_hands(w, t);
        let labels = self.labels();
        for k in 0..2 {
            if let Some(p) = w[labels[k]] {
                let tr = &mut self.tracks[k];
                tr.push_back((t, p));
                while tr.front().is_some_and(|(s, _)| t - s > 0.5) {
                    tr.pop_front();
                }
            }
        }
        self.choose(t, dt);
        labels
    }

    /// Which wrist is which hand this frame.
    fn match_hands(&mut self, w: [Option<Vec2>; 2], t: f32) {
        // A swap held too long was ours, not MoveNet's (the hands passing
        // close, a frame's swap missed, and the hands followed the wrong
        // way since): the labels are right, the tracks were crossed.
        if self.swapped && t - self.swapped_at >= MAX_SWAP {
            self.swapped = false;
            self.tracks.swap(0, 1);
        }
        let p = [self.predict(0, t), self.predict(1, t)];
        let margin = SWAP_MARGIN * self.torso;
        // How far a wrist is from where hand k may be.
        let off =
            |q: Vec2, k: usize| p[k].map_or(f32::MAX, |c| q.distance(c[0]).min(q.distance(c[1])));
        match w {
            // Both wrists, both hands going somewhere: whichever way round
            // is clearly nearer.
            [Some(a), Some(b)] if p[0].is_some() && p[1].is_some() => {
                // As labelled (the left wrist the left hand), and the other
                // way round.
                let labelled = off(a, 0) + off(b, 1);
                let crossed = off(b, 0) + off(a, 1);
                let swap = if self.swapped {
                    // A swap is MoveNet's for a frame or two: back to the
                    // labels as soon as they're not clearly wrong.
                    labelled > crossed + margin * 0.5
                } else {
                    crossed + margin < labelled
                };
                if swap && !self.swapped {
                    self.swapped_at = t;
                }
                self.swapped = swap;
            }
            // One wrist: it's the hand it's clearly nearer (the other is
            // hidden for now).
            [Some(a), None] | [None, Some(a)] if p[0].is_some() && p[1].is_some() => {
                let label = if w[0].is_some() { 0 } else { 1 };
                let near = if off(a, 0) < off(a, 1) { 0 } else { 1 };
                let swap = near != label && (off(a, 0) - off(a, 1)).abs() > margin;
                if swap && !self.swapped {
                    self.swapped_at = t;
                }
                self.swapped = swap;
            }
            // Hands not seen lately: the labels are believed.
            _ if p[0].is_none() && p[1].is_none() => self.swapped = false,
            _ => {}
        }
    }

    /// The paddle's hand: chosen by the first swing, then kept unless the
    /// other hand is clearly the one playing.
    fn choose(&mut self, t: f32, dt: f32) {
        let s = [self.speed(0), self.speed(1)];
        for k in 0..2 {
            self.swinging_for[k] = if s[k] >= SWINGING {
                self.swinging_for[k] + dt
            } else {
                0.0
            };
        }
        if !self.chosen {
            // A swing, not a flicker: kept up a moment, the hands followed
            // steadily (no swap of the labels lately to muddle which).
            let f = self.swinging_for;
            let steady = !self.swapped && t - self.swapped_at > 2.0 * MAX_SWAP;
            if steady && f[0].max(f[1]) >= FIRST_SWING {
                self.hand = if f[0] > f[1] { 0 } else { 1 };
                self.chosen = true;
                self.evidence = 0.0;
            }
            return;
        }
        let (own, other) = (s[self.hand], s[1 - self.hand]);
        if own >= SWINGING {
            self.evidence = 0.0;
        } else if other >= SWINGING && own < IDLE {
            self.evidence += dt;
        } else {
            self.evidence = (self.evidence - FADE * dt).max(0.0);
        }
        if self.evidence >= SWITCH_AFTER {
            self.hand = 1 - self.hand;
            self.evidence = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{Noise, TORSO as T, body, person, swap_wrists};

    const DT: f32 = 1.0 / 30.0;

    /// A hand swinging like a forehand: back and through, across and up,
    /// about 1.5 a second, around `home` (screen).
    fn swinging(home: Vec2, t: f32, side: f32) -> Vec2 {
        let ph = (t * 1.5 * std::f32::consts::TAU).sin();
        home + Vec2::new(side * 0.7 * T * ph, 0.35 * T * ph)
    }

    /// A player standing at screen x 0: the right hand playing (`right`),
    /// or the left, the other hanging by their side; noisy, and MoveNet
    /// swapping the wrists' labels now and then (`swaps` a second, for a
    /// frame or three, sometimes the elbows too). Runs `secs` and returns
    /// the paddle hand each frame and how often the right hand's track
    /// was off the true right wrist by more than a third of a torso.
    fn play(
        grip: &mut Grip,
        from: f32,
        secs: f32,
        right_plays: impl Fn(f32) -> bool,
        swaps: f32,
        seed: u64,
    ) -> (Vec<usize>, usize) {
        play_counting(grip, from, secs, right_plays, swaps, seed, &mut 0)
    }

    /// `play`, counting the frames whose labels were swapped too.
    fn play_counting(
        grip: &mut Grip,
        from: f32,
        secs: f32,
        right_plays: impl Fn(f32) -> bool,
        swaps: f32,
        seed: u64,
        swapped: &mut usize,
    ) -> (Vec<usize>, usize) {
        let mut n = Noise(seed);
        let mut hands = Vec::new();
        let mut lost = 0;
        let mut swap_left = 0;
        let mut t = from;
        while t < from + secs {
            let r_home = Vec2::new(0.45 * T, 0.6 * T);
            let l_home = Vec2::new(-0.35 * T, -0.05 * T);
            let (l, r) = if right_plays(t) {
                (l_home, swinging(r_home, t, 1.0))
            } else {
                (
                    swinging(Vec2::new(-0.45 * T, 0.6 * T), t, -1.0),
                    Vec2::new(0.35 * T, -0.05 * T),
                )
            };
            let mut j = person(0.0, 0.0, [Some(l), Some(r)], Some(&mut n));
            let true_right = Vec2::new(j[lm::RIGHT_WRIST][0], j[lm::RIGHT_WRIST][1]);
            if swap_left == 0 && n.uniform() < swaps * DT {
                swap_left = 1 + (n.uniform() * 3.0) as u32;
            }
            if swap_left > 0 {
                swap_left -= 1;
                *swapped += 1;
                swap_wrists(&mut j, n.uniform() < 0.3);
            }
            grip.update(&body(j), t, DT);
            hands.push(grip.hand);
            if grip
                .last(1)
                .is_some_and(|(_, p)| p.distance(true_right) > T / 3.0)
            {
                lost += 1;
            }
            t += DT;
        }
        (hands, lost)
    }

    #[test]
    fn the_paddle_stays_in_the_hand_through_jitter_and_swapped_wrists() {
        for seed in [1, 2, 3, 4] {
            // A minute of right-handed play, the wrists' labels swapping
            // about twice a second (harsher than the phone), and about
            // once in five seconds. The forehand passes close by the other
            // hand at the end of each swing.
            for rate in [2.0, 0.2] {
                let mut g = Grip::default();
                let mut swapped = 0;
                let (hands, lost) =
                    play_counting(&mut g, 0.0, 60.0, |_| true, rate, seed, &mut swapped);
                let left = hands.iter().filter(|&&h| h != 1).count();
                println!(
                    "seed {seed}, {rate} swaps/s: {left} frames in the left hand; labels swapped in {swapped} frames, the right hand's track off in {lost}"
                );
                assert_eq!(left, 0, "seed {seed}: the paddle left the playing hand");
                assert!(
                    lost * 4 < swapped.max(4),
                    "seed {seed}: the swaps fooled the tracking {lost} times of {swapped}"
                );
            }
        }
    }

    #[test]
    fn the_first_swing_chooses_the_hand() {
        let mut g = Grip::default();
        let (hands, _) = play(&mut g, 0.0, 3.0, |_| false, 0.0, 7);
        assert!(g.chosen());
        assert_eq!(*hands.last().unwrap(), 0, "a left-hander's paddle");
    }

    #[test]
    fn a_deliberate_change_of_hand_moves_the_paddle_but_not_at_once() {
        let mut g = Grip::default();
        play(&mut g, 0.0, 10.0, |_| true, 1.0, 9);
        assert_eq!(g.hand, 1);
        // A couple of swings with the other hand: no change.
        let (hands, _) = play(&mut g, 10.0, 1.0, |_| false, 1.0, 10);
        assert!(hands.iter().all(|&h| h == 1), "moved on a swing or two");
        play(&mut g, 11.0, 3.0, |_| true, 1.0, 11);
        // Playing on with the other hand, the right one idle: it follows,
        // after a few seconds.
        let (hands, _) = play(&mut g, 14.0, 10.0, |_| false, 1.0, 12);
        let at = hands
            .iter()
            .position(|&h| h == 0)
            .expect("never moved to the hand playing");
        println!("moved after {:.1} s", at as f32 * DT);
        assert!(
            at as f32 * DT > 2.5,
            "moved after only {:.1} s",
            at as f32 * DT
        );
        assert!(hands[at..].iter().all(|&h| h == 0), "moved back");
    }

    #[test]
    fn a_still_player_never_moves_it() {
        let mut g = Grip::default();
        play(&mut g, 0.0, 5.0, |_| true, 0.0, 13);
        let mut n = Noise(14);
        let mut t = 5.0;
        // (A moment to come to rest.)
        for _ in 0..15 {
            let j = person(
                0.0,
                0.0,
                [
                    Some(Vec2::new(-0.35 * T, -0.05 * T)),
                    Some(Vec2::new(0.4 * T, 0.5 * T)),
                ],
                Some(&mut n),
            );
            g.update(&body(j), t, DT);
            t += DT;
        }
        while t < 65.0 {
            let mut j = person(
                0.0,
                0.0,
                [
                    Some(Vec2::new(-0.35 * T, -0.05 * T)),
                    Some(Vec2::new(0.4 * T, 0.5 * T)),
                ],
                Some(&mut n),
            );
            if n.uniform() < 0.05 {
                swap_wrists(&mut j, false);
            }
            g.update(&body(j), t, DT);
            assert_eq!(g.hand, 1, "at {t:.1} s");
            assert!(
                g.speed(0) < SWINGING && g.speed(1) < SWINGING,
                "jitter read as a swing: {} {}",
                g.speed(0),
                g.speed(1)
            );
            t += DT;
        }
    }
}
