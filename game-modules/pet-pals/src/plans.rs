//! What real owners, groomers and vets do with each animal, as short
//! plans of two to five quick steps, each one motion that is that care in
//! real life (gesture.rs), which the animal answers all the way through.
//!
//! Why each is authentic:
//! - The vet: every animal is weighed on the exam table's scale (gentle
//!   pats keep it calm) and listened to (the stethoscope held still on the
//!   heart, then the lungs). The puppy has a thorn (tweezers held steady,
//!   then a bandage wrapped round and round); the kitten an itchy ear
//!   (otoscope, then drops rubbed in at the ear's base, as vets show
//!   owners); the bunny a check-up (front teeth with a pen light: rabbits'
//!   teeth grow all their lives; a microchip scan, slow passes); the guinea
//!   pig and the duckling check-ups (teeth or eyes) and a cuddle. No
//!   needles.
//! - The salon: only the puppy is bathed (it rolled in mud: shampoo
//!   scrubbed in little circles, warm water scooped over, towelled dry,
//!   brushed, a bandana). Cats aren't bathed: a brush, a nail trim, the
//!   face dabbed with a damp cloth, a cuddle. Rabbits must never be
//!   bathed: a brush, nails, ears checked, a cuddle. The guinea pig: a
//!   brush, nails, an armful of fresh hay, a chin tickle. The duckling
//!   swims in a shallow splash pool (no soap), is towelled dry and its
//!   down smoothed.
//! - Play: fetch and a tummy tickle for the puppy; a feather wand for the
//!   kitten (stalking, pouncing); hand-fed leafy greens for the bunny (a
//!   carrot only as a little treat); fresh hay (it popcorns!) and veg for
//!   the guinea pig; peas in the splash pool for the duckling, then a rock
//!   to sleep.
//!
//! No visit is a string of one motion: the steps alternate held, rhythmic
//! and big moves.

use crate::gesture::Gesture;
use crate::pets3d::Species;
use crate::tools::{Food, Tool};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Vet,
    Salon,
    Play,
}

/// Where on the animal a step happens (pets3d places each on each
/// animal); `Fix` is beside it (the jug over the pool).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum At {
    Heart,
    Lungs,
    Ear,
    Eye,
    Mouth,
    Paw,
    Back,
    Tummy,
    Head,
    Neck,
    Fix,
}

/// What a step is (each knows its tool, its move and how much of it).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fx {
    /// Gentle pats keep it calm on the scale.
    Weigh,
    /// The stethoscope on the heart, then the lungs.
    Listen,
    Otoscope,
    /// The pen light on the eye or the teeth.
    Light,
    /// The microchip scanner passed over the shoulders.
    Chip,
    Thorn,
    Bandage,
    /// Ear drops, rubbed in at the ear's base.
    Drops,
    Treat(Food),
    Shampoo,
    Rinse,
    Towel,
    Brush,
    Comb,
    Nails,
    /// A damp cloth dabbed on the face.
    Cloth,
    Hay,
    Water,
    Bandana,
    /// Peas scooped onto the pool's water.
    Peas,
    Fetch,
    Wand,
    /// Pats on the head.
    Pet,
    /// Slow strokes along the fur or the down.
    Stroke,
    Cuddle,
    Tickle,
    /// Rocked to sleep in your arms.
    Rock,
}

impl Fx {
    /// The move it takes.
    pub fn gesture(self) -> Gesture {
        match self {
            Fx::Listen
            | Fx::Otoscope
            | Fx::Light
            | Fx::Thorn
            | Fx::Treat(_)
            | Fx::Nails
            | Fx::Water
            | Fx::Bandana => Gesture::Offer,
            Fx::Weigh | Fx::Cloth | Fx::Pet => Gesture::Pat,
            Fx::Chip | Fx::Brush | Fx::Comb | Fx::Stroke => Gesture::Stroke,
            Fx::Shampoo | Fx::Drops => Gesture::Scrub,
            Fx::Bandage => Gesture::Stir,
            Fx::Towel => Gesture::Towel,
            Fx::Rinse | Fx::Hay | Fx::Peas => Gesture::Scoop,
            Fx::Fetch => Gesture::Throw,
            Fx::Wand => Gesture::Wiggle,
            Fx::Cuddle => Gesture::Hug,
            Fx::Tickle => Gesture::Tickle,
            Fx::Rock => Gesture::Rock,
        }
    }

