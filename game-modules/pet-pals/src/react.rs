//! How each animal answers each kind of care, all the way through it.
//!
//! Two layers, both driven by the gesture as it's being done (its
//! strength, vigour, rate and beats from the SDK's reader):
//! - **Continuous** (care.rs sets them every frame): it leans into the
//!   brush and follows the hand; it dips its head with each pat and wags
//!   faster when the pats come faster; it closes its eyes as the strokes
//!   get steady; the kitten purrs; suds build, fur dries, food goes down.
//! - **Little reactions** (this file): every second or so of care, and
//!   when the care starts and ends, the animal does something of its own:
//!   a wiggle, a nuzzle, a slow blink, a happy spin, a giggly squirm, a
//!   foot thump... Each kind of care has its own few for each animal (a
//!   gentle set and a lively set: vigorous care gets the lively ones), and
//!   the same one never comes twice in a row.
//!
//! The finales per animal (its shake, binky, popcorning...) stay as they
//! were (pets3d's `Act::Special`).

use crate::gesture::Gesture;
use crate::pets3d::{Move, Species};
use crate::plans::Fx;

/// The kinds of care, as the animals feel them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Care {
    /// Brushing, combing, stroking.
    Groom,
    /// Pats.
    Pet,
    /// Shampoo, ear drops rubbed in.
    Bath,
    /// Warm water scooped over, hay, peas.
    Splash,
    Dry,
    /// Treats and food held out.
    Feed,
    /// The vet's tools held still.
    Check,
    /// A bandage wrapped round.
    Wrap,
    Fetch,
    Feather,
    Cuddle,
    Tickle,
    Rock,
}

impl Care {
    pub fn of(fx: Fx) -> Care {
        match fx {
            Fx::Brush | Fx::Comb | Fx::Stroke | Fx::Chip => Care::Groom,
            Fx::Pet | Fx::Weigh | Fx::Cloth => Care::Pet,
            Fx::Shampoo | Fx::Drops => Care::Bath,
            Fx::Rinse | Fx::Hay | Fx::Peas => Care::Splash,
            Fx::Towel => Care::Dry,
            Fx::Treat(_) => Care::Feed,
            Fx::Listen
            | Fx::Otoscope
            | Fx::Light
            | Fx::Thorn
            | Fx::Nails
            | Fx::Water
            | Fx::Bandana => Care::Check,
            Fx::Bandage => Care::Wrap,
            Fx::Fetch => Care::Fetch,
            Fx::Wand => Care::Feather,
            Fx::Cuddle => Care::Cuddle,
            Fx::Tickle => Care::Tickle,
            Fx::Rock => Care::Rock,
        }
    }

    /// Gentle care: its reactions are calm, its eyes close.
    pub fn soothing(self) -> bool {
        matches!(
            self,
            Care::Groom | Care::Pet | Care::Cuddle | Care::Check | Care::Rock | Care::Wrap
        )
    }
}

