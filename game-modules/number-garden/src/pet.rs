//! The family pet: one sprout creature the whole family raises together.
//!
//! Every question anyone finishes gives it a **sunbeam**; sunbeams grow it
//! through six stages (a seedling to a grove guardian) and earn it things to
//! wear. It powers the adventures (adventure.rs): each answer is one of its
//! moves, cheering up a shy creature until it becomes a friend, kept in the
//! family's Friends Book.
//!
//! It belongs to the game, not to a person: whoever plays raises it. It's
//! kept in the game's session memory (the Play Card's memo, key `pet`), so
//! it carries on from visit to visit until the app closes. It has one
//! friendly look (Pip, leaf green, leaf ears); the names, colours and
//! ears below stay for the `pet=` screenshot option and old values.

use dadtainment_sdk::Color;

use crate::learner::Accessory;

/// The friendly names to choose from (no typing at sofa distance).
pub const NAMES: [&str; 12] = [
    "Pip", "Mossy", "Clover", "Pebble", "Juniper", "Sunny", "Biscuit", "Willow", "Maple", "Tumble",
    "Fern", "Poppy",
];

/// Its colours (sRGB).
pub const COLOURS: [(&str, [f32; 3]); 8] = [
    ("Leaf green", [0.45, 0.78, 0.38]),
    ("Sky blue", [0.42, 0.68, 1.0]),
    ("Sunny yellow", [1.0, 0.82, 0.3]),
    ("Berry pink", [1.0, 0.52, 0.7]),
    ("Plum", [0.68, 0.5, 0.95]),
    ("Peach", [1.0, 0.66, 0.45]),
    ("Mint", [0.5, 0.9, 0.78]),
    ("Snow", [0.94, 0.95, 0.98]),
];

/// Its ears.
pub const EARS: [&str; 3] = ["Leaf ears", "Round ears", "Floppy ears"];

/// The stages and the sunbeams each needs.
pub const STAGES: [(&str, u32); 6] = [
    ("Seedling", 0),
    ("Sprout", 12),
    ("Little Bud", 40),
    ("Bloomer", 90),
    ("Blossom", 170),
    ("Grove Guardian", 280),
];

/// Its moves, one more each stage (each answer uses one of those it knows).
pub const MOVES: [&str; 6] = [
    "Leaf Swirl",
    "Petal Puff",
    "Bubble Bounce",
    "Sun Sparkle",
    "Rainbow Bloom",
    "Starlight Song",
];

#[derive(Clone, Debug, PartialEq)]
pub struct Pet {
    /// Bumped on every change: the newest copy wins.
    pub rev: u32,
    pub name: usize,
    pub colour: usize,
    pub ears: usize,
    pub sun: u32,
    /// Befriended creatures (adventure::CREATURES bits).
    pub friends: u32,
    /// Friends visited again (once everyone is a friend).
    pub visits: u32,
    /// Adventures finished.
    pub adventures: u32,
}

impl Default for Pet {
    fn default() -> Self {
        Pet {
            rev: 0,
            name: 0,
            colour: 0,
            ears: 0,
            sun: 0,
            friends: 0,
            visits: 0,
            adventures: 0,
        }
    }
}

/// What changed when sunbeams were added.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Growth {
    /// Grew into a new stage.
    Stage(u8),
    /// Earned something to wear.
    Wear(Accessory),
}

impl Pet {
    pub fn name(&self) -> &'static str {
        NAMES[self.name % NAMES.len()]
    }

    pub fn colour(&self) -> Color {
        let c = COLOURS[self.colour % COLOURS.len()].1;
        Color::srgb(c[0], c[1], c[2])
    }

    pub fn stage(&self) -> u8 {
        STAGES.iter().rposition(|s| self.sun >= s.1).unwrap_or(0) as u8
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn stage_name(&self) -> &'static str {
        STAGES[self.stage() as usize].0
    }

    /// Sunbeams to the next stage (None at the last).
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn to_next(&self) -> Option<u32> {
        STAGES
            .get(self.stage() as usize + 1)
            .map(|s| s.1 - self.sun)
    }

    /// What it wears (by sunbeams, the family's together).
    pub fn worn(&self) -> Vec<Accessory> {
        Accessory::ALL
            .iter()
            .copied()
            .filter(|a| self.sun >= a.seeds())
            .collect()
    }

    /// The moves it knows by now.
    pub fn moves(&self) -> &'static [&'static str] {
        &MOVES[..=self.stage() as usize]
    }

    /// A sunbeam for every finished question.
    pub fn shine(&mut self, n: u32) -> Vec<Growth> {
        let (stage, worn) = (self.stage(), self.worn());
        self.sun += n;
        self.rev += 1;
        let mut out = Vec::new();
        if self.stage() > stage {
            out.push(Growth::Stage(self.stage()));
        }
        out.extend(
            self.worn()
                .into_iter()
                .filter(|a| !worn.contains(a))
                .map(Growth::Wear),
        );
        out
    }

    pub fn encode(&self) -> String {
        format!(
            "1:{}:{}:{}:{}:{}:{}:{}:{}",
            self.rev,
            self.name,
            self.colour,
            self.ears,
            self.sun,
            self.friends,
            self.visits,
            self.adventures
        )
    }

    pub fn decode(s: &str) -> Option<Pet> {
        let v: Vec<u32> = s
            .split(':')
            .map(|x| x.parse().ok())
            .collect::<Option<_>>()?;
        if v.first() != Some(&1) || v.len() < 9 {
            return None;
        }
        Some(Pet {
            rev: v[1],
            name: v[2] as usize % NAMES.len(),
            colour: v[3] as usize % COLOURS.len(),
            ears: v[4] as usize % EARS.len(),
            sun: v[5],
            friends: v[6],
            visits: v[7],
            adventures: v[8],
        })
    }
}

/// Its key in the game's session memory (the Play Card's memo).
pub const KEY: &str = "pet";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sunbeams_grow_it_through_every_stage() {
        let mut p = Pet::default();
        assert_eq!(p.stage_name(), "Seedling");
        let mut stages = Vec::new();
        let mut worn = Vec::new();
        for _ in 0..400 {
            for g in p.shine(1) {
                match g {
                    Growth::Stage(s) => stages.push(s),
                    Growth::Wear(a) => worn.push(a),
                }
            }
        }
        assert_eq!(stages, vec![1, 2, 3, 4, 5]);
        assert_eq!(worn, Accessory::ALL.to_vec());
        assert_eq!(p.stage_name(), "Grove Guardian");
        assert_eq!(p.to_next(), None);
        assert_eq!(p.moves().len(), MOVES.len());
    }

    #[test]
    fn it_round_trips_through_the_session_memory() {
        let mut a = Pet::default();
        a.shine(50);
        a.friends = 0b1011;
        a.visits = 2;
        let value = a.encode();
        // It fits the card's session memory (a memo value).
        assert!(value.len() <= dadtainment_sdk::protocol::MEMO_VALUE_MAX);
        assert!(dadtainment_sdk::protocol::save_key_ok(KEY));
        let back = Pet::decode(&value).unwrap();
        assert_eq!(back, a);
        assert_eq!(back.name(), "Pip");
        assert_eq!(Pet::decode("garbage"), None);
        assert_eq!(Pet::decode("2:1:1:1:1:1:1:1:1"), None);
    }
}
