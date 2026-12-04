//! A mech in the city: where it is, which way it faces, how it walks, and
//! what its punches and slams hit (the rules; world.rs draws it).
//!
//! A mech is ~16 m tall and heavy: its speed eases in and out over half a
//! second, it turns at most ~50 degrees a second, and its feet come down
//! on a stride clock (a stomp each step, which knocks small props over).
//! A punch lands a moment after it's thrown (the arm swings first), a kick
//! as the leg reaches out (forward or to the side, the pilot's own leg,
//! mirrored), a slam once the arms come down.

use dadtainment_sdk::Vec2;
use dadtainment_sdk::scene3d::Vec3;

use crate::city::{City, Event};
use crate::gesture::{Intent, ema};

pub const RADIUS: f32 = 4.0;
/// Two mechs' centres stay at least this far apart (shoulders are 6.3 m
/// across, and the arms swing out past them).
pub const MECH_GAP: f32 = 11.0;
/// Walking speed at a comfortable march (drive 0.8 -> ~5 m/s).
pub const MAX_SPEED: f32 = 6.2;
const TURN_RATE: f32 = 0.9;
/// Metres per step (one foot coming down).
pub const STEP_LEN: f32 = 4.2;
/// The arm's swing before the fist lands; the slam's fall.
pub const PUNCH_LAND: f32 = 0.16;
pub const PUNCH_ANIM: f32 = 0.55;
pub const SLAM_LAND: f32 = 0.32;
pub const SLAM_ANIM: f32 = 0.9;
pub const SLAM_RADIUS: f32 = 22.0;
/// A kick: the leg's swing out, the whole move, and where the foot lands
/// (metres from the mech's centre: ahead, or out to the side) and what it
/// reaches round there.
pub const KICK_LAND: f32 = 0.2;
pub const KICK_ANIM: f32 = 0.65;
const KICK_AHEAD: f32 = 7.5;
const KICK_SIDE: f32 = 7.0;
pub const KICK_RADIUS: f32 = 4.5;
const KICK_STRENGTH: f32 = 1.2;
/// A punch reaches this far in front, at about shoulder height.
const REACH: f32 = 9.5;
const SHOULDER_Y: f32 = 11.5;
/// Two pilots stay within this of each other (one shared camera): beyond
/// it, walking further away slows to a stop.
pub const LEASH: f32 = 50.0;
const FOOT_GAP: f32 = 1.7;

/// Something the screen and the sound want to know about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    /// A foot came down here (world x, z), this hard (0..1).
    Stomp {
        slot: usize,
        at: Vec2,
        weight: f32,
    },
    /// A punch landed on nothing (a swing in the air).
    Whiff {
        slot: usize,
    },
    Slam {
        slot: usize,
        at: Vec2,
    },
    /// A kick's foot landed here (on something, or a swing in the air).
    Kick {
        slot: usize,
        at: Vec2,
        hit: bool,
    },
}

#[derive(Clone, Debug)]
pub struct Mech {
    pub slot: usize,
    pub pos: Vec2,
    /// 0: facing -z (into the screen at the start); positive turns right.
    pub yaw: f32,
    pub speed: f32,
    /// Steps taken (fractional): its fraction is the stride's phase.
    pub stride: f32,
    /// Time since each arm's punch was thrown (left, right), and how high.
    pub punch: [Option<(f32, f32)>; 2],
    pub slam: Option<f32>,
    /// Time since each leg's kick (left, right), and whether it goes out
    /// to the side.
    pub kick: [Option<(f32, bool)>; 2],
    /// Punches and kicks landed on something.
    pub hits: u32,
    /// The moves this pilot used (thrown, landed or not): punches, kicks
    /// and slams. Only for the results' title of their own most-used move;
    /// never shown as counts.
    pub punches: u32,
    pub kicks: u32,
    pub slams: u32,
}

