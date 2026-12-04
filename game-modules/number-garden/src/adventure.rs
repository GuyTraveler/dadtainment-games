//! Pet adventures: the family's pet meets shy creatures along the garden
//! trail, and every answer anyone finishes is one of the pet's moves (a
//! leaf swirl, a petal puff...) that cheers the creature up a little. Its
//! colours come back, it opens its eyes, it smiles; when the **friendship
//! meter** is full it dances and joins the family's Friends Book.
//!
//! House rules (positive only):
//! - nobody loses anything: there are no hit points, the meter only fills;
//! - it's cooperative: two children answering side by side fill one meter
//!   together, each at their own level, and nothing compares them;
//! - a try that didn't land is "let's try together": the hint, then the
//!   answer still sends a move. Effort powers the pet, not speed.
//!
//! The trail has regions that open as the pet grows; each has three
//! creatures. Once every creature is a friend, the pet visits them again.

use dadtainment_sdk::Color;

/// Where a creature lives: (region, the pet stage that opens it).
pub const REGIONS: [(&str, u8); 4] = [
    ("Storybook Meadow", 0),
    ("Lily Pond", 1),
    ("Paper Woods", 2),
    ("Sky Islands", 3),
];

/// What a creature looks like (art.rs builds it).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    /// Puffs of cloud.
    Cloud,
    /// A round bean with stripes and wings.
    Bean,
    /// A shell on its back.
    Snail,
    /// A wide smile and big eyes on top.
    Hopper,
    /// A round little bird.
    Duck,
    /// A smooth stone with a moss tuft.
    Pebble,
    /// A mushroom cap for a hat.
    Mushroom,
    /// Soft wings and feelers.
    Moth,
    /// A coat of soft spines.
    Hedgehog,
    /// Pointy gem ears.
    Gem,
    /// A starry tail.
    Comet,
    /// Petals all round.
    Blossom,
}

#[derive(Clone, Copy, Debug)]
pub struct Creature {
    pub name: &'static str,
    pub region: usize,
    pub look: Look,
    /// sRGB colours: body, accent.
    pub body: [f32; 3],
    pub accent: [f32; 3],
}

const fn cr(
    name: &'static str,
    region: usize,
    look: Look,
    body: [f32; 3],
    accent: [f32; 3],
) -> Creature {
    Creature {
        name,
        region,
        look,
        body,
        accent,
    }
}

pub const CREATURES: [Creature; 12] = [
    cr(
        "Puff Cloud",
        0,
        Look::Cloud,
        [0.95, 0.96, 1.0],
        [0.6, 0.75, 1.0],
    ),
    cr(
        "Bumble Bean",
        0,
        Look::Bean,
        [1.0, 0.78, 0.05],
        [0.16, 0.11, 0.08],
    ),
    cr(
        "Dewdrop Snail",
        0,
        Look::Snail,
        [0.7, 0.85, 0.5],
        [0.95, 0.6, 0.4],
    ),
    cr(
        "Puddle Hopper",
        1,
        Look::Hopper,
        [0.4, 0.8, 0.55],
        [0.95, 0.9, 0.5],
    ),
    cr(
        "Ripple Duckling",
        1,
        Look::Duck,
        [1.0, 0.9, 0.45],
        [1.0, 0.55, 0.2],
    ),
    cr(
        "Pebble Pal",
        1,
        Look::Pebble,
        [0.65, 0.68, 0.75],
        [0.4, 0.75, 0.35],
    ),
    cr(
        "Mushy Cap",
        2,
        Look::Mushroom,
        [0.98, 0.9, 0.8],
        [0.9, 0.3, 0.3],
    ),
    cr(
        "Glow Moth",
        2,
        Look::Moth,
        [0.85, 0.75, 1.0],
        [1.0, 0.95, 0.55],
    ),
    cr(
        "Prickle Puff",
        2,
        Look::Hedgehog,
        [0.75, 0.55, 0.4],
        [0.98, 0.85, 0.7],
    ),
    cr(
        "Crystal Kit",
        3,
        Look::Gem,
        [0.6, 0.85, 1.0],
        [0.85, 0.6, 1.0],
    ),
    cr(
        "Comet Pup",
        3,
        Look::Comet,
        [0.4, 0.45, 0.85],
        [1.0, 0.9, 0.4],
    ),
    cr(
        "Bloom Sprite",
        3,
        Look::Blossom,
        [1.0, 0.7, 0.85],
        [0.6, 0.9, 0.5],
    ),
];

impl Creature {
    pub fn body(&self) -> Color {
        Color::srgb(self.body[0], self.body[1], self.body[2])
    }
    pub fn accent(&self) -> Color {
        Color::srgb(self.accent[0], self.accent[1], self.accent[2])
    }
}

/// The regions the pet has opened at its stage.
pub fn open_regions(stage: u8) -> usize {
    REGIONS.iter().filter(|r| r.1 <= stage).count()
}

