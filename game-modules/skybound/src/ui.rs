//! Skybound's chips and cards: moonlit glass with a teal-to-violet rim.
//! (No buttons: the title and the end start with the core's ready check.)

use dadtainment_sdk::{Color, Shape, Vec2, mix};

pub fn moon_teal() -> Color {
    Color::srgb(0.45, 0.95, 0.95)
}

pub fn glass() -> (Color, Color) {
    (
        Color::srgba(0.06, 0.1, 0.2, 0.9),
        Color::srgba(0.02, 0.03, 0.08, 0.94),
    )
}

/// A flat, faint strip behind a picture legend (the title's four moves):
/// no rim and no raised edge, so nothing in it looks like a button.
pub fn legend_strip(size: Vec2) -> Shape {
    let mut s = Shape::new();
    let c = Color::srgba(0.02, 0.04, 0.1, 0.45);
    s.rounded_rect(Vec2::ZERO, size, 10.0, c, c);
    s
}

/// A rounded glass panel (HUD chips, the end screen's card).
pub fn panel(size: Vec2, rim: Color) -> Shape {
    let mut s = Shape::new();
    let r = (size.y * 0.5).min(40.0);
    s.rounded_rect(
        Vec2::ZERO,
        size + Vec2::splat(6.0),
        r + 3.0,
        rim.with_alpha(0.9),
        mix(rim, Color::BLACK, 0.4).with_alpha(0.9),
    );
    let (top, bottom) = glass();
    s.rounded_rect(Vec2::ZERO, size, r, top, bottom);
    s
}
