//! The puzzles: physical, short, and every one solvable by one player.
//!
//! - **The seal** (the temple's door): copy the poses carved on it, one
//!   after the other (arms up in a V, arms out wide, crouching low).
//! - **The torch switch** (a sealed door in the dark): lift your torch
//!   (raise a hand) and its light finds the hidden switch.
//! - **The mirror** (the treasure's door): turn your body and the statue's
//!   mirror turns with you; aim the sunbeam at the door's gem.
//!
//! With two (or more) playing, anyone may solve it and everyone may help:
//! anyone's pose counts, anyone's torch, and the mirror follows the turns
//! of everyone turning, averaged (someone facing the TV never holds it
//! back). Nothing ever needs two people.
//!
//! Never stuck: after [`HINT_AFTER`] a hint says exactly what to do, and
//! after [`HELP_AFTER`] the puzzle quietly solves itself.

use crate::gesture::{Pose, ema};

/// The hint shows after this long, and the puzzle solves itself after this.
pub const HINT_AFTER: f32 = 15.0;
pub const HELP_AFTER: f32 = 30.0;
/// A pose held this long counts.
const POSE_HOLD: f32 = 0.8;
/// The torch held up this long (in all) finds the switch.
const TORCH_HOLD: f32 = 1.0;
/// The mirror: degrees of turn for a full body turn (Turning 1.0); on
/// target within this many degrees, held this long.
pub const MIRROR_RANGE: f32 = 70.0;
pub const MIRROR_TOL: f32 = 9.0;
const MIRROR_HOLD: f32 = 1.0;
/// A turn smaller than this is someone facing the TV (not helping).
const TURN_DEAD: f32 = 0.12;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// The poses carved on the seal, in order.
    Seal([Pose; 2]),
    /// The hidden switch in the dark.
    Torch,
    /// The mirror's angle (degrees, + to the right) that sends the beam to
    /// the gem.
    Mirror { target: f32 },
}

/// What the players are doing, together.
#[derive(Clone, Debug, Default)]
pub struct Input {
    /// Everyone's pose now.
    pub poses: Vec<Option<Pose>>,
    /// Anyone's torch is up.
    pub torch: bool,
    /// Everyone's turn (Turning: -1 .. 1).
    pub turns: Vec<f32>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cue {
    /// A pose on the seal was matched (which).
    PoseDone(usize),
    /// The torch's light found the switch.
    SwitchFound,
    /// The beam reached the gem.
    BeamOn,
    Solved,
}

#[derive(Clone, Debug)]
pub struct Puzzle {
    pub kind: Kind,
    pub t: f32,
    /// The seal: poses done so far.
    pub stage: usize,
    /// Progress towards the current step (seconds held).
    pub hold: f32,
    /// The mirror's angle now (degrees).
    pub angle: f32,
    pub solved: bool,
    /// It solved itself (no praise for anyone, just the door).
    pub helped: bool,
}

impl Puzzle {
    pub fn new(kind: Kind) -> Puzzle {
        Puzzle {
            kind,
            t: 0.0,
            stage: 0,
            hold: 0.0,
            angle: 0.0,
            solved: false,
            helped: false,
        }
    }

    /// The hint is showing.
    pub fn hint(&self) -> bool {
        self.t > HINT_AFTER && !self.solved
    }

    /// The pose the seal asks for now.
    pub fn pose(&self) -> Option<Pose> {
        match self.kind {
            Kind::Seal(p) => p.get(self.stage).copied(),
            _ => None,
        }
    }

    /// The mirror's turn from everyone turning (those facing the TV left
    /// out), averaged.
    pub fn mirror_turn(turns: &[f32]) -> f32 {
        let active: Vec<f32> = turns
            .iter()
            .copied()
            .filter(|t| t.abs() > TURN_DEAD)
            .collect();
        if active.is_empty() {
            0.0
        } else {
            active.iter().sum::<f32>() / active.len() as f32
        }
    }

    /// One frame. True once solved.
    pub fn step(&mut self, inp: &Input, dt: f32, cues: &mut Vec<Cue>) -> bool {
        if self.solved {
            return true;
        }
        self.t += dt;
        let helping = self.t > HELP_AFTER;
        match self.kind {
            Kind::Seal(poses) => {
                let want = poses[self.stage.min(poses.len() - 1)];
                let held = inp.poses.iter().any(|p| *p == Some(want));
                // Help: the seal glows through its poses on its own.
                self.hold = if held || helping {
                    self.hold + dt
                } else {
                    (self.hold - dt * 2.0).max(0.0)
                };
                if self.hold
                    >= if helping && !held {
                        POSE_HOLD * 1.5
                    } else {
                        POSE_HOLD
                    }
                {
                    cues.push(Cue::PoseDone(self.stage));
                    self.stage += 1;
                    self.hold = 0.0;
                    if self.stage >= poses.len() {
                        self.finish(helping && !held, cues);
                    }
                }
            }
            Kind::Torch => {
                if inp.torch || helping {
                    self.hold += dt;
                }
                if self.hold >= TORCH_HOLD {
                    cues.push(Cue::SwitchFound);
                    self.finish(helping && !inp.torch, cues);
                }
            }
            Kind::Mirror { target } => {
                let want = if helping {
                    target
                } else {
                    Self::mirror_turn(&inp.turns) * MIRROR_RANGE
                };
                self.angle = ema(
                    self.angle,
                    want.clamp(-MIRROR_RANGE, MIRROR_RANGE),
                    dt,
                    if helping { 0.8 } else { 0.3 },
                );
                let on = (self.angle - target).abs() < MIRROR_TOL;
                if on && self.hold == 0.0 {
                    cues.push(Cue::BeamOn);
                }
                self.hold = if on { self.hold + dt } else { 0.0 };
                if self.hold >= MIRROR_HOLD {
                    self.finish(helping, cues);
                }
            }
        }
        self.solved
    }