    /// The moves that count for it: its own, and for petting either a pat
    /// or a stroke (both are petting).
    pub fn accepts(self) -> &'static [Gesture] {
        match self.gesture() {
            Gesture::Pat if self == Fx::Pet => &[Gesture::Pat, Gesture::Stroke],
            Gesture::Stroke if self == Fx::Stroke => &[Gesture::Stroke, Gesture::Pat],
            Gesture::Offer => &[Gesture::Offer],
            Gesture::Pat => &[Gesture::Pat],
            Gesture::Stroke => &[Gesture::Stroke],
            Gesture::Scrub => &[Gesture::Scrub],
            Gesture::Stir => &[Gesture::Stir],
            Gesture::Towel => &[Gesture::Towel],
            Gesture::Scoop => &[Gesture::Scoop],
            Gesture::Throw => &[Gesture::Throw],
            Gesture::Wiggle => &[Gesture::Wiggle],
            Gesture::Hug => &[Gesture::Hug],
            Gesture::Tickle => &[Gesture::Tickle],
            _ => &[Gesture::Rock],
        }
    }

    /// What's in the hand (None: the hand itself).
    pub fn tool(self) -> Option<Tool> {
        Some(match self {
            Fx::Weigh | Fx::Pet | Fx::Stroke | Fx::Cuddle | Fx::Tickle | Fx::Rock => return None,
            Fx::Listen => Tool::Stethoscope,
            Fx::Otoscope => Tool::Otoscope,
            Fx::Light => Tool::PenLight,
            Fx::Chip => Tool::Scanner,
            Fx::Thorn => Tool::Tweezers,
            Fx::Bandage => Tool::Bandage,
            Fx::Drops => Tool::Drops,
            Fx::Treat(f) => Tool::Food(f),
            Fx::Shampoo => Tool::Shampoo,
            Fx::Rinse => Tool::Sprayer,
            Fx::Brush => Tool::Slicker,
            Fx::Comb => Tool::Comb,
            Fx::Nails => Tool::Clippers,
            Fx::Cloth => Tool::Cloth,
            Fx::Towel => Tool::Towel,
            Fx::Hay => Tool::Hay,
            Fx::Water => Tool::Jug,
            Fx::Bandana => Tool::Bandana,
            Fx::Peas => Tool::Peas,
            Fx::Fetch => Tool::Ball,
            Fx::Wand => Tool::Wand,
        })
    }

    /// How much of the move finishes it: seconds of a held or rhythmic
    /// move (each step quick: two to four seconds of doing it), or the
    /// count of scoops or throws.
    pub fn need(self) -> f32 {
        match self.gesture() {
            Gesture::Offer => {
                if self == Fx::Listen {
                    2.4
                } else if matches!(self, Fx::Treat(_)) {
                    2.0
                } else {
                    1.4
                }
            }
            Gesture::Pat | Gesture::Stroke | Gesture::Scrub | Gesture::Towel => 2.6,
            Gesture::Stir => 2.4,
            Gesture::Wiggle => 3.2,
            Gesture::Tickle => 2.4,
            Gesture::Hug => 2.0,
            Gesture::Rock => 3.0,
            Gesture::Scoop => 2.0,
            _ => 1.0,
        }
    }

    /// A count of moments (scoops, throws), not seconds.
    pub fn counted(self) -> bool {
        matches!(self.gesture(), Gesture::Scoop | Gesture::Throw)
    }
}

/// One step: what, where, and the short line under its picture.
#[derive(Clone, Copy, Debug)]
pub struct Step {
    pub fx: Fx,
    pub at: At,
    pub line: &'static str,
}

const fn st(fx: Fx, at: At, line: &'static str) -> Step {
    Step { fx, at, line }
}

/// What the animal sits on or in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Set {
    /// The exam table's scale pad.
    Scale,
    /// A shallow grooming tub (the puppy's bath).
    Tub,
    /// The grooming table's soft mat.
    Mat,
    /// A splash pool (the duckling).
    Pool,
    /// A picnic blanket on the lawn.
    Blanket,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub set: Set,
    /// It arrives muddy (the salon puppy).
    pub muddy: bool,
    pub steps: Vec<Step>,
}