impl Mech {
    pub fn new(slot: usize, pos: Vec2, yaw: f32) -> Mech {
        Mech {
            slot,
            pos,
            yaw,
            speed: 0.0,
            stride: 0.0,
            punch: [None; 2],
            slam: None,
            kick: [None; 2],
            hits: 0,
            punches: 0,
            kicks: 0,
            slams: 0,
        }
    }

    /// The way it faces (x, z).
    pub fn forward(&self) -> Vec2 {
        Vec2::new(self.yaw.sin(), -self.yaw.cos())
    }

    pub fn right(&self) -> Vec2 {
        Vec2::new(self.yaw.cos(), self.yaw.sin())
    }

    pub fn world(&self, local: Vec3) -> Vec3 {
        let (f, r) = (self.forward(), self.right());
        let p = self.pos + r * local.x - f * local.z;
        Vec3::new(p.x, local.y, p.y)
    }

    /// One frame: walk, turn, throw. `other` is the other mech's position
    /// (the leash, and not walking through each other).
    pub fn step(
        &mut self,
        it: &Intent,
        dt: f32,
        city: &mut City,
        other: Option<Vec2>,
        events: &mut Vec<Event>,
        cues: &mut Vec<Cue>,
    ) {
        // Turning: quicker when standing (a turn on the spot), heavy always.
        let rate = TURN_RATE * (1.0 - 0.35 * (self.speed / MAX_SPEED).min(1.0));
        self.yaw += it.turn * rate * dt;
        // Walking: eases in and out (a slam or a punch slows it a little).
        let busy = self.slam.is_some() as u8 as f32 * 0.7
            + self.punch.iter().flatten().count() as f32 * 0.15
            + self.kick.iter().flatten().count() as f32 * 0.6;
        let mut want = it.drive.clamp(0.0, 1.2) * MAX_SPEED * (1.0 - busy.min(0.8));
        if let Some(o) = other {
            let d = self.pos - o;
            let ahead = self.pos + self.forward() * 2.0;
            if d.length() > LEASH && (ahead - o).length() > d.length() {
                want *= (1.0 - (d.length() - LEASH) / 10.0).clamp(0.0, 1.0);
            }
        }
        self.speed = ema(
            self.speed,
            want,
            dt,
            if want > self.speed { 0.45 } else { 0.35 },
        );
        let before = self.pos;
        self.pos += self.forward() * self.speed * dt;
        // Bump into buildings (pushed out, a light knock), and the other mech.
        let moving = self.speed > 0.8;
        let push = city.bump(self.pos, RADIUS, moving, self.slot, events);
        self.pos += push;
        // The other mech: kept a mech's full span away (arms and shoulders
        // included, not just its body), so the two never pass into each
        // other. Only the one walking is held back, so nothing jitters.
        if let Some(o) = other {
            let d = self.pos - o;
            if d.length() < MECH_GAP {
                self.pos = o + d.normalize_or(Vec2::X) * MECH_GAP;
            }
        }
        self.pos = City::clamp(self.pos);
        // The stride follows the ground actually covered.
        let covered = (self.pos - before).length();
        let prev = self.stride;
        self.stride += covered / STEP_LEN;
        if self.stride.floor() > prev.floor() {
            let side = if (self.stride.floor() as i64) % 2 == 0 {
                -1.0
            } else {
                1.0
            };
            let at = self.pos + self.right() * side * FOOT_GAP + self.forward() * 1.0;
            let weight = (self.speed / MAX_SPEED).clamp(0.3, 1.0);
            city.stomp(at, 2.2, events);
            cues.push(Cue::Stomp {
                slot: self.slot,
                at,
                weight,
            });
        }
        // Throws.
        for (arm, ev) in [(0usize, it.punch_left), (1, it.punch_right)] {
            if let Some(h) = ev {
                if self.punch[arm].is_none() && self.slam.is_none() {
                    self.punch[arm] = Some((0.0, h));
                }
            }
        }
        if it.slam && self.slam.is_none() {
            self.slam = Some(0.0);
            self.punch = [None; 2];
        }
        // One kick at a time (the other leg stands).
        for (leg, ev) in [(0usize, it.kick_left), (1, it.kick_right)] {
            if let Some(sideways) = ev {
                if self.kick.iter().all(|k| k.is_none()) && self.slam.is_none() {
                    self.kick[leg] = Some((0.0, sideways));
                }
            }
        }
        for leg in 0..2 {
            if let Some((t, sideways)) = self.kick[leg] {
                let t2 = t + dt;
                if t < KICK_LAND && t2 >= KICK_LAND {
                    self.land_kick(leg, sideways, city, events, cues);
                }
                self.kick[leg] = (t2 < KICK_ANIM).then_some((t2, sideways));
            }
        }
        for arm in 0..2 {
            if let Some((t, h)) = self.punch[arm] {
                let t2 = t + dt;
                if t < PUNCH_LAND && t2 >= PUNCH_LAND {
                    self.land_punch(arm, h, city, events, cues);
                }
                self.punch[arm] = (t2 < PUNCH_ANIM).then_some((t2, h));
            }
        }
        if let Some(t) = self.slam {
            let t2 = t + dt;
            if t < SLAM_LAND && t2 >= SLAM_LAND {
                let at = self.pos + self.forward() * 4.0;
                self.slams += 1;
                city.slam(at, SLAM_RADIUS, self.slot, events);
                cues.push(Cue::Slam {
                    slot: self.slot,
                    at,
                });
            }
            self.slam = (t2 < SLAM_ANIM).then_some(t2);
        }
    }

