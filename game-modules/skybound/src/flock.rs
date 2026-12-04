//! The flock: everyone flying the route together.
//!
//! The flock moves along the route (course.rs); each flyer roams their own
//! place in the corridor around it: across (banking), up and down
//! (flapping, diving), and a little ahead or behind (diving gains speed).
//! Nobody can get lost or crash: soft walls turn a flyer back into the
//! corridor, and a gentle pull keeps everyone near the flock.
//!
//! Flying together is what the game is about:
//! - **Slipstream.** Tuck in behind someone (a few metres back, close
//!   across and in height) and their wake carries you: you speed up, your
//!   reach for wisps grows, and your ribbon brightens. A lone flyer can
//!   draft the guiding bird the same way.
//! - **Together.** When the whole flock is close (everyone linked to
//!   everyone within a few metres), the flock flies faster, every wisp
//!   counts double, and all the ribbons braid into one bright trail.
//! - **Flock rings.** A ring that everyone flies through counts for the
//!   whole flock: a burst of light and five wisps for everyone's total.
//!
//! The count is shared: "wisps together". Each flyer's own wisps are shown
//! too (their personal score), never compared or ranked.

use crate::course::{Course, HALF_HEIGHT, HALF_WIDTH, Part};
use crate::pilot::Controls;

/// One or two flyers (Red and Blue).
pub const MAX_PLAYERS: usize = 2;
/// The flock's cruising speed along the route (m/s).
pub const CRUISE: f32 = 24.0;
/// Flying together adds this (m/s).
const TOGETHER_SPEED: f32 = 3.0;
/// The climb out of the cloud bank goes this fast without flapping, and
/// this much faster flapping hard.
const CLIMB_BASE: f32 = 12.0;
const CLIMB_FLAP: f32 = 16.0;
/// Banking fully moves a flyer across this fast (m/s).
const ACROSS: f32 = 10.0;
/// Flapping climbs, diving sinks (m/s). At rest, a flyer flies level.
const LIFT: f32 = 5.0;
const SINK: f32 = 7.0;
/// The pull back to the guide line (per second of offset): always a
/// little, and this much more while not steering.
const PULL_ALWAYS: f32 = 0.12;
const PULL_RESTING: f32 = 0.45;
/// Each slot's lane beside the line in a flock (m across, up): Red on the
/// left, Blue on the right.
const LANES: [(f32, f32); MAX_PLAYERS] = [(-1.8, 0.6), (1.8, 0.6)];
/// The soft walls start this far (m) inside the corridor's edge.
const WALL: f32 = 8.0;

/// How much of a command toward the wall still counts at `p` (full away
/// from it, fading to none at the edge).
fn wall(p: f32, toward: f32, half: f32) -> f32 {
    if p * toward <= 0.0 {
        return 1.0;
    }
    (1.0 - (p.abs() - (half - WALL)) / WALL).clamp(0.0, 1.0)
}
/// How far ahead or behind the flock a flyer may drift (m).
const AHEAD: f32 = 16.0;
/// A slipstream: a wake this far behind someone (m), this close across
/// and in height.
const WAKE_FROM: f32 = 1.5;
const WAKE_TO: f32 = 18.0;
const WAKE_ACROSS: f32 = 7.0;
const WAKE_HEIGHT: f32 = 6.0;
/// The speed a slipstream gives (m/s, ahead of the flock).
const WAKE_SPEED: f32 = 6.0;
/// Two flyers this close (m) are linked.
const LINK: f32 = 11.0;
/// Reaching for a wisp (m); slipstream and togetherness add to it.
pub const REACH: f32 = 5.0;
const REACH_WAKE: f32 = 2.0;
const REACH_TOGETHER: f32 = 2.0;
/// A ring's opening (m).
pub const RING_RADIUS: f32 = 6.5;
/// Everyone through the same ring within this long: a flock ring.
const FLOCK_RING_SECS: f32 = 3.0;
const FLOCK_RING_BONUS: u32 = 5;
/// The guiding bird flies this far ahead of the flyers (m): well out in
/// front, still in frame (further for a flock, whose camera is further
/// back).
pub const BIRD_AHEAD_SOLO: f32 = 24.0;
pub const BIRD_AHEAD_FLOCK: f32 = 60.0;
/// The bird's wake is long: a lone flyer following it is in it.
const BIRD_WAKE_TO: f32 = 32.0;
/// ...and this far above the guide line (m).
const BIRD_ABOVE: f32 = 3.0;

