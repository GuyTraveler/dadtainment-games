//! The trail to the temple: a chain of short scenes laid along the path in
//! metres (`s`, forward), walked at the family's own pace.
//!
//! Each region's trail (about 240 m) runs:
//! 1. **The way in:** a first danger (a wind face's gust, a swinging log, a
//!    crevasse), a cracked wall to find with the torch, a crumbling floor.
//! 2. **The fork:** the path splits round a rock spine and rejoins. Left:
//!    the **river** on a raft (paddle with your arms). Right: the region's
//!    set piece on foot (the vine over the gorge; a cracking rope bridge
//!    and a wall to climb; a cracking bridge and a zip-line).
//! 3. **The Pot Tumble:** a rumble builds, then an old storehouse's giant
//!    clay pots (a giant snowball in the snow) come hopping and rolling
//!    after you; they always stay behind, then tumble off the path.
//! 4. **The trolley:** old rails down to the temple; march to pump the
//!    trolley's lever (push the sled in the snow),
//!    turn your body at a switch to pick the track.
//! 5. **The seal:** the temple's door, opened by copying the poses carved
//!    on it.
//!
//! Every danger is a hold point: the path stops you at it and the danger
//! is shown first (the eyes glow, the floor cracks, a rumble and a
//! shadow), then you act (duck, jump, step aside). Nothing moves while you
//! stand still. The layout is the same every round (families learn it);
//! the relic trails vary a little by round.

use crate::gesture::Pose;
use crate::region::Region;

/// The fork's lanes: how far either side of the middle.
pub const LANE_X: f32 = 3.4;
/// The fork's paths bend apart (and back) over this many metres.
pub const FORK_BEND: f32 = 7.0;
/// A cart switch's tracks: this far apart, bending over this long.
pub const TRACK_X: f32 = 1.5;
pub const TRACK_BEND: f32 = 4.0;

/// Which path: the one trail, or the fork's left or right way.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lane {
    Main,
    Left,
    Right,
}

impl Lane {
    pub fn side(self) -> f32 {
        match self {
            Lane::Main => 0.0,
            Lane::Left => -1.0,
            Lane::Right => 1.0,
        }
    }