    /// Where a punch from this arm lands (world), at this height (-1..1).
    pub fn fist_point(&self, arm: usize, h: f32) -> Vec3 {
        let side = if arm == 0 { -1.0 } else { 1.0 };
        self.world(Vec3::new(side * 2.2, SHOULDER_Y + h * 4.0, -REACH))
    }

    /// Where a kick from this leg lands (x, z): ahead, or out to its side.
    pub fn kick_point(&self, leg: usize, sideways: bool) -> Vec2 {
        let side = if leg == 0 { -1.0 } else { 1.0 };
        let p = if sideways {
            self.world(Vec3::new(side * KICK_SIDE, 0.0, -1.0))
        } else {
            self.world(Vec3::new(side * 1.6, 0.0, -KICK_AHEAD))
        };
        Vec2::new(p.x, p.z)
    }

    /// The foot lands: the lowest floors of whatever building it reaches
    /// take a hit, and every prop round the foot goes over.
    fn land_kick(
        &mut self,
        leg: usize,
        sideways: bool,
        city: &mut City,
        events: &mut Vec<Event>,
        cues: &mut Vec<Cue>,
    ) {
        let at = self.kick_point(leg, sideways);
        let before = events.len();
        let hit = city.kick(at, KICK_RADIUS, KICK_STRENGTH, self.slot, events);
        let props = events[before..]
            .iter()
            .any(|e| matches!(e, Event::PropKnocked { .. }));
        if hit {
            self.hits += 1;
        }
        self.kicks += 1;
        cues.push(Cue::Kick {
            slot: self.slot,
            at,
            hit: hit || props,
        });
    }

    fn land_punch(
        &mut self,
        arm: usize,
        h: f32,
        city: &mut City,
        events: &mut Vec<Event>,
        cues: &mut Vec<Cue>,
    ) {
        let at = self.fist_point(arm, h);
        self.punches += 1;
        match city.nearest(Vec2::new(at.x, at.z), 3.5) {
            Some(b) => {
                // The fist lands on the wall facing the mech.
                let bl = &city.buildings[b];
                let p2 = Vec2::new(at.x, at.z);
                let inside = bl.closest(p2);
                let y = at.y.min(bl.height() - 1.0).max(1.0);
                self.hits += 1;
                city.hit(b, Vec3::new(inside.x, y, inside.y), 1.0, self.slot, events);
            }
            None => cues.push(Cue::Whiff { slot: self.slot }),
        }
    }
}

