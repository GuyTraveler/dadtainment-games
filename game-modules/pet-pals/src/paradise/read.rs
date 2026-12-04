//! Reading each player for Pet Paradise: the SDK's gesture library
//! (dadtainment_sdk::gestures) and its `Turning`, made into the paradise's
//! intents (sim.rs).
//!
//! | what                         | gesture   | the motion                               |
//! |------------------------------|-----------|------------------------------------------|
//! | walking                      | March     | marching or jogging on the spot          |
//! | steering                     | `Turning` | the body turned (never a lean)           |
//! | petting                      | Pat, Stroke | a hand bobbing, or sweeping along      |
//! | a treat                      | Offer     | a hand held out, still                   |
//! | fetch                        | Throw     | overhand, from beside the head           |
//! | the feather toy              | Wiggle    | a raised hand shaking                    |
//! | a cuddle                     | Hug       | arms open, then closed round the chest   |
//! | tickles                      | Tickle    | hands fluttering low                     |
//! | Pepper down from the tree    | ArmsUp    | both arms up high (never one: no salute) |
//! | coaxing Clover out           | Offer     | a treat held out at the burrow           |
//! | peas for the ducklings       | Scoop     | both hands low, lifted                   |
//! | tug with Biscuit             | Towel     | both hands together, side to side        |
//!
//! Each player listens only for what makes sense where they are (sim.rs
//! `listen`): marching anywhere; the care moves with an animal in front;
//! a discovery's own move beside it. While marching, the hands' moves are
//! ignored (the arms swing along), so walking up to an animal never pets
//! it by accident.

use dadtainment_sdk::{Body, Turning};

use super::sim::{Doing, Intent};
use crate::gesture::{Gesture, Reading, Recognizer};

pub struct Reader {
    pub rec: Recognizer,
    pub turning: Turning,
    listening: Vec<Gesture>,
    /// The last reading (for the bots' hands and the hints).
    pub last: Reading,
}

impl Default for Reader {
    fn default() -> Self {
        Self::new()
    }
}

impl Reader {
    pub fn new() -> Reader {
        let mut rec = Recognizer::new();
        rec.listen(&[Gesture::March]);
        Reader {
            rec,
            turning: Turning::new(),
            listening: vec![Gesture::March],
            last: Reading::default(),
        }
    }

    /// Listen only for these (the rhythms then compete only among them).
    pub fn listen(&mut self, gestures: &[Gesture]) {
        if self.listening != gestures {
            self.listening = gestures.to_vec();
            self.rec.listen(gestures);
        }
    }

    /// Facing the TV at a natural moment (the count-in): their neutral.
    pub fn calibrate(&mut self, body: &Body) {
        self.turning.calibrate(body);
        self.rec.calibrate(body);
    }