/// One flyer's place and motion in the corridor.
#[derive(Clone, Copy, Default, Debug)]
pub struct Flyer {
    pub on: bool,
    /// Across the route (m, right positive).
    pub x: f32,
    /// Above the route (m).
    pub y: f32,
    /// Ahead of the flock (m).
    pub ahead: f32,
    pub vx: f32,
    pub vy: f32,
    /// How fast they move along the route (m/s).
    pub speed: f32,
    /// Smoothed bank (-1..1, for the body's roll and the camera).
    pub bank: f32,
    /// 0..1: in someone's slipstream.
    pub wake: f32,
    pub wisps: u32,
    pub rings: u32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    /// A wisp was caught (index into course.wisps); `double` while together.
    Wisp {
        index: usize,
        slot: usize,
        double: bool,
    },
    Ring {
        index: usize,
        slot: usize,
    },
    /// Everyone through the same ring.
    FlockRing {
        index: usize,
    },
    /// The guiding bird calls: a turn is coming (it's heading for the
    /// next ring or wisps on the other side).
    Call,
    /// The flock came together (true) or spread out (false).
    Together(bool),
    /// A flyer caught someone's slipstream.
    Wake {
        slot: usize,
    },
}

/// The guardian bird that leads the way: just ahead of the flock, flying
/// toward the next ring or cluster of wisps, banking early into turns,
/// never far from the flock's line (so it stays in view).
#[derive(Clone, Copy, Default, Debug)]
pub struct Guide {
    pub x: f32,
    pub y: f32,
    /// Ahead of the flock's progress (m).
    pub ahead: f32,
    /// -1..1, positive banking right: it shows the turn before it.
    pub bank: f32,
    call_rest: f32,
}

/// The guide stays within this much (m) of the flock's centre: in frame.
const GUIDE_REACH_X: f32 = 9.0;
const GUIDE_REACH_Y: f32 = 5.0;

pub struct Flock {
    /// The flock's progress along the route (m).
    pub s: f32,
    pub flyers: [Flyer; MAX_PLAYERS],
    /// 0..1: the whole flock is close.
    pub together: f32,
    together_on: bool,
    /// Wisps together (the shared count).
    pub shared: u32,
    pub flock_rings: u32,
    /// Seconds flown together (for the end screen).
    pub together_secs: f32,
    taken: Vec<bool>,
    /// Per ring: who has flown through it, and when the first did.
    passed: Vec<(u8, f32)>,
    clock: f32,
    pub guide: Guide,
    pub events: Vec<Event>,
}

impl Flock {
    pub fn new(course: &Course) -> Flock {
        Flock {
            s: 0.0,
            flyers: [Flyer::default(); MAX_PLAYERS],
            together: 0.0,
            together_on: false,
            shared: 0,
            flock_rings: 0,
            together_secs: 0.0,
            taken: vec![false; course.wisps.len()],
            passed: vec![(0, 0.0); course.rings.len()],
            clock: 0.0,
            guide: Guide {
                ahead: BIRD_AHEAD_SOLO,
                ..Guide::default()
            },
            events: Vec::new(),
        }
    }

    /// Where the flyers start: side by side, a lone flyer in the middle.
    pub fn seat(&mut self, slots: &[usize]) {
        let n = slots.len().max(1) as f32;
        for (k, &slot) in slots.iter().enumerate() {
            let x = (k as f32 - (n - 1.0) * 0.5) * 7.0;
            self.flyers[slot] = Flyer {
                on: true,
                x,
                speed: CRUISE,
                ..Flyer::default()
            };
        }
        self.guide.ahead = if slots.len() > 1 {
            BIRD_AHEAD_FLOCK
        } else {
            BIRD_AHEAD_SOLO
        };
    }

