//! Steering in the temple by a bodily turn (not a lean): each player's
//! turn from the SDK's `Turning` (their own neutral, smoothed, a dead
//! zone), and the group's vote from everyone's turns.
//!
//! The group's turn is the average of everyone seen (the mirror's turn
//! with two playing). The game seats at most two, whose junction votes are
//! their own turns (temple.rs); the average would steer a bigger group, so
//! one person turning alone moves it a quarter of the way with four (the
//! test below keeps that rule).

/// The group's turn: everyone's averaged (0 with nobody seen).
pub fn group_turn(turns: &[f32]) -> f32 {
    if turns.is_empty() {
        return 0.0;
    }
    turns.iter().sum::<f32>() / turns.len() as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::region::Region;
    use crate::temple::{Explore, Maze, RoomKind};
    use dadtainment_sdk::protocol::LANDMARKS;
    use dadtainment_sdk::{Body, Turning, landmark as lm};

    /// Gaussian noise from a fixed-seed LCG.
    struct Noise(u32);
    impl Noise {
        fn u(&mut self) -> f32 {
            self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((self.0 >> 8) as f32 + 0.5) / (1u32 << 24) as f32
        }
        fn gauss(&mut self, s: f32) -> f32 {
            let (a, b) = (self.u(), self.u());
            (-2.0 * a.ln()).sqrt() * (std::f32::consts::TAU * b).cos() * s
        }
    }

    /// A player turned `deg` to their own right, at the phone's scale: a
    /// grown-up's torso ~190 world units at the sofa (`scale` per metre),
    /// a child's ~90; the camera's jitter (`jitter` units a joint) and its
    /// visibility noise; the far side seen less as it turns away. `bob`:
    /// marching on the spot (the body rising and falling, knees lifting).
    fn pose(deg: f32, scale: f32, wide: f32, jitter: f32, bob: f32, n: &mut Noise) -> Body {
        let a = deg.to_radians();
        let points: [(usize, [f32; 3]); 15] = [
            (lm::NOSE, [0.0, 1.62, 0.11]),
            (lm::LEFT_EAR, [-0.075, 1.64, 0.0]),
            (lm::RIGHT_EAR, [0.075, 1.64, 0.0]),
            (lm::LEFT_SHOULDER, [-wide, 1.42, 0.0]),
            (lm::RIGHT_SHOULDER, [wide, 1.42, 0.0]),
            (lm::LEFT_ELBOW, [-wide - 0.05, 1.15, 0.0]),
            (lm::RIGHT_ELBOW, [wide + 0.05, 1.15, 0.0]),
            (lm::LEFT_WRIST, [-wide - 0.03, 0.9, 0.05]),
            (lm::RIGHT_WRIST, [wide + 0.03, 0.9, 0.05]),
            (lm::LEFT_HIP, [-wide * 0.65, 0.92, 0.0]),
            (lm::RIGHT_HIP, [wide * 0.65, 0.92, 0.0]),
            (lm::LEFT_KNEE, [-wide * 0.6, 0.5 + bob.max(0.0) * 0.2, 0.02]),
            (
                lm::RIGHT_KNEE,
                [wide * 0.6, 0.5 + (-bob).max(0.0) * 0.2, 0.02],
            ),
            (lm::LEFT_ANKLE, [-wide * 0.6, 0.08, 0.0]),
            (lm::RIGHT_ANKLE, [wide * 0.6, 0.08, 0.0]),
        ];
        let mut joints = [[0.0f32; 3]; LANDMARKS];
        for (i, [x, y, z]) in points {
            let (xr, zr) = (x * a.cos() + z * a.sin(), -x * a.sin() + z * a.cos());
            let vis = (0.95 + zr.min(0.0) * 6.0 + n.gauss(0.12)).clamp(0.0, 1.0);
            let y = y + bob.abs() * 0.03;
            joints[i] = [
                xr * scale + n.gauss(jitter),
                (y - 1.2) * scale + n.gauss(jitter),
                vis,
            ];
        }
        Body::from_joints(0, joints)
    }

    /// The phone at the sofa: ~1.5 units of jitter on a 190-unit torso,
    /// poses at ~27 Hz (held between, as the core does), read at 30 fps.
    const JITTER: f32 = 1.5;
    const DT: f32 = 1.0 / 30.0;

    /// Feeds `secs` of a player's poses to their Turning: the last value.
    fn hold(
        t: &mut Turning,
        secs: f32,
        deg: f32,
        scale: f32,
        wide: f32,
        march: bool,
        n: &mut Noise,
    ) -> f32 {
        let mut v = 0.0;
        let mut b = pose(deg, scale, wide, JITTER, 0.0, n);
        let mut next = 0.0;
        let mut time = 0.0;
        while time < secs {
            if time >= next {
                let bob = if march {
                    (time * std::f32::consts::TAU * 0.9).sin()
                } else {
                    0.0
                };
                b = pose(deg, scale, wide, JITTER, bob, n);
                next += 1.0 / 27.0;
            }
            v = t.update(&b, DT);
            time += DT;
        }
        v
    }

    #[test]
    fn a_marching_family_facing_the_tv_votes_straight_on() {
        let mut n = Noise(5);
        let mut players: Vec<(Turning, f32, f32)> = vec![
            (Turning::new(), 380.0, 0.2),
            (Turning::new(), 360.0, 0.19),
            (Turning::new(), 180.0, 0.15),
            (Turning::new(), 170.0, 0.14),
        ];
        for (t, s, w) in &mut players {
            hold(t, 1.5, 0.0, *s, *w, true, &mut n);
        }
        let mut worst: f32 = 0.0;
        for _ in 0..20 {
            let turns: Vec<f32> = players
                .iter_mut()
                .map(|(t, s, w)| hold(t, 0.1, 0.0, *s, *w, true, &mut n))
                .collect();
            worst = worst.max(group_turn(&turns).abs());
        }
        assert!(worst < 0.2, "facing the TV read as a turn of {worst}");
    }

    #[test]
    fn a_family_turning_picks_that_side_at_a_junction() {
        let mut e = Explore::new(Maze::new(Region::Jungle), &[0]);
        e.revealed.iter_mut().for_each(|r| *r = true);
        let m = &e.maze;
        // A junction with a left and a right exit.
        let room = (1..m.rooms.len()).find(|&r| {
            m.rooms[r].kind == RoomKind::Junction
                && m.rooms[r].exits.iter().any(|&h| m.side_of(r, h) < 0.0)
                && m.rooms[r].exits.iter().any(|&h| m.side_of(r, h) > 0.0)
        });
        let Some(room) = room else { return };
        let exit = |side: f32| {
            m.rooms[room]
                .exits
                .iter()
                .copied()
                .find(|&h| m.side_of(room, h) == side)
        };
        for (deg, side) in [(40.0f32, 1.0f32), (-40.0, -1.0)] {
            let mut n = Noise(9);
            let mut players: Vec<(Turning, f32, f32)> =
                vec![(Turning::new(), 380.0, 0.2), (Turning::new(), 180.0, 0.15)];
            for (t, s, w) in &mut players {
                hold(t, 1.5, 0.0, *s, *w, true, &mut n);
            }
            // Both turn about 40 degrees while marching: within a second
            // the vote is that side's exit, and it holds.
            let mut picks = Vec::new();
            for _ in 0..20 {
                let turns: Vec<f32> = players
                    .iter_mut()
                    .map(|(t, s, w)| hold(t, 0.1, deg, *s, *w, true, &mut n))
                    .collect();
                picks.push(e.vote(room, group_turn(&turns), picks.last().copied().flatten()));
            }
            assert!(
                picks[10..].iter().all(|p| *p == exit(side)),
                "{deg}: {picks:?}"
            );
            // No pick is ever the other side.
            assert!(!picks.contains(&exit(-side)), "{deg}: {picks:?}");
        }
    }

    #[test]
    fn one_player_turning_alone_does_not_steer_four() {
        let mut e = Explore::new(Maze::new(Region::Desert), &[0]);
        e.revealed.iter_mut().for_each(|r| *r = true);
        let m = &e.maze;
        let mut n = Noise(13);
        let mut players: Vec<Turning> = (0..4).map(|_| Turning::new()).collect();
        for t in &mut players {
            hold(t, 1.5, 0.0, 300.0, 0.18, true, &mut n);
        }
        for room in 1..m.rooms.len() {
            if m.rooms[room].kind != RoomKind::Junction {
                continue;
            }
            let turns: Vec<f32> = players
                .iter_mut()
                .enumerate()
                .map(|(i, t)| {
                    hold(
                        t,
                        1.0,
                        if i == 0 { 45.0 } else { 0.0 },
                        300.0,
                        0.18,
                        true,
                        &mut n,
                    )
                })
                .collect();
            let g = group_turn(&turns);
            assert!(g.abs() < 0.35, "{g}");
            if let Some(h) = e.vote(room, g, None) {
                assert_eq!(
                    m.side_of(room, h),
                    0.0,
                    "one turned player steered the group"
                );
            }
        }
    }

    #[test]
    fn nobody_seen_is_no_turn() {
        assert_eq!(group_turn(&[]), 0.0);
        assert!((group_turn(&[1.0, 0.0, 0.0, -0.2]) - 0.2).abs() < 1e-6);
    }
}
