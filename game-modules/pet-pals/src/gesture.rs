//! The care moves, read by the SDK's shared gesture library
//! (dadtainment_sdk::gestures, docs/GESTURES.md in the DadTainment
//! checkout): each kind of care is the motion it is in real life.
//!
//! | care                         | gesture  | the motion                                  |
//! |------------------------------|----------|---------------------------------------------|
//! | brushing, combing, scanning  | Stroke   | a hand sweeping along, again and again      |
//! | petting, calming, dabbing    | Pat      | a hand bobbing gently down and up           |
//! | shampoo, ear rub             | Scrub    | small quick circles                         |
//! | wrapping a bandage           | Stir     | big circles, round and round                |
//! | drying                       | Towel    | both hands rubbing side to side together    |
//! | feeding, treats, vet tools   | Offer    | a hand held out to the animal, still        |
//! | rinsing, hay, peas           | Scoop    | both hands low, lifted up                   |
//! | fetch                        | Throw    | overhand, from beside the head              |
//! | the feather wand             | Wiggle   | a raised hand shaking                       |
//! | a cuddle                     | Hug      | arms open, then closed round the chest      |
//! | tickles                      | Tickle   | hands fluttering low                        |
//! | rocking to sleep             | Rock     | arms cradled, swaying                       |
//!
//! The library reads every player in their own torso lengths from their
//! shoulders (y up, mirrored like a mirror), learns their size and their
//! camera's jitter as they play, and gives each gesture a strength, a
//! moment it starts, and for rhythms their rate and beats: the animals
//! answer all of it as it happens (care.rs, react.rs).

use dadtainment_sdk::Vec2;
pub use dadtainment_sdk::gestures::{Gesture, Reading, Recognizer, Signal};

/// The care moves' working height: between the hips and the shoulders
/// (torso lengths from the shoulders).
pub const WORK_TOP: f32 = 0.1;
pub const WORK_BOTTOM: f32 = -0.85;

/// The gestures Pet Pals asks for (the tests check each is read, and
/// pictured).
#[cfg(test)]
pub const CARE: [Gesture; 12] = [
    Gesture::Stroke,
    Gesture::Pat,
    Gesture::Scrub,
    Gesture::Stir,
    Gesture::Towel,
    Gesture::Offer,
    Gesture::Scoop,
    Gesture::Throw,
    Gesture::Wiggle,
    Gesture::Hug,
    Gesture::Tickle,
    Gesture::Rock,
];

/// A move played naturally at `t` s, acting about `at` (torso lengths
/// from the shoulders), with the right hand unless `at` is to the left:
/// both wrists, as the camera sees them. The bots (desktop autoplay) play
/// these and the pictures show them.
pub fn demo(g: Gesture, t: f32, at: Vec2) -> [Vec2; 2] {
    let hand = if at.x < -0.05 { 0 } else { 1 };
    dadtainment_sdk::gestures::synth::wrists(g, t, at, hand)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use dadtainment_sdk::gestures::synth::{Act, Condition, Idle, Light, Performer, Size, Spot};

    /// Plays `g` (or standing still) as the phone would see it, read only
    /// for `listen`: the first time (s after the motion starts) one of
    /// them fired, and the share of the gesture's frames it was active.
    pub fn play(
        cond: Condition,
        g: Option<Gesture>,
        listen: &[Gesture],
        seed: u64,
    ) -> (Option<f32>, f32) {
        let act = g.map_or(Act::Idle(Idle::Still), Act::Gesture);
        let mut p = Performer::new(cond, act, seed);
        let mut r = Recognizer::new();
        r.listen(listen);
        let dt = 1.0 / 60.0;
        let mut t = 0.0;
        let (mut on, mut n, mut first) = (0u32, 0u32, None);
        while t < p.length() {
            let b = p.pose(t);
            let rd = r.update(b.as_ref(), dt);
            if t > p.start() + 1.0 && t < p.start() + p.script.dur {
                n += 1;
                on += listen.iter().any(|l| rd.active(*l)) as u32;
            }
            if first.is_none() && listen.iter().any(|l| rd.fired(*l)) {
                first = Some(t - p.start());
            }
            t += dt;
        }
        (first, on as f32 / n.max(1) as f32)
    }

    #[test]
    fn every_care_move_is_read_quickly_for_small_children_and_grown_ups() {
        for g in CARE {
            for size in [Size::SmallChild, Size::Adult] {
                for near in [true, false] {
                    let cond = Condition {
                        size,
                        near,
                        spot: Spot::Centre,
                        jitter: 2.0,
                        light: Light::Bright,
                        tempo: 1.0,
                        distortion: -0.07,
                    };
                    let (first, _) = play(cond, Some(g), &[g], 11 + g as u64);
                    // (Within a second and a half of starting: the big
                    // circles of a bandage take most of a turn.)
                    assert!(
                        first.is_some_and(|f| f > -0.5 && f < 1.6),
                        "{g:?} {size:?} near {near}: {first:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn standing_still_cares_for_nothing() {
        for size in [Size::SmallChild, Size::Child, Size::Adult] {
            let cond = Condition {
                size,
                jitter: 3.0,
                ..Condition::default()
            };
            let (first, _) = play(cond, None, &CARE, 5);
            assert!(first.is_none(), "{size:?}: {first:?}");
        }
    }
}