    fn finish(&mut self, helped: bool, cues: &mut Vec<Cue>) {
        self.solved = true;
        self.helped = helped;
        cues.push(Cue::Solved);
    }

    /// 0..1: how far through (the seal's glyphs, the torch's search, the
    /// beam on the gem).
    pub fn progress(&self) -> f32 {
        match self.kind {
            Kind::Seal(p) => {
                ((self.stage as f32 + self.hold / POSE_HOLD) / p.len() as f32).min(1.0)
            }
            Kind::Torch => (self.hold / TORCH_HOLD).min(1.0),
            Kind::Mirror { .. } => (self.hold / MIRROR_HOLD).min(1.0),
        }
    }

    /// What a bot does to solve it (the autopilot): the pose, the torch,
    /// or the turn towards the target.
    pub fn bot(&self) -> (Option<Pose>, bool, f32) {
        match self.kind {
            Kind::Seal(_) => (self.pose(), false, 0.0),
            Kind::Torch => (None, true, 0.0),
            Kind::Mirror { target } => (None, false, target / MIRROR_RANGE),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 30.0;

    fn run(p: &mut Puzzle, secs: f32, inp: impl Fn(&Puzzle) -> Input) -> (Option<f32>, Vec<Cue>) {
        let mut cues = Vec::new();
        let mut t = 0.0;
        while t < secs {
            let i = inp(p);
            t += DT;
            if p.step(&i, DT, &mut cues) {
                return (Some(t), cues);
            }
        }
        (None, cues)
    }

    fn kinds() -> [Kind; 3] {
        [
            Kind::Seal([Pose::Wide, Pose::ArmsUp]),
            Kind::Torch,
            Kind::Mirror { target: 30.0 },
        ]
    }

    /// One player doing it alone solves every puzzle in a few seconds.
    #[test]
    fn one_player_solves_each_puzzle_quickly() {
        for k in kinds() {
            let mut p = Puzzle::new(k);
            let (t, cues) = run(&mut p, 20.0, |p| {
                let (pose, torch, turn) = p.bot();
                Input {
                    poses: vec![pose],
                    torch,
                    turns: vec![turn],
                }
            });
            let t = t.unwrap_or_else(|| panic!("{k:?} not solved"));
            assert!(t < 5.0, "{k:?}: {t} s");
            assert!(!p.helped && cues.contains(&Cue::Solved));
        }
    }

    /// Two playing: one does it while the other stands facing the TV.
    #[test]
    fn either_of_two_solves_it_alone() {
        for k in kinds() {
            let mut p = Puzzle::new(k);
            let (t, _) = run(&mut p, 20.0, |p| {
                let (pose, torch, turn) = p.bot();
                Input {
                    poses: vec![None, pose],
                    torch,
                    turns: vec![0.0, turn],
                }
            });
            assert!(t.is_some_and(|t| t < 5.0), "{k:?}: {t:?}");
        }
    }

    /// Nobody doing anything: the hint at 15 s, solved by itself at about
    /// 30 s.
    #[test]
    fn every_puzzle_hints_then_solves_itself() {
        for k in kinds() {
            let mut p = Puzzle::new(k);
            let (t, _) = run(&mut p, HINT_AFTER + 0.5, |_| Input {
                poses: vec![None, None],
                torch: false,
                turns: vec![0.0, 0.0],
            });
            assert!(t.is_none() && p.hint(), "{k:?}");
            let (t, _) = run(&mut p, 20.0, |_| Input {
                poses: vec![None, None],
                torch: false,
                turns: vec![0.0, 0.0],
            });
            let total = HINT_AFTER + 0.5 + t.unwrap_or_else(|| panic!("{k:?} never solved itself"));
            assert!((30.0..36.0).contains(&total), "{k:?}: {total} s");
            assert!(p.helped);
        }
    }

    #[test]
    fn the_mirror_averages_those_turning() {
        assert_eq!(
            Puzzle::mirror_turn(&[0.0, 0.5]),
            0.5,
            "someone facing the TV doesn't hold it back"
        );
        assert!((Puzzle::mirror_turn(&[0.6, 0.2]) - 0.4).abs() < 1e-5);
        // Turning the wrong way keeps it off the gem.
        let mut p = Puzzle::new(Kind::Mirror { target: 30.0 });
        let (t, _) = run(&mut p, 10.0, |_| Input {
            turns: vec![-0.5],
            ..Input::default()
        });
        assert!(t.is_none());
    }

    #[test]
    fn a_wrong_pose_does_not_open_the_seal() {
        let mut p = Puzzle::new(Kind::Seal([Pose::Crouch, Pose::Wide]));
        let (t, _) = run(&mut p, 10.0, |_| Input {
            poses: vec![Some(Pose::ArmsUp)],
            ..Input::default()
        });
        assert!(t.is_none() && p.stage == 0);
    }
}
