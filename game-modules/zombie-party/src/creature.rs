//! Spooky Party's creatures: who the players party with, picked on a
//! carousel before the title (or `creature=<name>` to skip it). Each
//! brings its own figures (zlooks.rs, by its look), its setting's
//! dressing and light (world.rs, art.rs), its waking burst, its words and
//! its music; the game itself (party.rs, show.rs) is the same for all.

use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Creature {
    /// Zombies in the night town square.
    Zombies,
    /// Day of the Dead skeletons in a colonial plaza at dusk.
    Skeletons,
    /// Shy ghosts in a moonlit manor garden.
    Ghosts,
    /// Mummies in a torch-lit tomb hall.
    Mummies,
    /// Friendly monsters at a castle ball.
    Monsters,
}

static CREATURE: AtomicU32 = AtomicU32::new(0);

impl Creature {
    pub const ALL: [Creature; 5] = [
        Creature::Zombies,
        Creature::Skeletons,
        Creature::Ghosts,
        Creature::Mummies,
        Creature::Monsters,
    ];

    pub fn index(self) -> usize {
        Creature::ALL.iter().position(|&c| c == self).unwrap_or(0)
    }

    /// The creature now (set when picked).
    pub fn now() -> Creature {
        Creature::ALL[(CREATURE.load(Ordering::Relaxed) as usize).min(4)]
    }

    pub fn set(self) {
        CREATURE.store(self.index() as u32, Ordering::Relaxed);
    }

    /// From a start option's name.
    pub fn from_arg(s: &str) -> Option<Creature> {
        Creature::ALL
            .iter()
            .copied()
            .find(|c| c.arg() == s || c.one() == s)
    }