pub fn plan(place: Place, sp: Species) -> Plan {
    use At::*;
    use Fx::*;
    let p = |set: Set, steps: Vec<Step>| Plan {
        set,
        muddy: false,
        steps,
    };
    match (place, sp) {
        (Place::Vet, Species::Puppy) => p(
            Set::Scale,
            vec![
                st(Weigh, Back, "Gentle pats while the scale reads"),
                st(Listen, Heart, "Hold the stethoscope on the heart"),
                st(Thorn, Paw, "A thorn! Hold the tweezers steady"),
                st(Bandage, Paw, "Wrap the paw: round and round"),
                st(
                    Treat(Food::Biscuit),
                    Mouth,
                    "Hold out a biscuit for a brave puppy",
                ),
            ],
        ),
        (Place::Vet, Species::Kitten) => p(
            Set::Scale,
            vec![
                st(Weigh, Back, "Gentle pats while the scale reads"),
                st(Listen, Heart, "Hold the stethoscope on the heart"),
                st(Otoscope, Ear, "Hold the light to the itchy ear"),
                st(Drops, Ear, "Ear drops: rub in little circles"),
                st(
                    Treat(Food::Cracker),
                    Mouth,
                    "Hold out a fishy treat for Pepper",
                ),
            ],
        ),
        (Place::Vet, Species::Bunny) => p(
            Set::Scale,
            vec![
                st(Weigh, Back, "Gentle pats while the scale reads"),
                st(Listen, Heart, "Hold the stethoscope on the heart"),
                st(Light, Mouth, "Hold the light: check the front teeth"),
                st(Chip, Back, "Scan for the microchip: slow sweeps"),
                st(
                    Treat(Food::Greens),
                    Mouth,
                    "Hold out some greens for Clover",
                ),
            ],
        ),
        (Place::Vet, Species::GuineaPig) => p(
            Set::Scale,
            vec![
                st(Weigh, Back, "Gentle pats while the scale reads"),
                st(Listen, Heart, "A guinea pig's heart is fast! Hold still"),
                st(Light, Mouth, "Hold the light: check the teeth"),
                st(Cuddle, Back, "A big cuddle for Peanut"),
            ],
        ),
        (Place::Vet, Species::Duckling) => p(
            Set::Scale,
            vec![
                st(Weigh, Back, "Gentle pats while the scale reads"),
                st(Listen, Heart, "Listen to Sunny's little heart"),
                st(Light, Eye, "Hold the light: check the bright eyes"),
                st(Cuddle, Back, "A cuddle for a brave duckling"),
            ],
        ),
        (Place::Salon, Species::Puppy) => Plan {
            set: Set::Tub,
            muddy: true,
            steps: vec![
                st(Shampoo, Back, "Shampoo: scrub in little circles"),
                st(Rinse, Back, "Rinse: scoop the warm water up"),
                st(Towel, Back, "Towel dry: rub, rub, rub"),
                st(Brush, Back, "Brush along the fur"),
                st(Bandana, Neck, "Hold up a bandana to finish"),
            ],
        },
        (Place::Salon, Species::Kitten) => p(
            Set::Mat,
            vec![
                st(Comb, Back, "Comb along the fur"),
                st(Nails, Paw, "Hold the clippers still: claw tips"),
                st(Cloth, Head, "Dab the face with a soft cloth"),
                st(Cuddle, Back, "A big cuddle: she purrs"),
            ],
        ),
        (Place::Salon, Species::Bunny) => p(
            Set::Mat,
            vec![
                st(Brush, Back, "Brush along the fur"),
                st(Nails, Paw, "Hold the clippers still: nail tips"),
                st(Cuddle, Back, "A gentle cuddle for Clover"),
                st(Light, Ear, "Hold the light: check inside the ears"),
            ],
        ),
        (Place::Salon, Species::GuineaPig) => p(
            Set::Mat,
            vec![
                st(Brush, Back, "Brush along the fur"),
                st(Nails, Paw, "Hold the clippers still: nail tips"),
                st(Hay, Back, "Scoop up an armful of fresh hay"),
                st(Tickle, Neck, "A little chin tickle!"),
            ],
        ),
        (Place::Salon, Species::Duckling) => p(
            Set::Pool,
            vec![
                st(Water, Fix, "Hold the jug: pour in warm water"),
                st(Rinse, Back, "Splash! Scoop water over Sunny"),
                st(Towel, Back, "Towel Sunny dry: rub, rub"),
                st(Stroke, Head, "Stroke the soft fluffy down"),
            ],
        ),
        (Place::Play, Species::Puppy) => p(
            Set::Blanket,
            vec![
                st(Fetch, Fix, "Throw the ball!"),
                st(Tickle, Tummy, "Tummy tickles!"),
                st(Fetch, Fix, "Again! Throw it!"),
                st(Cuddle, Back, "A big cuddle for Biscuit"),
            ],
        ),
        (Place::Play, Species::Kitten) => p(
            Set::Blanket,
            vec![
                st(Wand, Head, "Wiggle the feather up high"),
                st(Stroke, Back, "Gentle strokes: she purrs"),
                st(Wand, Head, "Once more: watch her pounce"),
            ],
        ),
        (Place::Play, Species::Bunny) => p(
            Set::Blanket,
            vec![
                st(Treat(Food::Greens), Mouth, "Hold out some leafy greens"),
                st(Pet, Head, "Pat the forehead gently"),
                st(
                    Treat(Food::Carrot),
                    Mouth,
                    "A little bit of carrot: a treat",
                ),
                st(Cuddle, Back, "A cosy cuddle"),
            ],
        ),
        (Place::Play, Species::GuineaPig) => p(
            Set::Blanket,
            vec![
                st(Hay, Back, "Scoop up some fresh hay"),
                st(Treat(Food::Pepper), Mouth, "Hold out some red pepper"),
                st(Tickle, Neck, "A chin tickle!"),
                st(Treat(Food::Greens), Mouth, "And a leaf of romaine"),
            ],
        ),
        (Place::Play, Species::Duckling) => p(
            Set::Pool,
            vec![
                st(Water, Fix, "Hold the jug: fill the splash pool"),
                st(Peas, Back, "Scoop some peas in: watch Sunny dabble"),
                st(Rock, Back, "Rock Sunny to sleep"),
            ],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_plans() {
        for place in [Place::Vet, Place::Salon, Place::Play] {
            for sp in Species::ALL {
                let p = plan(place, sp);
                assert!(p.steps.len() >= 2 && p.steps.len() <= 5, "{place:?} {sp:?}");
            }
        }
    }

    #[test]
    fn no_baths_for_cats_or_rabbits() {
        for sp in [Species::Kitten, Species::Bunny, Species::GuineaPig] {
            let p = plan(Place::Salon, sp);
            assert!(
                !p.steps
                    .iter()
                    .any(|s| matches!(s.fx, Fx::Shampoo | Fx::Rinse | Fx::Water))
                    && p.set != Set::Tub,
                "{sp:?} isn't bathed"
            );
        }
    }

    #[test]
    fn every_care_move_is_used() {
        let mut used = Vec::new();
        for place in [Place::Vet, Place::Salon, Place::Play] {
            for sp in Species::ALL {
                used.extend(plan(place, sp).steps.iter().map(|s| s.fx.gesture()));
            }
        }
        for g in crate::gesture::CARE {
            assert!(used.contains(&g), "{g:?} is never asked for");
        }
    }

    #[test]
    fn no_motion_is_asked_for_three_times_running() {
        // (The fix for "repetitive": a visit alternates its motions.)
        for place in [Place::Vet, Place::Salon, Place::Play] {
            for sp in Species::ALL {
                let p = plan(place, sp);
                for w in p.steps.windows(3) {
                    assert!(
                        !(w[0].fx.gesture() == w[1].fx.gesture()
                            && w[1].fx.gesture() == w[2].fx.gesture()),
                        "{place:?} {sp:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn each_step_is_quick() {
        for place in [Place::Vet, Place::Salon, Place::Play] {
            for sp in Species::ALL {
                for s in plan(place, sp).steps {
                    let secs = if s.fx.counted() {
                        s.fx.need() * 1.6
                    } else {
                        s.fx.need()
                    };
                    assert!((1.0..=5.0).contains(&secs), "{:?}: {secs}", s.fx);
                }
            }
        }
    }
}
