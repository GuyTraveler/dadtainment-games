//! How two players play: **Versus** (1 v 1, as ever) or **Team up**
//! (co-op against the computer's machines). Solo always teams up.
//!
//! The choice is the shared SDK Play Card's first step (`lib.rs`,
//! `card_steps`; docs/SETUP.md in DadTainment): one group step from
//! [`OPTIONS`], the two side by side, opening on [`DEFAULT`], asked only
//! while two players are seated (`.when_seated(asked)`). The card keeps
//! the answer for the session. Play reads only [`effective`].

/// The step's key (and the card's memory of it).
pub const KEY: &str = "mode";
pub const QUESTION: &str = "How do you want to play?";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Red against Blue (two players only).
    Versus,
    /// Together against the computer's machines (one or two players).
    Team,
}

/// The first visit starts here: the gentlest and the house's preference
/// (co-op first).
pub const DEFAULT: Mode = Mode::Team;

/// The two choices: id, label, one line under it.
pub const OPTIONS: [(Mode, &str, &str); 2] = [
    (Mode::Versus, "VERSUS", "RED AGAINST BLUE"),
    (Mode::Team, "TEAM UP", "TOGETHER AGAINST THE ROBOTS"),
];

impl Mode {
    pub fn id(self) -> &'static str {
        match self {
            Mode::Versus => "versus",
            Mode::Team => "team",
        }
    }

    pub fn from_id(id: &str) -> Option<Mode> {
        match id {
            "versus" => Some(Mode::Versus),
            "team" | "coop" => Some(Mode::Team),
            _ => None,
        }
    }
}

/// The step is asked: only with two players seated.
pub fn asked(seated: usize) -> bool {
    seated >= 2
}

/// The mode that plays: the choice with two players; solo always teams up
/// (there's nobody to battle but the computer).
pub fn effective(chosen: Mode, seated: usize) -> Mode {
    if seated >= 2 { chosen } else { Mode::Team }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choice_is_asked_only_with_two_players_and_solo_teams_up() {
        assert!(!asked(0) && !asked(1) && asked(2));
        for chosen in [Mode::Versus, Mode::Team] {
            assert_eq!(effective(chosen, 1), Mode::Team);
            assert_eq!(effective(chosen, 0), Mode::Team);
            assert_eq!(effective(chosen, 2), chosen);
        }
        assert_eq!(DEFAULT, Mode::Team, "co-op first");
    }

    #[test]
    fn ids_round_trip_and_the_options_name_no_player_by_number() {
        for (m, label, line) in OPTIONS {
            assert_eq!(Mode::from_id(m.id()), Some(m));
            for w in [label, line] {
                assert!(!w.chars().any(|c| c.is_ascii_digit()), "{w}");
            }
        }
        assert_eq!(Mode::from_id("nope"), None);
    }
}
