//! The levels: three regions, each with its own climate, dangers, set
//! pieces and temple. Every level is a trail of short scenes (walked at the
//! family's own pace) to the temple's sealed door, then the temple's dark
//! halls to its hidden treasure: about two and a half minutes following
//! the hints, longer for curious explorers.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Region {
    /// Golden Ruins: the jungle causeway, a vine over the gorge.
    Jungle,
    /// A red-rock canyon to a sandstone tomb: a rope bridge, a wall to climb.
    Desert,
    /// A snowy mountain pass to an ice monastery: a rope bridge, a zip-line.
    Snow,
}

impl Region {
    pub const ALL: [Region; 3] = [Region::Jungle, Region::Desert, Region::Snow];

    pub fn index(self) -> usize {
        match self {
            Region::Jungle => 0,
            Region::Desert => 1,
            Region::Snow => 2,
        }
    }

    pub fn from_arg(s: &str) -> Option<Region> {
        match s {
            "jungle" | "0" => Some(Region::Jungle),
            "desert" | "1" => Some(Region::Desert),
            "snow" | "ice" | "2" => Some(Region::Snow),
            _ => None,
        }
    }

    /// The level's name on its card.
    pub fn name(self) -> &'static str {
        match self {
            Region::Jungle => "JUNGLE RUINS",
            Region::Desert => "DESERT TOMB",
            Region::Snow => "ICE MONASTERY",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Region::Jungle => "Wind faces, a river raft, a vine swing",
            Region::Desert => "Swinging logs, a rope bridge, a pump trolley",
            Region::Snow => "Crevasses, a zip-line, a giant snowball",
        }
    }

    /// The danger's name as it shows itself, and what to do (words for
    /// the prompt: the warning, then the action).
    pub fn danger_words(self, kind: crate::course::Kind) -> (&'static str, &'static str) {
        use crate::course::Kind;
        match (self, kind) {
            (Region::Snow, Kind::Pit) => ("The ice is cracking...", "Jump!"),
            (_, Kind::Pit) => ("The floor is cracking...", "Jump!"),
            (Region::Snow, Kind::Gust) => ("The frosty faces are puffing their cheeks...", "Duck!"),
            (_, Kind::Gust) => ("The stone faces are puffing their cheeks...", "Duck!"),
            (Region::Snow, Kind::Swing) => ("An icy log swings back...", "Duck!"),
            (Region::Jungle, Kind::Swing) => ("A log swings back over the river...", "Duck!"),
            (_, Kind::Swing) => ("The log swings back...", "Duck!"),
            (Region::Snow, Kind::Rock { side }) => (
                "A rumble - a snowball!",
                if side < 0.0 {
                    "Step right!"
                } else {
                    "Step left!"
                },
            ),
            (_, Kind::Rock { side }) => (
                "A rumble - a falling rock!",
                if side < 0.0 {
                    "Step right!"
                } else {
                    "Step left!"
                },
            ),
            _ => ("", ""),
        }
    }

    /// What follows the family in the chase: the Pot Tumble (an old
    /// storehouse's giant clay pots), or a giant snowball.
    pub fn chaser(self) -> &'static str {
        match self {
            Region::Snow => "A giant snowball!",
            _ => "Giant pots!",
        }
    }

    /// The chase's payoff, as it leaves the path.
    pub fn chaser_gone(self) -> &'static str {
        match self {
            Region::Snow => "The snowball rolled away - phew!",
            _ => "The pots tumbled away - phew!",
        }
    }

    /// Climbing onto the rails' ride: the pump trolley, or the sled.
    pub fn ride_on(self) -> &'static str {
        match self {
            Region::Snow => "Onto the sled!",
            _ => "All aboard the trolley!",
        }
    }

    /// The ride's prompt when nobody marches.
    pub fn ride_prompt(self) -> &'static str {
        match self {
            Region::Snow => "March on the spot to push the sled!",
            _ => "March on the spot to pump the trolley!",
        }
    }

    /// The temple, as the announcer says it.
    pub fn temple(self) -> &'static str {
        match self {
            Region::Jungle => "the Lost Temple",
            Region::Desert => "the Sun Tomb",
            Region::Snow => "the Ice Monastery",
        }
    }

    /// The hidden treasure at the heart of the temple.
    pub fn treasure(self) -> &'static str {
        match self {
            Region::Jungle => "the Jade Jaguar",
            Region::Desert => "the Golden Scarab",
            Region::Snow => "the Crystal Lotus",
        }
    }

    /// The level's card picture: key art captured from the level itself
    /// (assets/cards, a wordless frame of the run).
    pub fn card_image(self) -> &'static str {
        match self {
            Region::Jungle => "cards/jungle.jpg",
            Region::Desert => "cards/desert.jpg",
            Region::Snow => "cards/snow.jpg",
        }
    }
}
