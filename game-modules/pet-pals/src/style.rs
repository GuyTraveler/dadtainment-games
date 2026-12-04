//! The two looks the players choose between on the title, side by side
//! (two choices: no carousel):
//! - **Cosy**: chubby, round kawaii friends (bean shapes with flat bases
//!   and stubby paws, dot eyes with one sparkle, pink blush, a soft cocoa
//!   outline, pastel flat shading with one gentle highlight) in pastel,
//!   rounded sets (cosy.rs, cosyset.rs, assets/shaders/toon.wgsl).
//! - **Fluffy**: the premium-cute animals with shell fur in soft PBR sets
//!   (pets3d.rs, scene.rs, assets/shaders/fur.wgsl).
//!
//! The same five animals, the same care and the same moves in both. The
//! choice is kept for the session (the game's lifetime); `style=cosy` or
//! `style=fluffy` picks it at the start.

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Style {
    #[default]
    Cosy,
    Fluffy,
}

impl Style {
    /// Left to right on the title.
    pub const ALL: [Style; 2] = [Style::Cosy, Style::Fluffy];

    pub fn name(self) -> &'static str {
        match self {
            Style::Cosy => "COSY",
            Style::Fluffy => "FLUFFY",
        }
    }

    /// The card's little line under the name.
    pub fn line(self) -> &'static str {
        match self {
            Style::Cosy => "round and cuddly",
            Style::Fluffy => "soft and furry",
        }
    }

    pub fn from_arg(s: &str) -> Option<Style> {
        match s {
            "cosy" | "cozy" | "kawaii" | "cute" => Some(Style::Cosy),
            "fluffy" | "fur" | "furry" | "realistic" => Some(Style::Fluffy),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_looks_are_named_and_picked_by_their_args() {
        for s in Style::ALL {
            assert_eq!(Style::from_arg(&s.name().to_lowercase()), Some(s));
            assert!(!s.line().is_empty());
        }
        assert_ne!(Style::ALL[0], Style::ALL[1]);
        assert_eq!(Style::default(), Style::Cosy);
        assert_eq!(Style::from_arg("cozy"), Some(Style::Cosy));
        assert_eq!(Style::from_arg("pink"), None);
    }
}
