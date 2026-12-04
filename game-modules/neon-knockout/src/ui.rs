//! The game's own text colour. (Its menus and buttons are gone: setup is
//! the SDK's Play Card, docs/SETUP.md in dadtainment.)

use dadtainment_sdk::Color;

pub fn cream() -> Color {
    Color::srgb(1.0, 0.93, 0.82)
}