    /// A seat taken mid-flight: the newcomer joins beside the flock, on
    /// their own side (Red left, Blue right).
    pub fn join(&mut self, slot: usize) {
        if !self.flyers[slot].on {
            let cx = self.centre().0;
            let side = if slot == 0 { -6.0 } else { 6.0 };
            self.flyers[slot] = Flyer {
                on: true,
                x: (cx + side).clamp(-HALF_WIDTH + 4.0, HALF_WIDTH - 4.0),
                speed: CRUISE,
                ..Flyer::default()
            };
        }
    }

    pub fn leave(&mut self, slot: usize) {
        self.flyers[slot].on = false;
    }

    pub fn active(&self) -> impl Iterator<Item = (usize, &Flyer)> {
        self.flyers.iter().enumerate().filter(|(_, f)| f.on)
    }

    pub fn count(&self) -> usize {
        self.flyers.iter().filter(|f| f.on).count()
    }

    /// The flock's centre in the corridor (x, y, ahead).
    pub fn centre(&self) -> (f32, f32, f32) {
        let n = self.count().max(1) as f32;
        let sum = self.active().fold((0.0, 0.0, 0.0), |a, (_, f)| {
            (a.0 + f.x, a.1 + f.y, a.2 + f.ahead)
        });
        (sum.0 / n, sum.1 / n, sum.2 / n)
    }

    /// The guiding bird's place in the corridor (x, y, ahead).
    pub fn bird(&self) -> (f32, f32, f32) {
        (self.guide.x, self.guide.y, self.guide.ahead)
    }

    /// Where the guide is heading: along the guide line (the rings and
    /// wisps are on it), never far from the flock.
    pub fn guide_target(&self, course: &Course) -> (f32, f32) {
        let (cx, cy, _) = self.centre();
        let (tx, ty) = course.line(self.s + self.guide.ahead);
        // A little above the line: it leads in view, over the flyers'
        // heads, not in their faces.
        let ty = ty + BIRD_ABOVE;
        (
            tx.clamp(cx - GUIDE_REACH_X, cx + GUIDE_REACH_X),
            ty.clamp(cy - GUIDE_REACH_Y, cy + GUIDE_REACH_Y),
        )
    }

    fn lead(&mut self, course: &Course, dt: f32) {
        // Ahead of the flyers themselves (they move ahead in its wake).
        let ahead = self.centre().2
            + if self.count() > 1 {
                BIRD_AHEAD_FLOCK
            } else {
                BIRD_AHEAD_SOLO
            };
        let (tx, ty) = self.guide_target(course);
        let s_bird = self.s;
        let g = &mut self.guide;
        g.ahead += (ahead - g.ahead) * (1.0 - (-dt / 2.0).exp());
        // Smooth and graceful: over a second or so.
        let k = 1.0 - (-dt / 0.9).exp();
        let vx = (tx - g.x) * k;
        g.x += vx;
        g.y += (ty - g.y) * k;
        // Bank into where it's going and into the route's own curve ahead
        // (it shows the turn before the flock reaches it).
        let s = self.s + g.ahead;
        let (now, later) = (course.at(s).fwd, course.at(s + 60.0).fwd);
        let curve = now.cross(later).y * -6.0;
        let want = ((tx - g.x) * 0.12 + curve).clamp(-0.9, 0.9);
        g.bank += (want - g.bank) * (1.0 - (-dt / 0.5).exp());
        // A call before a change of side (not too often).
        g.call_rest -= dt;
        // A call before the line swings to the other side.
        let swing = course.line(s_bird + g.ahead + 70.0).0 - g.x;
        if swing.abs() > 7.0 && g.call_rest <= 0.0 {
            g.call_rest = 6.0;
            self.events.push(Event::Call);
        }
    }

    pub fn finished(&self) -> bool {
        self.s >= crate::course::LENGTH
    }