/// Who the pet meets next: the first creature not yet a friend in an open
/// region; once all there are friends, an old friend to visit (in turn).
/// `met`: creatures already met this adventure (not met twice).
pub fn next_creature(friends: u32, stage: u8, visits: u32, met: &[usize]) -> (usize, bool) {
    let open = open_regions(stage);
    let here: Vec<usize> = (0..CREATURES.len())
        .filter(|&i| CREATURES[i].region < open && !met.contains(&i))
        .collect();
    if let Some(&i) = here.iter().find(|&&i| friends & (1 << i) == 0) {
        return (i, false);
    }
    let pool = if here.is_empty() {
        (0..CREATURES.len())
            .filter(|&i| CREATURES[i].region < open)
            .collect()
    } else {
        here
    };
    (pool[visits as usize % pool.len()], true)
}

/// The friendship meter: sparks to fill (more with two players, who
/// answer twice as many questions).
pub fn sparks_needed(players: usize) -> u32 {
    if players > 1 { 8 } else { 5 }
}

/// One meeting on the trail.
#[derive(Clone, Debug, PartialEq)]
pub struct Encounter {
    pub creature: usize,
    /// An old friend come to play again.
    pub visit: bool,
    pub sparks: u32,
    pub needed: u32,
    /// Became a friend at (game time), dancing.
    pub done: Option<f32>,
}

impl Encounter {
    pub fn new(creature: usize, visit: bool, players: usize) -> Encounter {
        Encounter {
            creature,
            visit,
            sparks: 0,
            needed: sparks_needed(players),
            done: None,
        }
    }

    /// How cheered up (0..1): its colour, its eyes, its smile.
    pub fn cheer(&self) -> f32 {
        (self.sparks as f32 / self.needed as f32).min(1.0)
    }

    /// A move landed: true when that made a friend.
    pub fn spark(&mut self, now: f32) -> bool {
        if self.done.is_some() {
            return false;
        }
        self.sparks += 1;
        if self.sparks >= self.needed {
            self.done = Some(now);
            return true;
        }
        false
    }
}

/// The lines for a meeting (also pre-rendered: talk.rs).
pub fn hello_line(c: &Creature, visit: bool) -> String {
    if visit {
        format!("{} came back to play!", c.name)
    } else {
        format!("A shy {} is here! Let's cheer it up!", c.name)
    }
}

pub fn friend_line(c: &Creature, visit: bool) -> String {
    if visit {
        format!("{} had so much fun!", c.name)
    } else {
        format!("Hooray! {} is our friend now!", c.name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_trail_opens_with_the_pet_and_meets_new_friends_first() {
        assert_eq!(open_regions(0), 1);
        assert_eq!(open_regions(5), REGIONS.len());
        // A new pet meets the meadow's three, then visits them.
        let mut friends = 0;
        for want in 0..3 {
            let (i, visit) = next_creature(friends, 0, 0, &[]);
            assert_eq!((i, visit), (want, false));
            friends |= 1 << i;
        }
        let (i, visit) = next_creature(friends, 0, 4, &[]);
        assert!(visit && CREATURES[i].region == 0);
        // Grown a stage: the pond opens.
        assert_eq!(next_creature(friends, 1, 0, &[]), (3, false));
        // Never the same creature twice in one adventure.
        let (i, _) = next_creature(0b111, 0, 0, &[0]);
        assert_ne!(i, 0);
        let (i, _) = next_creature(0b111, 0, 0, &[0, 1, 2]);
        assert!(i < 3);
    }

    #[test]
    fn the_meter_only_fills_and_a_friend_is_made_once() {
        let mut e = Encounter::new(0, false, 1);
        let mut made = 0;
        let mut last = 0.0;
        for k in 0..10 {
            assert!(e.cheer() >= last);
            last = e.cheer();
            made += e.spark(k as f32) as u32;
        }
        assert_eq!(made, 1);
        assert_eq!(e.cheer(), 1.0);
        assert!(Encounter::new(0, false, 2).needed > e.needed);
    }

    #[test]
    fn every_creature_has_a_place_and_kind_words() {
        for (i, c) in CREATURES.iter().enumerate() {
            assert!(c.region < REGIONS.len());
            assert!(!CREATURES[..i].iter().any(|o| o.name == c.name));
            for line in [
                hello_line(c, false),
                hello_line(c, true),
                friend_line(c, false),
                friend_line(c, true),
            ] {
                for w in [
                    "beat", "defeat", "lose", "lost", "fight", "attack", "hit", "win",
                ] {
                    assert!(
                        !line
                            .to_lowercase()
                            .split(|ch: char| !ch.is_alphabetic())
                            .any(|x| x == w),
                        "{line}"
                    );
                }
            }
        }
        assert!(CREATURES.len() <= 32);
    }
}