/// The animal's reactions to a care: (gentle, lively).
pub fn pool(care: Care, sp: Species) -> (&'static [Move], &'static [Move]) {
    use Move::*;
    use Species::*;
    match (care, sp) {
        (Care::Groom, Puppy) => (&[Flop, Nuzzle, Blink], &[Wiggle, Stretch, Lick]),
        (Care::Groom, Kitten) => (&[Blink, Flop, Nuzzle], &[Stretch, Peek, Roll]),
        (Care::Groom, Bunny) => (&[Flop, Blink, Nuzzle], &[Stretch, Peek, Nod]),
        (Care::Groom, GuineaPig) => (&[Flop, Blink, Nuzzle], &[Chirp, Wiggle, Peek]),
        (Care::Groom, Duckling) => (&[Fluff, Blink, Nuzzle], &[Nod, Chirp, Wiggle]),

        (Care::Pet, Puppy) => (&[Nuzzle, Flop, Lick], &[Wiggle, Bow, Spin]),
        (Care::Pet, Kitten) => (&[Nuzzle, Blink, Flop], &[Peek, Stretch, Roll]),
        (Care::Pet, Bunny) => (&[Nuzzle, Flop, Blink], &[Nod, Hop, Peek]),
        (Care::Pet, GuineaPig) => (&[Nuzzle, Blink, Flop], &[Chirp, Hop, Wiggle]),
        (Care::Pet, Duckling) => (&[Nuzzle, Fluff, Blink], &[Nod, Chirp, Hop]),

        (Care::Bath, Puppy) => (&[Blink, Peek, Lick], &[Sneeze, Wiggle, Shake]),
        (Care::Bath, Kitten) => (&[Blink, Peek, Flop], &[Sneeze, Peek, Stretch]),
        (Care::Bath, _) => (&[Blink, Peek, Nuzzle], &[Sneeze, Wiggle, Chirp]),

        (Care::Splash, Puppy) => (&[Peek, Blink, Lick], &[Shake, Wiggle, Spin]),
        (Care::Splash, GuineaPig) => (&[Peek, Nuzzle, Chirp], &[Hop, Chirp, Wiggle]),
        (Care::Splash, Duckling) => (&[Nod, Fluff, Peek], &[Shake, Chirp, Spin]),
        (Care::Splash, _) => (&[Peek, Blink, Nuzzle], &[Shake, Hop, Wiggle]),

        (Care::Dry, Puppy) => (&[Peek, Flop, Blink], &[Shake, Wiggle, Lick]),
        (Care::Dry, Duckling) => (&[Fluff, Peek, Blink], &[Shake, Fluff, Nod]),
        (Care::Dry, _) => (&[Fluff, Peek, Blink], &[Shake, Wiggle, Fluff]),

        (Care::Feed, Puppy) => (&[Lick, Nod, Blink], &[Wiggle, Lick, Hop]),
        (Care::Feed, Kitten) => (&[Lick, Blink, Nod], &[Peek, Lick, Stretch]),
        (Care::Feed, Bunny) => (&[Nod, Blink, Nuzzle], &[Hop, Nod, Peek]),
        (Care::Feed, GuineaPig) => (&[Nod, Blink, Chirp], &[Chirp, Hop, Wiggle]),
        (Care::Feed, Duckling) => (&[Nod, Blink, Fluff], &[Nod, Chirp, Wiggle]),

        (Care::Check, Puppy) => (&[Peek, Blink, Lick], &[Peek, Wiggle, Nuzzle]),
        (Care::Check, Kitten) => (&[Peek, Blink, Nuzzle], &[Peek, Blink, Stretch]),
        (Care::Check, _) => (&[Peek, Blink, Nuzzle], &[Peek, Nod, Fluff]),

        (Care::Wrap, _) => (&[Peek, Blink, Nuzzle], &[Peek, Nod, Lick]),

        (Care::Fetch, _) => (&[Wiggle, Bow, Hop], &[Spin, Bow, Wiggle]),

        (Care::Feather, Kitten) => (&[Peek, Swat, Wiggle], &[Swat, Wiggle, Peek]),
        (Care::Feather, _) => (&[Peek, Nod, Swat], &[Swat, Hop, Wiggle]),

        (Care::Cuddle, Puppy) => (&[Nuzzle, Flop, Lick], &[Lick, Wiggle, Nuzzle]),
        (Care::Cuddle, Kitten) => (&[Blink, Nuzzle, Flop], &[Nuzzle, Blink, Stretch]),
        (Care::Cuddle, Bunny) => (&[Flop, Nuzzle, Blink], &[Nuzzle, Nod, Flop]),
        (Care::Cuddle, GuineaPig) => (&[Nuzzle, Flop, Blink], &[Chirp, Nuzzle, Wiggle]),
        (Care::Cuddle, Duckling) => (&[Nuzzle, Fluff, Blink], &[Fluff, Chirp, Nuzzle]),

        (Care::Tickle, Puppy) => (&[Giggle, Thump, Roll], &[Roll, Giggle, Thump]),
        (Care::Tickle, Kitten) => (&[Giggle, Swat, Roll], &[Roll, Swat, Giggle]),
        (Care::Tickle, Bunny) => (&[Giggle, Thump, Flop], &[Thump, Giggle, Hop]),
        (Care::Tickle, GuineaPig) => (&[Giggle, Chirp, Wiggle], &[Hop, Giggle, Chirp]),
        (Care::Tickle, Duckling) => (&[Giggle, Fluff, Chirp], &[Giggle, Chirp, Nod]),

        (Care::Rock, _) => (&[Blink, Flop, Nuzzle], &[Flop, Blink, Nuzzle]),
    }
}

/// The reaction that ends a step (a little cheer of its own).
pub fn done(care: Care, sp: Species) -> &'static [Move] {
    use Move::*;
    match (care, sp) {
        (Care::Dry | Care::Splash, Species::Puppy | Species::Duckling) => &[Shake],
        (Care::Feed, _) => &[Lick, Hop, Wiggle],
        (Care::Tickle, _) => &[Giggle, Roll, Hop],
        (Care::Rock, _) => &[Flop],
        (Care::Cuddle, _) => &[Nuzzle, Flop, Wiggle],
        (_, Species::Duckling) => &[Chirp, Nod, Fluff],
        (_, Species::GuineaPig) => &[Chirp, Hop],
        (_, Species::Bunny) => &[Hop, Nod],
        (_, Species::Kitten) => &[Blink, Stretch, Peek],
        (_, Species::Puppy) => &[Wiggle, Spin, Bow],
    }
}

/// Picks the animal's next little reaction while a care goes on.
#[derive(Clone, Debug)]
pub struct Director {
    seed: u32,
    last: Option<Move>,
    /// Care time until the next reaction (s).
    next: f32,
    /// Beats counted towards a beat-led reaction (tickles, the feather).
    beats: u32,
    was_active: bool,
}