    /// One step: each slot's controls (None: not flying this frame).
    pub fn step(&mut self, course: &Course, controls: &[Option<Controls>; MAX_PLAYERS], dt: f32) {
        self.events.clear();
        self.clock += dt;
        let n = self.count();
        let climbing = Part::at(self.s) == Part::Climb;
        // How fast the flock moves along the route.
        let flap = self
            .active()
            .map(|(i, _)| controls[i].map_or(0.0, |c| c.flap))
            .sum::<f32>()
            / n.max(1) as f32;
        let v = if climbing {
            CLIMB_BASE + CLIMB_FLAP * flap
        } else {
            CRUISE + TOGETHER_SPEED * self.together
        };
        self.lead(course, dt);
        let bird = self.bird();
        let before: [Flyer; MAX_PLAYERS] = self.flyers;
        let k_wake = 1.0 - (-dt / 0.35).exp();
        for i in 0..MAX_PLAYERS {
            if !self.flyers[i].on {
                continue;
            }
            let c = controls[i].unwrap_or_default();
            // Whose wake am I in? Anyone a little ahead, close; or the bird.
            let in_wake = (0..MAX_PLAYERS)
                .filter(|&j| j != i && before[j].on)
                .map(|j| (before[j].x, before[j].y, before[j].ahead, WAKE_TO))
                .chain(std::iter::once((bird.0, bird.1, bird.2, BIRD_WAKE_TO)))
                .any(|(x, y, a, to)| {
                    let gap = a - before[i].ahead;
                    (WAKE_FROM..to).contains(&gap)
                        && (x - before[i].x).abs() < WAKE_ACROSS
                        && (y - before[i].y).abs() < WAKE_HEIGHT
                });
            let f = &mut self.flyers[i];
            let was = f.wake;
            f.wake += (if in_wake { 1.0 } else { 0.0 } - f.wake) * k_wake;
            if was < 0.5 && f.wake >= 0.5 {
                self.events.push(Event::Wake { slot: i });
            }
            // The path: the guide line (plus a little lane each in a
            // flock, so nobody sits inside anyone). It pulls gently all the
            // time and firmly when they aren't steering (gliding with level arms, or
            // the body lost), so a resting flyer glides back to it.
            let (lx, ly) = course.line(self.s + f.ahead);
            let (ox, oy) = if n > 1 { LANES[i] } else { (0.0, 0.0) };
            let rest = 1.0 - c.steering();
            let pull = PULL_ALWAYS + PULL_RESTING * rest;
            // At rest they also sway with the line (no lagging behind it).
            let (nx, ny) = course.line(self.s + f.ahead + 1.0);
            let (sway_x, sway_y) = ((nx - lx) * v * rest, (ny - ly) * v * rest);
            // Across: banking. Near the walls a bank outward fades out and
            // a soft push turns them back: nobody gets pinned there.
            // Floaty: speeds ease in and out over most of a second.
            let k = 1.0 - (-dt / 0.75).exp();
            f.bank += (c.bank - f.bank) * (1.0 - (-dt / 0.6).exp());
            let mut want_vx =
                c.bank * ACROSS * wall(f.x, c.bank, HALF_WIDTH) + (lx + ox - f.x) * pull + sway_x;
            let edge = f.x.abs() - (HALF_WIDTH - WALL);
            if edge > 0.0 {
                want_vx -= f.x.signum() * edge * 1.2;
            }
            f.vx += (want_vx - f.vx) * k;
            f.x = (f.x + f.vx * dt).clamp(-HALF_WIDTH, HALF_WIDTH);
            // Up and down: flaps lift, the arrow dives; at rest, level.
            let up = c.flap * LIFT - c.dive * SINK;
            let mut want_vy = up * wall(f.y, up, HALF_HEIGHT) + (ly + oy - f.y) * pull + sway_y;
            let edge = f.y.abs() - (HALF_HEIGHT - WALL);
            if edge > 0.0 {
                want_vy -= f.y.signum() * edge * 1.2;
            }
            f.vy += (want_vy - f.vy) * k;
            f.y = (f.y + f.vy * dt).clamp(-HALF_HEIGHT, HALF_HEIGHT);
            // Along: a dive or a wake carries them ahead; the flock's pull
            // brings them back to it.
            f.speed = v + c.dive * 7.0 + f.wake * WAKE_SPEED - f.ahead * 0.35;
            f.ahead = (f.ahead + (f.speed - v) * dt).clamp(-AHEAD, AHEAD);
        }
        // Together: everyone linked to everyone (through each other).
        let linked = n > 1 && self.all_linked();
        let k = 1.0 - (-dt / 0.6).exp();
        self.together += (if linked { 1.0 } else { 0.0 } - self.together) * k;
        if self.together > 0.5 {
            self.together_secs += dt;
        }
        let on = self.together > 0.5;
        if on != self.together_on {
            self.together_on = on;
            self.events.push(Event::Together(on));
        }
        let s0 = self.s;
        self.s += v * dt;
        self.catch_wisps(course);
        self.fly_rings(course, s0, &before);
    }