    /// An event on lane `self` is met by a party on `party`'s lane.
    pub fn meets(self, party: Lane) -> bool {
        self == Lane::Main || self == party
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// A crumbling floor over a pit: jump.
    Pit,
    /// Stone wind faces whose eyes glow and cheeks puff, then a gust of
    /// leaves, sand or snow across the path at head height: duck.
    Gust,
    /// A log (or a branch, or icicles) swinging back, then through: duck.
    Swing,
    /// A rumble and a shadow on this side (-1 left, 1 right): step to the
    /// other side before it lands.
    Rock { side: f32 },
    /// A trail of `n` relics over `len` metres (`high`: over a pit, caught
    /// in the leap), `x` across from the lane's middle (0: a gentle weave).
    Relics {
        n: u32,
        len: f32,
        high: bool,
        x: f32,
    },
    /// A cracked wall on this side: lift the torch near it to find the
    /// alcove behind.
    Secret { side: f32 },
    /// The path splits round a rock spine for `len` metres (`hint`: the
    /// way the guide light suggests).
    Fork { len: f32, hint: Lane },
    /// The river: a raft for `len` metres; paddle.
    Raft { len: f32 },
    /// A gap with a vine over it: arms up to grab and swing.
    Vine { gap: f32 },
    /// A wall across the path: climb hand over hand, up and over.
    Climb { height: f32 },
    /// A zip-line over a gap: arms up to hold on.
    Zip { len: f32 },
    /// A rope bridge: its planks crack and fall behind you as you cross.
    Bridge { len: f32 },
    /// The chase (the Pot Tumble, or the snowball): a rumble from here,
    /// following you for `len` metres.
    Tumble { len: f32 },
    /// The ride on the rails (the pump trolley, or the sled): `len`
    /// metres; march to pump it along.
    Trolley { len: f32 },
    /// A switch on the cart's rails: two tracks for `len` metres.
    Switch { len: f32 },
    /// The temple's door, sealed: copy the carved poses.
    Seal([Pose; 2]),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Event {
    pub s: f32,
    pub kind: Kind,
    pub lane: Lane,
}

impl Event {
    /// How far along the path it takes.
    pub fn len(&self) -> f32 {
        match self.kind {
            Kind::Pit => 2.4,
            Kind::Gust | Kind::Swing | Kind::Rock { .. } | Kind::Secret { .. } | Kind::Seal(_) => {
                2.0
            }
            Kind::Relics { len, .. }
            | Kind::Fork { len, .. }
            | Kind::Raft { len }
            | Kind::Zip { len }
            | Kind::Bridge { len }
            | Kind::Tumble { len }
            | Kind::Trolley { len }
            | Kind::Switch { len } => len,
            Kind::Vine { gap } => gap,
            Kind::Climb { .. } => 2.5,
        }
    }

    /// A danger met at a hold point (duck, jump, step aside).
    pub fn is_hazard(&self) -> bool {
        matches!(
            self.kind,
            Kind::Pit | Kind::Gust | Kind::Swing | Kind::Rock { .. }
        )
    }
}

#[derive(Clone)]
pub struct Course {
    pub region: Region,
    pub events: Vec<Event>,
    /// The seal (the door), and the temple's front just beyond it.
    pub door_at: f32,
    pub temple_at: f32,
    /// The fork: where it starts and ends.
    pub fork: (f32, f32),
    /// The waterfall beside the vine's gorge (the jungle).
    pub falls_at: Option<f32>,
}

/// A small deterministic random source (an LCG, like the other games).
#[derive(Clone, Debug)]
pub struct Rand(pub u32);

impl Rand {
    pub fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
    pub fn r(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
}

fn ev(s: f32, kind: Kind) -> Event {
    Event {
        s,
        kind,
        lane: Lane::Main,
    }
}

fn on(lane: Lane, s: f32, kind: Kind) -> Event {
    Event { s, kind, lane }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Course {
    /// The region's trail; `round` varies the relic trails.
    pub fn new(region: Region, round: u32) -> Course {
        use Lane::{Left as L, Right as R};
        let (mut e, seed) = match region {
            Region::Jungle => (
                vec![
                    ev(28.0, Kind::Gust),
                    ev(40.0, Kind::Secret { side: 1.0 }),
                    ev(52.0, Kind::Pit),
                    ev(62.0, Kind::Fork { len: 58.0, hint: L }),
                    on(L, 68.0, Kind::Raft { len: 42.0 }),
                    on(L, 88.0, Kind::Swing),
                    on(R, 72.0, Kind::Rock { side: 1.0 }),
                    on(R, 84.0, Kind::Vine { gap: 16.0 }),
                    ev(130.0, Kind::Tumble { len: 42.0 }),
                    ev(152.0, Kind::Pit),
                    ev(182.0, Kind::Trolley { len: 52.0 }),
                    ev(192.0, Kind::Switch { len: 14.0 }),
                    ev(214.0, Kind::Switch { len: 14.0 }),
                    ev(244.0, Kind::Seal([Pose::Wide, Pose::ArmsUp])),
                ],
                7,
            ),
            Region::Desert => (
                vec![
                    ev(26.0, Kind::Swing),
                    ev(38.0, Kind::Rock { side: -1.0 }),
                    ev(48.0, Kind::Secret { side: -1.0 }),
                    ev(58.0, Kind::Fork { len: 60.0, hint: L }),
                    on(L, 64.0, Kind::Raft { len: 44.0 }),
                    on(L, 84.0, Kind::Gust),
                    on(R, 66.0, Kind::Bridge { len: 22.0 }),
                    on(R, 98.0, Kind::Climb { height: 3.6 }),
                    ev(126.0, Kind::Pit),
                    ev(136.0, Kind::Tumble { len: 42.0 }),
                    ev(158.0, Kind::Rock { side: 1.0 }),
                    ev(186.0, Kind::Trolley { len: 52.0 }),
                    ev(196.0, Kind::Switch { len: 14.0 }),
                    ev(218.0, Kind::Switch { len: 14.0 }),
                    ev(248.0, Kind::Seal([Pose::ArmsUp, Pose::Crouch])),
                ],
                11,
            ),
            Region::Snow => (
                vec![
                    ev(24.0, Kind::Pit),
                    ev(38.0, Kind::Gust),
                    ev(50.0, Kind::Secret { side: 1.0 }),
                    ev(58.0, Kind::Fork { len: 60.0, hint: L }),
                    on(L, 64.0, Kind::Raft { len: 44.0 }),
                    on(L, 82.0, Kind::Rock { side: -1.0 }),
                    on(R, 64.0, Kind::Bridge { len: 20.0 }),
                    on(R, 92.0, Kind::Zip { len: 18.0 }),
                    ev(126.0, Kind::Swing),
                    ev(136.0, Kind::Tumble { len: 42.0 }),
                    ev(158.0, Kind::Pit),
                    ev(186.0, Kind::Trolley { len: 52.0 }),
                    ev(196.0, Kind::Switch { len: 14.0 }),
                    ev(218.0, Kind::Switch { len: 14.0 }),
                    ev(248.0, Kind::Seal([Pose::Crouch, Pose::Wide])),
                ],
                23,
            ),
        };
        let door_at = e
            .iter()
            .find(|x| matches!(x.kind, Kind::Seal(_)))
            .map_or(240.0, |x| x.s);
        let fork = e
            .iter()
            .find_map(|x| {
                if let Kind::Fork { len, .. } = x.kind {
                    Some((x.s, x.s + len))
                } else {
                    None
                }
            })
            .unwrap_or((0.0, 0.0));
        let falls_at = e.iter().find_map(|x| {
            if let Kind::Vine { gap } = x.kind {
                Some(x.s + gap * 0.5)
            } else {
                None
            }
        });

        // Relic trails: in the open stretches of each lane, never on a
        // danger or a set piece; one floating over each pit (caught in the
        // leap); on one track of each cart switch.
        let mut r = Rand(1013 + round * 77 + seed);
        let blocks: Vec<Event> = e.clone();
        let busy = |lane: Lane, s: f32| {
            blocks.iter().any(|o| {
                let reach = match o.kind {
                    Kind::Fork { .. }
                    | Kind::Trolley { .. }
                    | Kind::Tumble { .. }
                    | Kind::Switch { .. } => return false,
                    Kind::Raft { .. } | Kind::Bridge { .. } => 0.0,
                    _ => 6.0,
                };
                (o.lane == lane || o.lane == Lane::Main || lane == Lane::Main)
                    && s > o.s - reach
                    && s < o.s + o.len() + reach
            })
        };
        let mut relics = Vec::new();
        for (lane, a, b) in [
            (Lane::Main, 8.0, fork.0 - 4.0),
            (L, fork.0 + FORK_BEND, fork.1 - FORK_BEND),
            (R, fork.0 + FORK_BEND, fork.1 - FORK_BEND),
            (Lane::Main, fork.1 + 2.0, door_at - 70.0),
        ] {
            let mut s = a;
            while s < b - 5.0 {
                if busy(lane, s) {
                    s += 1.0;
                    continue;
                }
                let mut len = r.r(7.0, 12.0).min(b - s);
                while len > 0.0 && busy(lane, s + len) {
                    len -= 1.0;
                }
                if len >= 5.0 {
                    relics.push(on(
                        lane,
                        s,
                        Kind::Relics {
                            n: (len / 2.4) as u32 + 1,
                            len,
                            high: false,
                            x: 0.0,
                        },
                    ));
                }
                s += len + r.r(5.0, 9.0);
            }
        }
        for o in &blocks {
            match o.kind {
                Kind::Pit => relics.push(on(
                    o.lane,
                    o.s - 0.2,
                    Kind::Relics {
                        n: 1,
                        len: 1.0,
                        high: true,
                        x: 0.0,
                    },
                )),
                Kind::Switch { len } => {
                    let side = if r.f() < 0.5 { -1.0 } else { 1.0 };
                    relics.push(ev(
                        o.s + TRACK_BEND,
                        Kind::Relics {
                            n: 4,
                            len: len - TRACK_BEND * 2.0,
                            high: false,
                            x: side * TRACK_X,
                        },
                    ));
                }
                _ => {}
            }
        }
        e.extend(relics);
        e.sort_by(|a, b| a.s.total_cmp(&b.s));
        Course {
            region,
            events: e,
            door_at,
            temple_at: door_at + 45.0,
            fork,
            falls_at,
        }
    }

    /// How far the fork's lanes are bent apart at s (0 outside, 1 within).
    pub fn fork_open(&self, s: f32) -> f32 {
        let (a, b) = self.fork;
        if b <= a {
            return 0.0;
        }
        smooth(a, a + FORK_BEND, s) * (1.0 - smooth(b - FORK_BEND, b, s))
    }

    /// The middle of a lane across the path at s.
    pub fn lane_x(&self, lane: Lane, s: f32) -> f32 {
        lane.side() * LANE_X * self.fork_open(s)
    }

    /// The cart's switch at s (with how far the tracks are apart, 0..1).
    pub fn switch_at(&self, s: f32) -> Option<(usize, f32)> {
        self.events
            .iter()
            .enumerate()
            .find_map(|(k, e)| match e.kind {
                Kind::Switch { len } if s > e.s - 0.5 && s < e.s + len + 0.5 => Some((
                    k,
                    smooth(e.s, e.s + TRACK_BEND, s)
                        * (1.0 - smooth(e.s + len - TRACK_BEND, e.s + len, s)),
                )),
                _ => None,
            })
    }

    /// Relics on the whole course (the tests check there are plenty).
    #[cfg(test)]
    pub fn relic_count(&self) -> u32 {
        self.events
            .iter()
            .map(|e| {
                if let Kind::Relics { n, .. } = e.kind {
                    n
                } else {
                    0
                }
            })
            .sum()
    }

    /// The first event of a kind.
    pub fn find(&self, f: impl Fn(&Kind) -> bool) -> Option<Event> {
        self.events.iter().copied().find(|e| f(&e.kind))
    }

    /// The first event of a kind (with its index).
    #[cfg(test)]
    pub fn find_k(&self, f: impl Fn(&Kind) -> bool) -> Option<(usize, Event)> {
        self.events
            .iter()
            .copied()
            .enumerate()
            .find(|(_, e)| f(&e.kind))
    }
}

/// Where a relic of a weaving trail sits across its lane.
pub fn relic_x(s: f32) -> f32 {
    0.7 * (s * 0.11).sin()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_region_has_its_scenes_in_order() {
        for region in Region::ALL {
            let c = Course::new(region, 0);
            let first = |f: &dyn Fn(&Kind) -> bool| {
                c.events
                    .iter()
                    .position(|e| f(&e.kind))
                    .unwrap_or_else(|| panic!("{region:?} lacks a scene"))
            };
            let fork = first(&|k| matches!(k, Kind::Fork { .. }));
            let tumble = first(&|k| matches!(k, Kind::Tumble { .. }));
            let cart = first(&|k| matches!(k, Kind::Trolley { .. }));
            let seal = first(&|k| matches!(k, Kind::Seal(_)));
            assert!(fork < tumble && tumble < cart && cart < seal, "{region:?}");
            assert!(matches!(
                c.events.last().map(|e| e.kind),
                Some(Kind::Seal(_))
            ));
            // A raft on the left way, a set piece on the right.
            assert!(
                c.events
                    .iter()
                    .any(|e| e.lane == Lane::Left && matches!(e.kind, Kind::Raft { .. }))
            );
            assert!(c.events.iter().any(|e| e.lane == Lane::Right
                && matches!(
                    e.kind,
                    Kind::Vine { .. } | Kind::Zip { .. } | Kind::Climb { .. }
                )));
            // Each region has all three dangers and a secret.
            for f in [
                |k: &Kind| *k == Kind::Pit,
                |k: &Kind| matches!(k, Kind::Gust | Kind::Swing),
                |k: &Kind| matches!(k, Kind::Rock { .. }),
                |k: &Kind| matches!(k, Kind::Secret { .. }),
            ] {
                assert!(c.events.iter().any(|e| f(&e.kind)), "{region:?}");
            }
        }
    }

    #[test]
    fn the_forks_lanes_stay_inside_the_fork() {
        for region in Region::ALL {
            let c = Course::new(region, 0);
            for e in c.events.iter().filter(|e| e.lane != Lane::Main) {
                assert!(
                    e.s >= c.fork.0 + FORK_BEND - 2.0 && e.s + e.len() <= c.fork.1 - 2.0,
                    "{region:?}: {:?} at {} outside the fork {:?}",
                    e.kind,
                    e.s,
                    c.fork
                );
            }
            assert_eq!(c.lane_x(Lane::Left, c.fork.0 - 1.0), 0.0);
            assert!((c.lane_x(Lane::Right, (c.fork.0 + c.fork.1) * 0.5) - LANE_X).abs() < 1e-4);
        }
    }

    #[test]
    fn relic_trails_never_sit_on_a_danger() {
        for region in Region::ALL {
            let c = Course::new(region, 1);
            for e in &c.events {
                if let Kind::Relics {
                    len,
                    high: false,
                    x: 0.0,
                    ..
                } = e.kind
                {
                    for o in c
                        .events
                        .iter()
                        .filter(|o| o.is_hazard() && o.lane.meets(e.lane) && e.lane.meets(o.lane))
                    {
                        assert!(
                            e.s + len <= o.s - 5.0 || e.s >= o.s + o.len() + 5.0,
                            "{region:?}: trail at {} over {:?} at {}",
                            e.s,
                            o.kind,
                            o.s
                        );
                    }
                }
            }
            assert!(
                c.relic_count() > 20,
                "{region:?}: {} relics",
                c.relic_count()
            );
        }
    }

    #[test]
    fn the_layout_is_the_same_every_round_but_the_relics_vary() {
        let (a, b) = (
            Course::new(Region::Desert, 0),
            Course::new(Region::Desert, 1),
        );
        let fixed = |c: &Course| {
            c.events
                .iter()
                .filter(|e| !matches!(e.kind, Kind::Relics { .. }))
                .map(|e| e.s)
                .collect::<Vec<_>>()
        };
        assert_eq!(fixed(&a), fixed(&b));
        let rel = |c: &Course| {
            c.events
                .iter()
                .filter(|e| matches!(e.kind, Kind::Relics { high: false, .. }))
                .map(|e| (e.s, e.len()))
                .collect::<Vec<_>>()
        };
        assert_ne!(rel(&a), rel(&b));
    }
}
