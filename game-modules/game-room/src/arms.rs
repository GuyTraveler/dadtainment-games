//! A player's arms as the camera sees them, for hoops.rs and golf.rs: each
//! hand in torso lengths (TL) from the middle of the shoulders, y up, so a
//! small child near the TV and a grown-up at the back read the same
//! (docs/GESTURES.md, "Normalise by body scale"). The hands are an
//! unordered pair to the readers (the pose model swaps the wrists now and
//! then), so nothing here depends on which is which.

use dadtainment_sdk::{Body, Vec2, landmark as lm};

#[derive(Clone, Copy, Debug)]
pub struct Arms {
    /// Each hand (left, right as labelled), TL from the shoulders' middle,
    /// y up; None when unseen.
    pub hands: [Option<Vec2>; 2],
    /// The shoulders' middle (world units) and world units per TL.
    pub mid: Vec2,
    pub torso: f32,
}

impl Arms {
    /// Both hands, when both are seen.
    pub fn both(&self) -> Option<[Vec2; 2]> {
        Some([self.hands[0]?, self.hands[1]?])
    }

    /// A point in TL back to world units (the autoplay bots' reach).
    pub fn to_world(&self, p: Vec2) -> Vec2 {
        self.mid + p * self.torso
    }
}

/// The arms of `b`, if its shoulders are seen: the torso from the hips
/// when they're seen, else from the shoulders' width (a small child's
/// hips are often below the picture).
pub fn read(b: &Body) -> Option<Arms> {
    let (ls, rs) = (b.joint(lm::LEFT_SHOULDER)?, b.joint(lm::RIGHT_SHOULDER)?);
    let mid = (ls + rs) * 0.5;
    let width = ls.distance(rs);
    let torso = match (b.joint(lm::LEFT_HIP), b.joint(lm::RIGHT_HIP)) {
        (Some(l), Some(r)) => mid.distance((l + r) * 0.5).max(width * 1.1),
        _ => width * 1.5,
    };
    if torso < 1.0 {
        return None;
    }
    let hand = |i: usize| b.joint(i).map(|w| (w - mid) / torso);
    Some(Arms {
        hands: [hand(lm::LEFT_WRIST), hand(lm::RIGHT_WRIST)],
        mid,
        torso,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{TORSO, body, person};

    #[test]
    fn hands_are_in_torso_lengths_from_the_shoulders() {
        // The shoulders are a torso over the hips (screen y 0): a hand at
        // 1.3 torsos is 0.3 TL over them.
        let j = person(
            100.0,
            0.0,
            [Some(Vec2::new(100.0 - 50.0, 1.3 * TORSO)), None],
            None,
        );
        let a = read(&body(j)).unwrap();
        assert!((a.torso - TORSO).abs() < 0.1 * TORSO, "{}", a.torso);
        let h = a.hands[0].unwrap();
        assert!((h.y - 0.3).abs() < 0.05, "{h}");
        // A hand hanging by the side is well below the shoulders.
        assert!(a.hands[1].unwrap().y < -0.8);
    }
}