    fn all_linked(&self) -> bool {
        let on: Vec<usize> = self.active().map(|(i, _)| i).collect();
        let mut reached = vec![on[0]];
        let mut k = 0;
        while k < reached.len() {
            let a = self.flyers[reached[k]];
            for &j in &on {
                let b = self.flyers[j];
                let d = ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.ahead - b.ahead).powi(2))
                    .sqrt();
                if !reached.contains(&j) && d < LINK {
                    reached.push(j);
                }
            }
            k += 1;
        }
        reached.len() == on.len()
    }

    fn catch_wisps(&mut self, course: &Course) {
        // Wisps are sorted by s: look only near the flock.
        let lo = course.wisps.partition_point(|w| w.s < self.s - AHEAD - 8.0);
        let double = self.together > 0.5;
        for (index, w) in course.wisps.iter().enumerate().skip(lo) {
            if w.s > self.s + AHEAD + 8.0 {
                break;
            }
            if self.taken[index] {
                continue;
            }
            for slot in 0..MAX_PLAYERS {
                let f = self.flyers[slot];
                if !f.on {
                    continue;
                }
                let reach = REACH + REACH_WAKE * f.wake + REACH_TOGETHER * self.together;
                let d = ((w.s - (self.s + f.ahead)).powi(2)
                    + (w.x - f.x).powi(2)
                    + (w.y - f.y).powi(2))
                .sqrt();
                if d < reach {
                    self.taken[index] = true;
                    self.flyers[slot].wisps += 1;
                    self.shared += if double { 2 } else { 1 };
                    self.events.push(Event::Wisp {
                        index,
                        slot,
                        double,
                    });
                    break;
                }
            }
        }
    }

    fn fly_rings(&mut self, course: &Course, s0: f32, before: &[Flyer; MAX_PLAYERS]) {
        let everyone: u8 = self.active().fold(0, |m, (i, _)| m | 1 << i);
        for (index, r) in course.rings.iter().enumerate() {
            if r.s < s0 - AHEAD - 2.0 || r.s > self.s + AHEAD + 2.0 {
                continue;
            }
            for (slot, was) in before.iter().enumerate() {
                let f = self.flyers[slot];
                if !f.on || self.passed[index].0 & 1 << slot != 0 {
                    continue;
                }
                let (from, to) = (s0 + was.ahead, self.s + f.ahead);
                let crossed = from < r.s && to >= r.s;
                if crossed && ((f.x - r.x).powi(2) + (f.y - r.y).powi(2)).sqrt() < RING_RADIUS {
                    if self.passed[index].0 == 0 {
                        self.passed[index].1 = self.clock;
                    }
                    self.passed[index].0 |= 1 << slot;
                    self.flyers[slot].rings += 1;
                    self.events.push(Event::Ring { index, slot });
                    let all = self.passed[index].0 & everyone == everyone;
                    if all
                        && everyone.count_ones() > 1
                        && self.clock - self.passed[index].1 <= FLOCK_RING_SECS
                    {
                        self.flock_rings += 1;
                        self.shared += FLOCK_RING_BONUS;
                        self.events.push(Event::FlockRing { index });
                    }
                }
            }
        }
    }

    pub fn wisp_taken(&self, index: usize) -> bool {
        self.taken[index]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glide(bank: f32) -> Option<Controls> {
        Some(Controls {
            glide: 1.0,
            bank,
            dive: 0.0,
            flap: 0.0,
        })
    }

    fn run(
        f: &mut Flock,
        c: &Course,
        controls: [Option<Controls>; MAX_PLAYERS],
        secs: f32,
    ) -> Vec<Event> {
        let mut all = Vec::new();
        for _ in 0..(secs * 30.0) as usize {
            f.step(c, &controls, 1.0 / 30.0);
            all.extend(f.events.iter().copied());
        }
        all
    }

    #[test]
    fn flapping_climbs_out_of_the_bank_faster() {
        let c = Course::new();
        let (mut lazy, mut keen) = (Flock::new(&c), Flock::new(&c));
        lazy.seat(&[0]);
        keen.seat(&[0]);
        let flap = Some(Controls {
            glide: 0.5,
            bank: 0.0,
            dive: 0.0,
            flap: 1.0,
        });
        run(&mut lazy, &c, [glide(0.0), None], 5.0);
        run(&mut keen, &c, [flap, None], 5.0);
        assert!(keen.s > lazy.s + 40.0, "{} vs {}", keen.s, lazy.s);
    }

    #[test]
    fn walls_keep_everyone_in_the_corridor() {
        let c = Course::new();
        let mut f = Flock::new(&c);
        f.seat(&[0]);
        let dive = Some(Controls {
            glide: 0.0,
            bank: 1.0,
            dive: 1.0,
            flap: 0.0,
        });
        run(&mut f, &c, [dive, None], 30.0);
        assert!(f.flyers[0].x <= HALF_WIDTH && f.flyers[0].y >= -HALF_HEIGHT);
        assert!(f.flyers[0].ahead.abs() <= AHEAD);
    }

    /// A phone-like player flying the whole route: they steer toward what
    /// they see next, but only gently (a bank of at most 0.6), late (0.4 s
    /// to react), through the camera's jitter and their own wobble, and
    /// they fly it through the real body reader (pilot.rs).
    fn fly_like_a_family(steer: bool) -> (f32, f32) {
        use crate::pilot::{Frame, Pilot};
        use dadtainment_sdk::Vec2;
        let c = Course::new();
        let mut f = Flock::new(&c);
        f.seat(&[0]);
        let mut p = Pilot::default();
        let dt = 1.0 / 25.0;
        let mut late = std::collections::VecDeque::from(vec![(0.0f32, 0.0f32); 10]);
        let (mut t, mut seed) = (0.0f32, 11u32);
        while !f.finished() {
            t += dt;
            let me = f.flyers[0];
            let at = f.s + me.ahead;
            // What they see next: a ring, else a wisp not yet caught.
            // (They look a little ahead, about a second, like anyone
            // steering anything.)
            let lo = c.wisps.partition_point(|w| w.s < at + 18.0);
            let wisp = c
                .wisps
                .iter()
                .enumerate()
                .skip(lo)
                .take_while(|(_, w)| w.s < at + 50.0)
                .find(|(i, _)| !f.wisp_taken(*i))
                .map(|(_, w)| (w.s, w.x, w.y));
            let ring = c
                .rings
                .iter()
                .find(|r| r.s > at + 12.0 && r.s < at + 60.0)
                .map(|r| (r.s, r.x, r.y));
            let next = match (ring, wisp) {
                (Some(r), Some(w)) => Some(if r.0 < w.0 { r } else { w }),
                (r, w) => r.or(w),
            };
            let (tx, ty) = next.map_or(c.line(at + 30.0), |n| (n.1, n.2));
            // Close enough: they relax.
            let dx = tx - me.x;
            let dx = dx.signum() * (dx.abs() - 1.5).max(0.0);
            late.push_back(if steer {
                ((dx * 0.15).clamp(-0.6, 0.6), ty - me.y)
            } else {
                (0.0, 0.0)
            });
            let (bank, climb) = late.pop_front().unwrap();
            let wobble = (t * 0.7).sin() * 0.05;
            let (mut l, mut r) = (0.05 + bank * 0.45 + wobble, 0.05 - bank * 0.45 - wobble);
            if !steer {
                (l, r) = (0.05 + wobble, 0.05 - wobble);
            } else if climb > 2.5 {
                let a = (t * std::f32::consts::TAU / 0.95).sin() * 0.85 + 0.3;
                (l, r) = (a + bank * 0.3, a - bank * 0.3);
            } else if climb < -4.0 {
                (l, r) = (-1.3, -1.3);
            }
            let mut fr = Frame::pose(bank * 0.15, l, r);
            for w in fr.wrists.iter_mut().chain(fr.shoulders.iter_mut()) {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                *w += Vec2::new(
                    (seed >> 20) as f32 / 4096.0 - 0.5,
                    (seed >> 8 & 0xfff) as f32 / 4096.0 - 0.5,
                ) * 20.0;
            }
            // Now and then the camera loses them for a moment.
            let seen = (t % 17.0) > 0.6;
            let ctl = p.read(seen.then_some(fr), dt);
            f.step(&c, &[Some(ctl), None], dt);
        }
        let me = f.flyers[0];
        (
            me.wisps as f32 / c.wisps.len() as f32,
            me.rings as f32 / c.rings.len() as f32,
        )
    }

    #[test]
    fn a_gentle_late_wobbly_flyer_catches_most_of_it() {
        let (wisps, rings) = fly_like_a_family(true);
        println!("steering: wisps {wisps}, rings {rings}");
        assert!(wisps > 0.75 && rings > 0.85, "wisps {wisps}, rings {rings}");
    }

    #[test]
    fn even_resting_arms_catch_plenty() {
        let (wisps, rings) = fly_like_a_family(false);
        println!("resting: wisps {wisps}, rings {rings}");
        assert!(wisps > 0.5 && rings > 0.6, "wisps {wisps}, rings {rings}");
    }

    #[test]
    fn close_flyers_are_together_and_spread_ones_are_not() {
        let c = Course::new();
        let mut f = Flock::new(&c);
        f.seat(&[0, 1]);
        f.s = 500.0;
        let ev = run(&mut f, &c, [glide(0.0), glide(0.0)], 3.0);
        assert!(f.together > 0.9, "{} {:?}", f.together, &f.flyers[..2]);
        assert!(ev.contains(&Event::Together(true)));
        let ev = run(&mut f, &c, [glide(-1.0), glide(1.0)], 4.0);
        assert!(f.together < 0.1);
        assert!(ev.contains(&Event::Together(false)));
    }

    #[test]
    fn a_wake_carries_the_flyer_behind() {
        let c = Course::new();
        let mut f = Flock::new(&c);
        f.seat(&[0, 1]);
        f.s = 500.0;
        f.flyers[0].x = 0.0;
        f.flyers[1].x = 0.0;
        f.flyers[0].ahead = 8.0;
        f.flyers[1].ahead = 0.0;
        let ev = run(&mut f, &c, [glide(0.0), glide(0.0)], 1.5);
        // The wake carried the follower up to the leader (not past them).
        assert!(ev.contains(&Event::Wake { slot: 1 }));
        let gap = f.flyers[0].ahead - f.flyers[1].ahead;
        assert!(gap < 6.0 && gap > -2.0, "{gap}");
    }

    #[test]
    fn a_lone_flyer_can_draft_the_bird() {
        let c = Course::new();
        let mut f = Flock::new(&c);
        f.seat(&[0]);
        f.s = 500.0;
        // Follow the bird (steer toward it): its wake carries you.
        let mut woke = false;
        for _ in 0..240 {
            let turn = ((f.guide.x - f.flyers[0].x) * 0.25).clamp(-1.0, 1.0);
            f.step(&c, &[glide(turn), None], 1.0 / 30.0);
            woke |= f.flyers[0].wake > 0.5;
        }
        assert!(woke, "{:?} {:?}", f.flyers[0], f.guide);
    }

    #[test]
    fn the_guide_flies_the_line_and_stays_in_view() {
        let c = Course::new();
        let mut f = Flock::new(&c);
        f.seat(&[0]);
        f.s = 400.0;
        let mut called = false;
        for i in 0..900 {
            f.step(&c, &[glide(0.0), None], 1.0 / 30.0);
            called |= f.events.contains(&Event::Call);
            assert!((f.guide.x - f.flyers[0].x).abs() <= GUIDE_REACH_X + 0.01);
            if i > 90 {
                let (lx, _) = c.line(f.s + f.guide.ahead);
                assert!((f.guide.x - lx).abs() < 2.5, "{:?} vs {lx}", f.guide);
            }
        }
        // It calls before the line swings across.
        assert!(called);
    }

    #[test]
    fn a_resting_flyer_glides_back_to_the_path() {
        let c = Course::new();
        let mut f = Flock::new(&c);
        f.seat(&[0]);
        f.s = 600.0;
        // Pinned against a wall by a hard bank and a dive...
        let hard = Some(Controls {
            glide: 0.0,
            bank: 1.0,
            dive: 1.0,
            flap: 0.0,
        });
        run(&mut f, &c, [hard, None], 10.0);
        assert!(f.flyers[0].x < HALF_WIDTH - 1.0, "{:?}", f.flyers[0]);
        // ...then arms at rest (or the body lost): back to the line.
        for rest in [Some(Controls::default()), None] {
            run(&mut f, &c, [hard, None], 6.0);
            run(&mut f, &c, [rest, None], 8.0);
            let (lx, ly) = c.line(f.s + f.flyers[0].ahead);
            let fl = f.flyers[0];
            assert!((fl.x - lx).hypot(fl.y - ly) < 3.0, "{fl:?} vs {lx} {ly}");
        }
    }

    #[test]
    fn wisps_count_double_together() {
        let c = Course::new();
        let mut f = Flock::new(&c);
        f.seat(&[0, 1]);
        f.flyers[0].x = 0.0;
        f.flyers[1].x = 3.0;
        f.together = 1.0;
        let i = 40;
        let w = &c.wisps[i];
        f.s = w.s - 0.5;
        f.flyers[0].x = w.x;
        f.flyers[0].y = w.y;
        f.step(&c, &[glide(0.0), glide(0.0)], 1.0 / 30.0);
        assert!(f.wisp_taken(i));
        assert!(
            f.events
                .iter()
                .any(|e| matches!(e, Event::Wisp { index, double: true, .. } if *index == i))
        );
        assert!(f.shared >= 2);
    }

    #[test]
    fn a_ring_everyone_flies_through_is_a_flock_ring() {
        let c = Course::new();
        let mut f = Flock::new(&c);
        f.seat(&[0, 1]);
        let r = &c.rings[0];
        f.s = r.s - 20.0;
        for k in 0..2 {
            f.flyers[k].x = r.x + k as f32 * 1.5;
            f.flyers[k].y = r.y;
        }
        let ev = run(&mut f, &c, [glide(0.0), glide(0.0)], 2.0);
        assert!(
            ev.iter()
                .filter(|e| matches!(e, Event::Ring { index: 0, .. }))
                .count()
                == 2,
            "{ev:?}"
        );
        assert!(ev.contains(&Event::FlockRing { index: 0 }));
        assert_eq!(f.flock_rings, 1);
    }

    #[test]
    fn a_missed_ring_costs_nothing() {
        let c = Course::new();
        let mut f = Flock::new(&c);
        f.seat(&[0]);
        let r = &c.rings[0];
        f.s = r.s - 20.0;
        f.flyers[0].x = r.x + 15.0;
        let shared = f.shared;
        let ev = run(&mut f, &c, [None, None], 2.0);
        assert!(!ev.iter().any(|e| matches!(e, Event::Ring { .. })));
        assert!(f.shared >= shared);
    }

    #[test]
    fn a_newcomer_joins_beside_the_flock() {
        let c = Course::new();
        let mut f = Flock::new(&c);
        f.seat(&[0]);
        f.join(1);
        assert!(f.flyers[1].on && f.count() == 2);
        assert!(f.flyers[1].x.abs() < HALF_WIDTH);
    }
}