/// Whether the core's pause pose (hands on the head) may pause now: only
/// while a slam is actually under way is it held off (arms coming down from
/// over the head pass by it). Raised arms alone never block it; the core's
/// own check ignores raised arms and cheering.
pub fn pause_allowed(mechs: &[Mech]) -> bool {
    mechs.iter().all(|m| m.slam.is_none())
}

/// The autopilot (DAD_AUTOPLAY): walk to the nearest old building to itself
/// and the group (in the finale, one of the old works), face it, punch
/// with alternate arms, slam now and then.
#[derive(Clone, Debug, Default)]
pub struct Autopilot {
    t: f32,
    next_punch: f32,
    arm: bool,
    next_slam: f32,
    moves: u32,
    /// For a desktop test (`apart=1`): in the finale, go for this one of
    /// the old works first (two pilots walking apart, to see the split).
    pub prefer: Option<crate::city::Works>,
}

impl Autopilot {
    pub fn intent(
        &mut self,
        m: &Mech,
        city: &City,
        group: Vec2,
        old_works_only: bool,
        dt: f32,
    ) -> Intent {
        self.t += dt;
        let pick = |prefer: Option<crate::city::Works>| {
            city.buildings
                .iter()
                .filter(|b| {
                    b.breakable()
                        && b.old_works().is_some() == old_works_only
                        && (prefer.is_none() || b.old_works() == prefer)
                })
                .min_by(|a, b| {
                    let near =
                        |x: &crate::city::Building| x.distance(m.pos) + 1.5 * x.distance(group);
                    near(a).total_cmp(&near(b))
                })
        };
        let target = if old_works_only && self.prefer.is_some() {
            pick(self.prefer).or_else(|| pick(None))
        } else {
            pick(None)
        };
        let Some(b) = target else {
            return Intent::default();
        };
        let mut to = b.pos - m.pos;
        // (Two pilots: the group's centre isn't this mech.)
        if b.old_works().is_some() && b.distance(m.pos) > 15.0 && group.distance(m.pos) > 1.0 {
            // Two pilots side by side on the big old works: each heads a
            // little to its own side, so neither stands behind the other
            // (and faces it squarely once there, so its punches land).
            let side = if m.slot == 0 { -1.0 } else { 1.0 };
            to += Vec2::new(-to.y, to.x).normalize_or_zero() * side * b.half.min_element() * 0.6;
        }
        let want = to.x.atan2(-to.y);
        let mut err = want - m.yaw;
        while err > std::f32::consts::PI {
            err -= std::f32::consts::TAU;
        }
        while err < -std::f32::consts::PI {
            err += std::f32::consts::TAU;
        }
        let dist = b.distance(m.pos);
        let mut it = Intent {
            turn: (err * 2.0).clamp(-1.0, 1.0),
            ..Intent::default()
        };
        if dist > REACH - 2.5 {
            it.drive = if err.abs() < 0.6 { 0.85 } else { 0.25 };
        } else if err.abs() < 0.35 && self.t >= self.next_punch {
            self.next_punch = self.t + 0.55;
            self.arm = !self.arm;
            self.moves += 1;
            if self.t >= self.next_slam && self.t > 8.0 {
                self.next_slam = self.t + 7.0;
                it.slam = true;
            } else if self.moves % 4 == 3 {
                // Now and then a kick at the building's foot.
                if self.arm {
                    it.kick_left = Some(false)
                } else {
                    it.kick_right = Some(false)
                }
            } else if self.arm {
                it.punch_left = Some(0.2);
            } else {
                it.punch_right = Some(-0.1);
            }
        }
        it
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::{Kind, Stage};

    fn walk(m: &mut Mech, city: &mut City, it: Intent, secs: f32) -> (Vec<Event>, Vec<Cue>) {
        let (mut ev, mut cues) = (vec![], vec![]);
        for _ in 0..(secs * 30.0) as usize {
            m.step(&it, 1.0 / 30.0, city, None, &mut ev, &mut cues);
            city.step(1.0 / 30.0, &mut ev);
        }
        (ev, cues)
    }

    #[test]
    fn marching_walks_forward_and_stomps_each_step() {
        let mut city = City::new(1, 1);
        let mut m = Mech::new(0, Vec2::ZERO, 0.0);
        let (_, cues) = walk(
            &mut m,
            &mut city,
            Intent {
                drive: 0.8,
                ..Intent::default()
            },
            4.0,
        );
        assert!(m.pos.y < -12.0 && m.pos.x.abs() < 0.1, "{:?}", m.pos);
        let stomps = cues
            .iter()
            .filter(|c| matches!(c, Cue::Stomp { .. }))
            .count();
        assert!((3..=6).contains(&stomps), "{stomps} stomps");
    }

    #[test]
    fn it_eases_in_and_turns_slowly() {
        let mut city = City::new(1, 1);
        let mut m = Mech::new(0, Vec2::ZERO, 0.0);
        walk(
            &mut m,
            &mut city,
            Intent {
                drive: 1.0,
                ..Intent::default()
            },
            0.2,
        );
        assert!(m.speed < MAX_SPEED * 0.5, "heavy: {}", m.speed);
        walk(
            &mut m,
            &mut city,
            Intent {
                turn: 1.0,
                ..Intent::default()
            },
            1.0,
        );
        assert!(m.yaw > 0.4 && m.yaw < 1.0, "yaw {}", m.yaw);
    }

    #[test]
    fn it_never_walks_through_a_building_or_out_of_town() {
        let mut city = City::new(1, 1);
        let mut m = Mech::new(0, Vec2::ZERO, 0.0);
        // Walk the long way straight on, then everywhere.
        for yaw in [0.0f32, 1.0, 2.5, 4.0] {
            m.yaw = yaw;
            walk(
                &mut m,
                &mut city,
                Intent {
                    drive: 1.2,
                    ..Intent::default()
                },
                20.0,
            );
            assert!(m.pos.x.abs() <= 150.0 && m.pos.y.abs() <= 150.0);
            for b in city.buildings.iter().filter(|b| b.floors > 0) {
                assert!(b.distance(m.pos) > RADIUS * 0.5, "inside {:?}", b.pos);
            }
        }
    }

    #[test]
    fn a_punch_in_front_of_a_building_hits_it() {
        let mut city = City::new(1, 1);
        let b = city
            .buildings
            .iter()
            .position(|b| b.kind == Kind::Condemned)
            .unwrap();
        let bl = &city.buildings[b];
        // Stand in front of its +z face, facing it (-z).
        let mut m = Mech::new(0, bl.pos + Vec2::new(0.0, bl.half.y + 7.0), 0.0);
        let (ev, cues) = walk(
            &mut m,
            &mut city,
            Intent {
                punch_right: Some(0.0),
                ..Intent::default()
            },
            0.6,
        );
        assert!(
            ev.iter()
                .any(|e| matches!(e, Event::Hit { b: x, .. } if *x == b)),
            "{ev:?}"
        );
        assert!(!cues.iter().any(|c| matches!(c, Cue::Whiff { .. })));
    }

    #[test]
    fn a_punch_at_nothing_whiffs() {
        let mut city = City::new(1, 1);
        // The middle of a crossing.
        let mut m = Mech::new(0, Vec2::ZERO, 0.785);
        let (ev, cues) = walk(
            &mut m,
            &mut city,
            Intent {
                punch_left: Some(0.0),
                ..Intent::default()
            },
            0.6,
        );
        assert!(!ev.iter().any(|e| matches!(e, Event::Hit { .. })));
        assert!(cues.iter().any(|c| matches!(c, Cue::Whiff { .. })));
    }

    /// A mech in front of an old building's +z face, facing it.
    fn before_old(city: &City, gap: f32) -> (usize, Mech) {
        let b = city
            .buildings
            .iter()
            .position(|b| b.kind == Kind::Condemned)
            .unwrap();
        let bl = &city.buildings[b];
        (
            b,
            Mech::new(0, bl.pos + Vec2::new(0.0, bl.half.y + gap), 0.0),
        )
    }

    #[test]
    fn a_forward_kick_damages_the_building_in_front() {
        let mut city = City::new(1, 1);
        let (b, mut m) = before_old(&city, 6.0);
        let (ev, cues) = walk(
            &mut m,
            &mut city,
            Intent {
                kick_right: Some(false),
                ..Intent::default()
            },
            0.8,
        );
        assert!(
            ev.iter()
                .any(|e| matches!(e, Event::Hit { b: x, floor: 0, .. } if *x == b)),
            "{ev:?}"
        );
        assert!(
            cues.iter()
                .any(|c| matches!(c, Cue::Kick { hit: true, .. }))
        );
        assert!(city.buildings[b].damaged() && m.kicks == 1);
    }

    #[test]
    fn every_punch_thrown_counts_for_the_pilots_title_landed_or_not() {
        // On a building: one punch, one landed.
        let mut city = City::new(1, 1);
        let (_, mut m) = before_old(&city, 7.0);
        walk(
            &mut m,
            &mut city,
            Intent {
                punch_right: Some(0.0),
                ..Intent::default()
            },
            0.6,
        );
        assert_eq!((m.punches, m.kicks, m.slams), (1, 0, 0));
        // At thin air (a whiff): still a punch used.
        let mut city = City::new(1, 1);
        let mut m = Mech::new(0, Vec2::new(0.0, 140.0), std::f32::consts::PI);
        let (_, cues) = walk(
            &mut m,
            &mut city,
            Intent {
                punch_right: Some(0.0),
                ..Intent::default()
            },
            0.6,
        );
        if cues.iter().any(|c| matches!(c, Cue::Whiff { .. })) {
            assert_eq!(m.punches, 1);
        }
    }

    #[test]
    fn a_side_kick_reaches_beside_not_ahead() {
        let mut city = City::new(1, 1);
        let b = city
            .buildings
            .iter()
            .position(|b| b.kind == Kind::Condemned)
            .unwrap();
        let bl = city.buildings[b].clone();
        // Standing beside its +x face, facing along it (-z): the building
        // is on the mech's left, and the left leg kicks out sideways into it.
        let mut m = Mech::new(0, bl.pos + Vec2::new(bl.half.x + 5.0, 0.0), 0.0);
        let (ev, _) = walk(
            &mut m,
            &mut city,
            Intent {
                kick_left: Some(true),
                ..Intent::default()
            },
            0.8,
        );
        assert!(
            ev.iter()
                .any(|e| matches!(e, Event::Hit { b: x, .. } if *x == b))
        );
        // The right leg kicking out to the other side hits nothing there.
        let mut city = City::new(1, 1);
        let mut m = Mech::new(0, bl.pos + Vec2::new(bl.half.x + 5.0, 0.0), 0.0);
        let (ev, _) = walk(
            &mut m,
            &mut city,
            Intent {
                kick_right: Some(true),
                ..Intent::default()
            },
            0.8,
        );
        assert!(
            !ev.iter()
                .any(|e| matches!(e, Event::Hit { b: x, .. } if *x == b))
        );
    }

    #[test]
    fn a_kick_knocks_over_the_props_round_the_foot() {
        let mut city = City::new(1, 1);
        // A mech one kick away from a parked car, facing it.
        let car = city
            .props
            .iter()
            .position(|p| p.kind == crate::city::PropKind::Car)
            .unwrap();
        let at = city.props[car].pos;
        let mut m = Mech::new(0, at + Vec2::new(-1.6, 7.5), 0.0);
        let (ev, cues) = walk(
            &mut m,
            &mut city,
            Intent {
                kick_right: Some(false),
                ..Intent::default()
            },
            0.8,
        );
        assert!(
            ev.iter()
                .any(|e| matches!(e, Event::PropKnocked { p, .. } if *p == car)),
            "{ev:?}"
        );
        assert!(
            cues.iter()
                .any(|c| matches!(c, Cue::Kick { hit: true, .. }))
        );
    }

    #[test]
    fn one_kick_at_a_time_and_the_mech_slows_for_it() {
        let mut city = City::new(1, 1);
        let mut m = Mech::new(0, Vec2::new(0.0, 70.0), 0.0);
        walk(
            &mut m,
            &mut city,
            Intent {
                drive: 1.0,
                ..Intent::default()
            },
            2.0,
        );
        let fast = m.speed;
        let (mut ev, mut cues) = (vec![], vec![]);
        m.step(
            &Intent {
                drive: 1.0,
                kick_left: Some(false),
                kick_right: Some(false),
                ..Intent::default()
            },
            1.0 / 30.0,
            &mut city,
            None,
            &mut ev,
            &mut cues,
        );
        assert_eq!(m.kick.iter().flatten().count(), 1);
        walk(
            &mut m,
            &mut city,
            Intent {
                drive: 1.0,
                ..Intent::default()
            },
            0.3,
        );
        assert!(m.speed < fast * 0.8, "{} vs {fast}", m.speed);
    }

    #[test]
    fn hands_on_the_head_leave_the_pause_free() {
        use crate::gesture::Reader;
        use crate::gesture::tests::{PHONE_HZ, PHONE_NOISE, Stance, play};
        // The pause pose held: no slam starts, so the pause stays allowed
        // every frame (Mech City no longer turns it off for raised arms).
        let mut r = Reader::default();
        let mut city = City::new(1, 1);
        let mut m = Mech::new(0, Vec2::new(0.0, 70.0), 0.0);
        let (mut ev, mut cues) = (vec![], vec![]);
        for k in 0..90 {
            let t = k as f32 / 30.0;
            let pose = |_: f32| Stance {
                wrist_l: Some((50.0, 135.0)),
                wrist_r: Some((-50.0, 135.0)),
                ..Stance::default()
            };
            play(&mut r, 1.0 / 30.0, PHONE_HZ, PHONE_NOISE, pose);
            m.step(&r.intent(), 1.0 / 30.0, &mut city, None, &mut ev, &mut cues);
            assert!(
                pause_allowed(std::slice::from_ref(&m)),
                "blocked at {t:.2} s"
            );
        }
        // During a real slam it is held off, then free again.
        m.step(
            &Intent {
                slam: true,
                ..Intent::default()
            },
            1.0 / 30.0,
            &mut city,
            None,
            &mut ev,
            &mut cues,
        );
        assert!(!pause_allowed(std::slice::from_ref(&m)));
        walk(&mut m, &mut city, Intent::default(), 1.0);
        assert!(pause_allowed(std::slice::from_ref(&m)));
    }

    #[test]
    fn two_mechs_walking_into_each_other_never_overlap_or_jitter() {
        let mut city = City::new(1, 2);
        // Face to face on the avenue, both marching on.
        let mut a = Mech::new(0, Vec2::new(0.0, 60.0), 0.0);
        let mut b = Mech::new(1, Vec2::new(0.5, 20.0), std::f32::consts::PI);
        let go = Intent {
            drive: 1.0,
            ..Intent::default()
        };
        let (mut ev, mut cues) = (vec![], vec![]);
        let mut last = (a.pos, b.pos);
        let mut flips = 0;
        let mut prev_step = Vec2::ZERO;
        for _ in 0..(8.0 * 30.0) as usize {
            let pb = b.pos;
            a.step(&go, 1.0 / 30.0, &mut city, Some(pb), &mut ev, &mut cues);
            let pa = a.pos;
            b.step(&go, 1.0 / 30.0, &mut city, Some(pa), &mut ev, &mut cues);
            assert!(
                (a.pos - b.pos).length() > MECH_GAP - 0.01,
                "{:?} {:?}",
                a.pos,
                b.pos
            );
            // A's motion never reverses back and forth (no jitter).
            let step = a.pos - last.0;
            if step.dot(prev_step) < -1e-4 {
                flips += 1;
            }
            if step.length() > 1e-4 {
                prev_step = step;
            }
            last = (a.pos, b.pos);
        }
        assert!(flips <= 1, "{flips} reversals");
    }

    #[test]
    fn two_mechs_stay_within_the_leash() {
        let mut city = City::new(1, 2);
        let mut a = Mech::new(0, Vec2::new(-5.0, 0.0), 0.0);
        let mut b = Mech::new(1, Vec2::new(5.0, 0.0), std::f32::consts::PI);
        let (mut ev, mut cues) = (vec![], vec![]);
        let go = Intent {
            drive: 1.0,
            ..Intent::default()
        };
        for _ in 0..(40.0 * 30.0) as usize {
            let pb = b.pos;
            a.step(&go, 1.0 / 30.0, &mut city, Some(pb), &mut ev, &mut cues);
            let pa = a.pos;
            b.step(&go, 1.0 / 30.0, &mut city, Some(pa), &mut ev, &mut cues);
        }
        assert!(
            (a.pos - b.pos).length() < LEASH + 12.0,
            "{}",
            (a.pos - b.pos).length()
        );
    }

    #[test]
    fn the_autopilot_clears_buildings() {
        let mut city = City::new(3, 1);
        let mut m = Mech::new(0, Vec2::new(0.0, 70.0), 0.0);
        let mut ap = Autopilot::default();
        let (mut ev, mut cues) = (vec![], vec![]);
        for _ in 0..(60.0 * 30.0) as usize {
            let it = ap.intent(&m, &city, m.pos, false, 1.0 / 30.0);
            m.step(&it, 1.0 / 30.0, &mut city, None, &mut ev, &mut cues);
            city.step(1.0 / 30.0, &mut ev);
        }
        assert!(city.cleared >= 4, "cleared {}", city.cleared);
        assert!(
            city.buildings
                .iter()
                .any(|b| matches!(b.stage, Stage::Standing) && b.kind == Kind::New)
        );
    }

    /// Seconds until each of the old works starts coming down, with `n`
    /// autopiloted mechs from the start line going for them.
    fn old_works_times(n: usize) -> Vec<Option<f32>> {
        let mut city = City::new(1, n);
        let mut mechs: Vec<Mech> = (0..n)
            .map(|i| {
                Mech::new(
                    i,
                    Vec2::new((i as f32 - (n as f32 - 1.0) * 0.5) * 12.0, 70.0),
                    0.0,
                )
            })
            .collect();
        let mut aps = vec![Autopilot::default(); n];
        let works: Vec<usize> = city.old_works().map(|(i, _)| i).collect();
        let mut down = vec![None; works.len()];
        let (mut ev, mut cues) = (vec![], vec![]);
        for f in 0..(32.0 * 30.0) as usize {
            let group = mechs.iter().map(|m| m.pos).sum::<Vec2>() / n as f32;
            for i in 0..n {
                let it = aps[i].intent(&mechs[i], &city, group, true, 1.0 / 30.0);
                let other = (n > 1).then(|| mechs[1 - i].pos);
                mechs[i].step(&it, 1.0 / 30.0, &mut city, other, &mut ev, &mut cues);
            }
            city.occupied = mechs.iter().map(|m| m.pos).collect();
            // (The game's last 9 s: they give way at the next hit.)
            city.give_way = f as f32 / 30.0 > 32.0 - 9.0;
            city.step(1.0 / 30.0, &mut ev);
            ev.clear();
            for (k, &b) in works.iter().enumerate() {
                if down[k].is_none() && city.buildings[b].stage != Stage::Standing {
                    down[k] = Some(f as f32 / 30.0);
                }
            }
        }
        down
    }

    #[test]
    fn the_old_works_come_down_within_their_half_minute() {
        // The autopilots from the start line, one or two, bring both down
        // within the set piece's 32 s, with time for the last to finish
        // coming down (about 4 s) before it ends.
        for n in [2, 1] {
            let t = old_works_times(n);
            eprintln!("old works down at ({n} pilots): {t:?}");
            assert!(
                t.iter().all(|t| t.is_some_and(|t| t < 28.0)),
                "{n} pilots: {t:?}"
            );
        }
    }
}
