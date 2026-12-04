//! Small drawing helpers for the 2D tools (props.rs): how lit a point on
//! a soft round form is (the light from the window, above and to the
//! left, a little in front), and soft drawn curves. (The animals' fur is
//! 3D: pets3d.rs and assets/shaders/fur.wgsl.)

use dadtainment_sdk::{Color, Shape, Vec2};

use crate::paint::*;

/// The light's direction (towards it): up, to the left, a little in front.
const LIGHT: [f32; 3] = [-0.42, 0.62, 0.66];

/// How lit a point is on a soft round form over the ellipse `radii` round
/// `c` (0.35 in its shade to 1 facing the light).
pub fn form_light(p: Vec2, c: Vec2, radii: Vec2) -> f32 {
    let d = (p - c) / radii;
    let r2 = d.length_squared().min(1.0);
    let n = [d.x, d.y, (1.0 - r2).sqrt()];
    let len = (LIGHT[0] * LIGHT[0] + LIGHT[1] * LIGHT[1] + LIGHT[2] * LIGHT[2]).sqrt();
    let l = ((n[0] * LIGHT[0] + n[1] * LIGHT[1] + n[2] * LIGHT[2]) / len).max(0.0);
    0.35 + 0.65 * l
}

/// A drawn curve (a mouth, a whisker, a stripe): soft at the edges.
pub fn curve(s: &mut Shape, pts: &[Vec2], width: f32, color: Color) {
    let path = smooth(pts, 5);
    soft_line(s, &path, width, width * 0.6, color);
}
