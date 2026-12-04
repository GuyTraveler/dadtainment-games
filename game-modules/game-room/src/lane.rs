//! The bowlers' view of their lane, as the swing reader uses it: where a
//! lane's foul line is on screen and how many pixels a metre is there, so
//! where a bowler stands (their hips on the camera's picture) is a board
//! across their lane. One lane in the middle of the screen when everyone
//! bowls on it (a bowler alone, on any seat), or two side by side, one in
//! front of each side (Red left, Blue right), the lone lane
//! sliding under its bowlers as they move ([`View`]).
//!
//! (The lanes are drawn in 3D now: world.rs and alley3d.rs. This is the
//! same mapping the 2D lanes were drawn with, so the controls are the
//! same.)

use dadtainment_sdk::Vec2;

use crate::physics::WALL;

/// The far end of the lane as the view maps it (the back of the pit).
pub const FAR: f32 = 19.7;
/// The next lane over, centre to centre (m).
pub const PITCH: f32 = 2.0 * WALL + 0.2;

/// The camera down the lanes: a true pinhole, level, a few metres behind
/// the bowlers (who stand at the foul line), so the lane runs long and
/// narrow up the screen, 60 ft (18.29 m) to the head pin, the pins small
/// near the top. Screen x and y both go with 1/(d + cam), so straight
/// lines on the lane (its edges, boards, gutters, a ball's line) stay
/// straight on screen and meet at one vanishing point.
///
/// Two layouts: one bowler (or bowlers sharing one lane) gets a single
/// lane in the middle of the screen, a little closer; two lanes side by
/// side have the camera between them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct View {
    /// Pixels per metre at the foul line.
    pub px: f32,
    /// The camera's distance behind the foul line (m).
    cam: f32,
    /// The foul line's and the back of the pit's heights on screen.
    y_near: f32,
    y_far: f32,
    /// One lane (else two, side by side).
    pub solo: bool,
    /// The whole picture slid sideways (px): one lane sits under where its
    /// bowlers stand.
    pub shift: f32,
}

/// One lane, full screen.
pub const SOLO: View = View {
    px: 720.0,
    cam: 5.5,
    y_near: -440.0,
    y_far: 238.0,
    solo: true,
    shift: 0.0,
};
/// Two lanes, a bowler (or two) on each.
pub const DUO: View = View {
    px: 560.0,
    cam: 5.5,
    y_near: -440.0,
    y_far: 238.0,
    solo: false,
    shift: 0.0,
};

impl View {
    /// The same view slid `shift` px sideways.
    pub fn slid(self, shift: f32) -> View {
        View { shift, ..self }
    }

    /// How far a lone lane can slide and still show whole (its gutters
    /// inside the screen at the foul line), for a screen `half` px wide
    /// either side.
    pub fn slide_room(&self, half: f32) -> f32 {
        (half - WALL * self.px).max(0.0)
    }

    /// The middle of lane `side` (0 left, 1 right; alone: the middle), m
    /// across the house.
    pub fn centre(&self, side: usize) -> f32 {
        if self.solo {
            0.0
        } else {
            (side as f32 - 0.5) * PITCH
        }
    }

    /// The bowler's lane's foul line on screen, for reading where the ball
    /// leaves the hand.
    pub fn line(&self, side: usize) -> crate::swing::Line {
        let cx = self.centre(side);
        crate::swing::Line {
            centre_x: self.proj(cx, 0.0).x,
            px: self.px,
        }
    }

    /// How much smaller something is at `d` than at the foul line.
    pub fn scale(&self, d: f32) -> f32 {
        self.cam / (d + self.cam)
    }

    /// How far up the screen `d` is, 0 at the foul line to 1 at `FAR`: the
    /// same 1/(d + cam) as the width (an earlier blend with a linear
    /// spacing bent every line along the lane into a curve: the lane
    /// looked like it dipped).
    fn depth(&self, d: f32) -> f32 {
        (1.0 - self.scale(d)) / (1.0 - self.scale(FAR))
    }

    /// A point on the lane (x across the house, d down it) on screen.
    pub fn proj(&self, x: f32, d: f32) -> Vec2 {
        Vec2::new(
            self.shift + x * self.px * self.scale(d),
            self.y_near + (self.y_far - self.y_near) * self.depth(d),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lone_lane_slides_whole_and_its_line_moves_with_it() {
        let half = 960.0;
        let room = SOLO.slide_room(half);
        assert!(room > 0.0 && room < half);
        let slid = SOLO.slid(200.0);
        assert!((slid.line(0).centre_x - 200.0).abs() < 1e-3);
        // Two lanes: each foul line's middle out in its own half.
        assert!(DUO.line(0).centre_x < -300.0 && DUO.line(1).centre_x > 300.0);
    }
}