    /// One frame of a player (None while unseen).
    pub fn update(&mut self, body: Option<&Body>, dt: f32) -> Intent {
        let rd = *self.rec.update(body, dt);
        self.last = rd;
        let turn = match body {
            Some(b) => self.turning.update(b, dt),
            None => self.turning.value(),
        };
        let march = rd.get(Gesture::March);
        let mut doing: Option<Doing> = None;
        for &g in &self.listening {
            if g == Gesture::March {
                continue;
            }
            let s = rd.get(g);
            if !(s.active || s.fired) {
                continue;
            }
            let d = Doing {
                g,
                active: s.active,
                fired: s.fired,
                strength: s.strength,
                vigor: s.vigor,
                beat: s.beat,
            };
            // A moment that fires wins; else the strongest going on.
            let better = match doing {
                None => true,
                Some(o) => (d.fired && !o.fired) || (d.fired == o.fired && d.strength > o.strength),
            };
            if better {
                doing = Some(d);
            }
        }
        Intent {
            march: march.active,
            pace: if march.active {
                march.vigor.clamp(0.6, 2.0)
            } else {
                1.0
            },
            turn,
            doing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paradise::map::{self, Foot};
    use crate::paradise::sim::{CARE, FindKind, FindState, Mode, Sim};
    use dadtainment_sdk::Vec2;
    use dadtainment_sdk::gestures::synth::{Act, Condition, Idle, Performer, Size};

    /// The phone at sofa distance: 2 px of jitter on a 640x360 picture, the
    /// ultra-wide's distortion; a small child far off and a grown-up near.
    fn conditions() -> [Condition; 3] {
        [
            Condition {
                size: Size::SmallChild,
                near: false,
                jitter: 2.0,
                ..Condition::default()
            },
            Condition {
                size: Size::Child,
                near: false,
                jitter: 2.0,
                ..Condition::default()
            },
            Condition {
                size: Size::Adult,
                near: true,
                jitter: 2.0,
                ..Condition::default()
            },
        ]
    }

    /// A player in front of Peanut (or beside a discovery) doing `takes`
    /// of `g`, read through the paradise's reader into the paradise.
    fn perform(
        s: &mut Sim,
        cond: Condition,
        act: Act,
        takes: usize,
        seed: u64,
    ) -> (Reader, Vec<bool>) {
        let mut r = Reader::new();
        let dt = 1.0 / 30.0;
        let mut marching = Vec::new();
        for k in 0..takes {
            let mut p = Performer::new(cond, act, seed + k as u64 * 31);
            let mut t = 0.0;
            while t < p.length() {
                let b = p.pose(t);
                r.listen(&s.listen(0));
                let i = r.update(b.as_ref(), dt);
                marching.push(i.march);
                s.step(dt, &[(0, i)]);
                s.events.clear();
                t += dt;
            }
        }
        (r, marching)
    }

    fn with_peanut() -> Sim {
        let mut s = Sim::new(&[0]);
        s.walkers[0].pos = map::nearest_walkable(s.pals[3].pos + Vec2::new(0.0, 2.2), Foot::Person);
        s.walkers[0].heading = 0.0;
        s.pals[3].mode = Mode::With { slot: 0 };
        s.pals[3].pos = s.walkers[0].pos + Vec2::new(0.0, -1.15);
        s
    }

    #[test]
    fn each_care_move_reaches_the_animal_on_noisy_phone_poses() {
        for cond in conditions() {
            for g in CARE {
                let mut s = with_peanut();
                let start = s.walkers[0].pos;
                let takes = if g == Gesture::Throw { 3 } else { 2 };
                perform(&mut s, cond, Act::Gesture(g), takes, 40 + g as u64);
                let p = &s.pals[3];
                if g == Gesture::Throw {
                    // (Fetched and back, or still fetching.)
                    assert!(
                        p.friend > 0.3 || matches!(p.mode, Mode::Fetch { .. }),
                        "{:?} {g:?}: no fetch ({:?}, {})",
                        cond.size,
                        p.mode,
                        p.friend
                    );
                } else {
                    assert!(
                        p.met && p.friend > 0.25,
                        "{:?} near {} {g:?}: met {} friend {:.2}",
                        cond.size,
                        cond.near,
                        p.met,
                        p.friend
                    );
                }
                // Caring never walks them off.
                assert!(
                    s.walkers[0].pos.distance(start) < 1.0,
                    "{:?} {g:?}: walked {:.2}",
                    cond.size,
                    s.walkers[0].pos.distance(start)
                );
            }
        }
    }

    #[test]
    fn each_discovery_hears_its_own_move_on_noisy_phone_poses() {
        for cond in conditions() {
            for (kind, stand) in [
                (FindKind::Tree, map::KITTEN_TREE + Vec2::new(2.4, -0.6)),
                (FindKind::Burrow, map::BURROW + Vec2::new(-0.6, 2.3)),
                (FindKind::Nest, map::NEST + Vec2::new(1.8, -1.6)),
            ] {
                let mut s = Sim::new(&[0]);
                s.walkers[0].pos = stand;
                // A moment to see it, then its move.
                for _ in 0..10 {
                    s.step(1.0 / 30.0, &[(0, Intent::default())]);
                }
                let takes = if kind == FindKind::Nest { 3 } else { 2 };
                perform(
                    &mut s,
                    cond,
                    Act::Gesture(kind.gesture()),
                    takes,
                    70 + kind as u64,
                );
                assert_eq!(
                    s.finds[kind as usize].state,
                    FindState::Done,
                    "{:?} {kind:?}: {:.2}",
                    cond.size,
                    s.finds[kind as usize].progress
                );
            }
            // Biscuit's tug.
            let mut s = Sim::new(&[0]);
            s.walkers[0].pos =
                map::nearest_walkable(s.pals[0].pos + Vec2::new(0.0, 2.2), Foot::Person);
            s.pals[0].mode = Mode::With { slot: 0 };
            s.pals[0].pos = s.walkers[0].pos + Vec2::new(0.0, -1.15);
            s.step(1.0 / 30.0, &[(0, Intent::default())]);
            perform(&mut s, cond, Act::Gesture(Gesture::Towel), 3, 90);
            assert_eq!(
                s.finds[3].state,
                FindState::Done,
                "{:?} tug: {:.2}",
                cond.size,
                s.finds[3].progress
            );
        }
    }

    #[test]
    fn marching_walks_and_standing_or_caring_does_not() {
        for cond in conditions() {
            let mut s = Sim::new(&[0]);
            let start = s.walkers[0].pos;
            perform(&mut s, cond, Act::Gesture(Gesture::March), 2, 5);
            let walked = s.walkers[0].pos.distance(start);
            assert!(walked > 2.5, "{:?}: marching walked {walked:.2}", cond.size);
            // Standing, fidgeting, talking with the hands: nobody walks.
            for idle in [Idle::Still, Idle::Fidget, Idle::Talking] {
                let mut s = Sim::new(&[0]);
                let start = s.walkers[0].pos;
                perform(&mut s, cond, Act::Idle(idle), 1, 9);
                assert!(
                    s.walkers[0].pos.distance(start) < 0.5,
                    "{:?} {idle:?}: walked {:.2}",
                    cond.size,
                    s.walkers[0].pos.distance(start)
                );
            }
        }
    }
}