impl Director {
    pub fn new(seed: u32) -> Director {
        Director {
            seed: seed.wrapping_mul(2_654_435_761).max(1),
            last: None,
            next: 0.6,
            beats: 0,
            was_active: false,
        }
    }

    fn rand(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }

    /// One of `from`, not the last one played.
    pub fn pick(&mut self, from: &[Move]) -> Move {
        let fresh: Vec<Move> = from
            .iter()
            .copied()
            .filter(|m| Some(*m) != self.last)
            .collect();
        let from = if fresh.is_empty() { from } else { &fresh };
        let m = from[((self.rand() * from.len() as f32) as usize).min(from.len() - 1)];
        self.last = Some(m);
        m
    }

    /// A new step: the cadence starts afresh (the last reaction is still
    /// remembered, so it isn't repeated across steps either).
    pub fn reset(&mut self) {
        self.next = 0.5 + 0.4 * self.rand();
        self.beats = 0;
        self.was_active = false;
    }

    /// One frame of care. `active`: the step's gesture is going on;
    /// `vigor` (1 typical) and `beat` from the reader. Returns a reaction
    /// to play now, if it's time.
    pub fn update(
        &mut self,
        dt: f32,
        care: Care,
        sp: Species,
        gesture: Gesture,
        active: bool,
        vigor: f32,
        beat: bool,
    ) -> Option<Move> {
        let started = active && !self.was_active;
        self.was_active = active;
        if !active {
            return None;
        }
        let (gentle, lively) = pool(care, sp);
        // The moment a care starts, the animal notices at once (a nuzzle
        // into the hand, a curious peek).
        if started {
            self.next = 0.9 + 0.5 * self.rand();
            return Some(self.pick(gentle));
        }
        // Tickles and the feather answer the rhythm itself: every few
        // flutters, a squirm or a swat.
        if matches!(gesture, Gesture::Tickle | Gesture::Wiggle) {
            if beat {
                self.beats += 1;
            }
            let every = if vigor > 1.2 { 3 } else { 4 };
            if self.beats >= every {
                self.beats = 0;
                return Some(self.pick(if vigor > 1.0 { lively } else { gentle }));
            }
            return None;
        }
        // Otherwise every second or so of care (sooner when it's lively).
        self.next -= dt * (0.7 + 0.5 * vigor.clamp(0.0, 2.0));
        if self.next <= 0.0 {
            self.next = 1.0 + 0.7 * self.rand();
            let lively_now = vigor > 1.15 || (vigor > 0.8 && self.rand() < 0.4);
            return Some(self.pick(if lively_now && !care.soothing() || vigor > 1.4 {
                lively
            } else {
                gentle
            }));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Care; 13] = [
        Care::Groom,
        Care::Pet,
        Care::Bath,
        Care::Splash,
        Care::Dry,
        Care::Feed,
        Care::Check,
        Care::Wrap,
        Care::Fetch,
        Care::Feather,
        Care::Cuddle,
        Care::Tickle,
        Care::Rock,
    ];

    #[test]
    fn several_reactions_for_every_care_and_animal() {
        for care in ALL {
            for sp in Species::ALL {
                let (g, l) = pool(care, sp);
                let mut all: Vec<Move> = g.iter().chain(l.iter()).copied().collect();
                all.sort_by_key(|m| *m as u8);
                all.dedup();
                assert!(all.len() >= 3, "{care:?} {sp:?}: {all:?}");
            }
        }
    }

    #[test]
    fn reactions_never_repeat_back_to_back() {
        for care in ALL {
            for sp in Species::ALL {
                let mut d = Director::new(7 + care as u32 + sp as u32 * 31);
                let mut last = None;
                let mut seen = Vec::new();
                for i in 0..2000 {
                    let beat = i % 6 == 0;
                    if let Some(m) = d.update(
                        1.0 / 60.0,
                        care,
                        sp,
                        Gesture::Pat,
                        i % 900 > 10,
                        0.6 + (i % 400) as f32 / 300.0,
                        beat,
                    ) {
                        assert_ne!(Some(m), last, "{care:?} {sp:?} repeated {m:?}");
                        last = Some(m);
                        seen.push(m);
                    }
                }
                assert!(
                    seen.len() >= 10,
                    "{care:?} {sp:?}: only {} reactions in 33 s",
                    seen.len()
                );
            }
        }
    }

    #[test]
    fn the_animals_answer_at_once_and_about_every_second() {
        let mut d = Director::new(3);
        // The first frame of a pat: a reaction straight away.
        assert!(
            d.update(
                1.0 / 60.0,
                Care::Pet,
                Species::Puppy,
                Gesture::Pat,
                true,
                1.0,
                false
            )
            .is_some()
        );
        let mut n = 0;
        for _ in 0..(60 * 6) {
            n += d
                .update(
                    1.0 / 60.0,
                    Care::Pet,
                    Species::Puppy,
                    Gesture::Pat,
                    true,
                    1.0,
                    false,
                )
                .is_some() as u32;
        }
        assert!((3..=7).contains(&n), "{n} reactions in 6 s");
    }
}