    pub fn arg(self) -> &'static str {
        match self {
            Creature::Zombies => "zombies",
            Creature::Skeletons => "skeletons",
            Creature::Ghosts => "ghosts",
            Creature::Mummies => "mummies",
            Creature::Monsters => "monsters",
        }
    }

    /// The figures' look (zlooks.rs); the zombies' is the zombie look
    /// chosen (`zlook`).
    pub fn look(self, zlook: u32) -> u32 {
        match self {
            Creature::Zombies => zlook,
            Creature::Skeletons => crate::zlooks::SKELETONS,
            Creature::Ghosts => crate::zlooks::GHOSTS,
            Creature::Mummies => crate::zlooks::MUMMIES,
            Creature::Monsters => crate::zlooks::MONSTERS,
        }
    }

    /// One of them, and many (lower case, for sentences).
    pub fn one(self) -> &'static str {
        match self {
            Creature::Zombies => "zombie",
            Creature::Skeletons => "skeleton",
            Creature::Ghosts => "ghost",
            Creature::Mummies => "mummy",
            Creature::Monsters => "monster",
        }
    }

    pub fn many(self) -> &'static str {
        self.arg()
    }

    /// The picker card's name and line.
    pub fn title(self) -> &'static str {
        match self {
            Creature::Zombies => "Zombies",
            Creature::Skeletons => "Day of the Dead",
            Creature::Ghosts => "Ghosts",
            Creature::Mummies => "Mummies",
            Creature::Monsters => "Monster Ball",
        }
    }

    pub fn tagline(self) -> &'static str {
        match self {
            Creature::Zombies => "A block party in the old town square",
            Creature::Skeletons => "A fiesta in the plaza at dusk",
            Creature::Ghosts => "Shy ghosts in the moonlit manor garden",
            Creature::Mummies => "A dance in the torch-lit tomb",
            Creature::Monsters => "A ball at the castle",
        }
    }

    /// What you do with them, in a line (the title).
    pub fn how(self) -> &'static str {
        match self {
            Creature::Zombies => "High fives, hugs, dance-offs and conga lines wake them up",
            Creature::Skeletons => "Turn your lantern to a sleeper, wake it, and the band plays on",
            Creature::Ghosts => "Turn to find the shy ghosts, then move slowly: they copy you",
            Creature::Mummies => "Twist, pull their bandages and strike the wall's poses",
            Creature::Monsters => "Freeze when the music stops, clap the bats, copy their dances",
        }
    }

    /// The four spots' names (the last is where the finale is).
    pub fn spot_names(self) -> [&'static str; 4] {
        match self {
            Creature::Zombies => [
                "The Town Square",
                "Bakery Lane",
                "The Park Bandstand",
                "The Whole Town Dances",
            ],
            Creature::Skeletons => [
                "The Plaza",
                "Calle de las Flores",
                "The Kiosk",
                "The Procession",
            ],
            Creature::Ghosts => [
                "The Manor Lawn",
                "The Hedge Walk",
                "The Glass Gazebo",
                "The Lantern Release",
            ],
            Creature::Mummies => [
                "The Great Hall",
                "The Hall of Pillars",
                "The Sealed Door",
                "The Door Opens",
            ],
            Creature::Monsters => [
                "The Grand Ballroom",
                "The Long Gallery",
                "The Band Stage",
                "The Grand Waltz",
            ],
        }
    }

    /// Its colour on the picker and the title.
    pub fn colour(self) -> [f32; 3] {
        match self {
            Creature::Zombies => [0.55, 0.9, 0.45],
            Creature::Skeletons => [1.0, 0.6, 0.15],
            Creature::Ghosts => [0.7, 0.88, 1.0],
            Creature::Mummies => [0.95, 0.82, 0.5],
            Creature::Monsters => [0.8, 0.5, 1.0],
        }
    }

    /// Whether its party is the fiesta loop (wake.rs: lanterns, a band
    /// that builds, a procession); the others keep the queue (party.rs).
    pub fn fiesta(self) -> bool {
        // (M2e: every place.)
        let _ = self;
        true
    }

    /// The fiesta's words for its place: the gift to catch (the prompt,
    /// and the end card's line), what the bursts throw, the arrival's
    /// cheer, a lit chandelier or string of lights.
    pub fn gift_prompt(self) -> &'static str {
        match self {
            Creature::Monsters => "Catch the rose: cup your hands!",
            Creature::Mummies => "Catch the golden scarab: cup your hands!",
            Creature::Ghosts => "Catch the moonflower: cup your hands!",
            Creature::Zombies => "Catch the cupcake: cup your hands!",
            _ => "Catch the marigolds: cup your hands!",
        }
    }

    pub fn gift_caught(self) -> &'static str {
        match self {
            Creature::Monsters => "Caught roses for the ball!",
            Creature::Mummies => "Caught golden scarabs!",
            Creature::Ghosts => "Caught moonflowers!",
            Creature::Zombies => "Caught cupcakes from the bakery!",
            _ => "Caught marigolds for the ofrenda!",
        }
    }

    pub fn burst(self) -> &'static str {
        match self {
            Creature::Monsters => "confetti",
            Creature::Mummies => "ribbons",
            Creature::Ghosts => "sparkles",
            Creature::Zombies => "streamers",
            _ => "petals",
        }
    }

    pub fn arrival_cheer(self) -> &'static str {
        match self {
            Creature::Monsters => "What a ball!",
            Creature::Mummies => "The great door opens!",
            Creature::Ghosts => "The lanterns rise!",
            Creature::Zombies => "Block party!",
            _ => "¡Viva la fiesta!",
        }
    }

    /// The candles role's words: what a player lit, and the line alone.
    pub fn candle_words(self) -> (&'static str, &'static str) {
        match self {
            Creature::Mummies => ("the torches", "The torches flare!"),
            Creature::Ghosts => ("the lanterns", "The lanterns glow!"),
            Creature::Zombies => ("the windows", "The windows light up!"),
            _ => ("the candles", "The candles glow!"),
        }
    }

    /// What the party is called on the end card ("Our ball: ...").
    pub fn party_word(self) -> &'static str {
        match self {
            Creature::Monsters => "ball",
            Creature::Mummies => "dance",
            Creature::Ghosts => "garden party",
            Creature::Zombies => "block party",
            _ => "fiesta",
        }
    }

    pub fn end_title(self) -> &'static str {
        match self {
            Creature::Monsters => "What a ball!",
            Creature::Mummies => "What a dance!",
            Creature::Ghosts => "What a garden party!",
            Creature::Zombies => "What a block party!",
            _ => "What a fiesta!",
        }
    }

    pub fn procession(self) -> &'static str {
        match self {
            Creature::Monsters => "The grand promenade!",
            Creature::Mummies => "The walk to the great door!",
            Creature::Ghosts => "The lantern walk!",
            Creature::Zombies => "The conga line!",
            _ => "The parade!",
        }
    }
    /// Its music (the party) and its quiet (asleep), and its band
    /// leader's fanfare.
    pub fn music(self) -> &'static str {
        match self {
            Creature::Zombies => "music.ogg",
            Creature::Skeletons => "music_skeletons.ogg",
            Creature::Ghosts => "music_ghosts.ogg",
            Creature::Mummies => "music_mummies.ogg",
            Creature::Monsters => "music_monsters.ogg",
        }
    }

    pub fn quiet(self) -> &'static str {
        match self {
            Creature::Zombies => "gloom.ogg",
            Creature::Skeletons => "dusk_skeletons.ogg",
            Creature::Ghosts => "gloom.ogg",
            Creature::Mummies => "dusk_mummies.ogg",
            Creature::Monsters => "gloom.ogg",
        }
    }

    pub fn fanfare(self) -> &'static str {
        match self {
            Creature::Skeletons => "leader_skeletons.wav",
            _ => "leader.wav",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_creature_is_named_and_found_by_its_arg() {
        for c in Creature::ALL {
            assert_eq!(Creature::from_arg(c.arg()), Some(c));
            assert!(!c.title().is_empty() && !c.tagline().is_empty());
            assert!(c.spot_names().iter().all(|n| !n.is_empty()));
        }
        assert_eq!(Creature::from_arg("skeleton"), Some(Creature::Skeletons));
    }
}
