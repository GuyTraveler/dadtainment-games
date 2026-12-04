//! Routes: holds on a face, spaced the way real routes are, for the
//! climber's body (body.rs's reach), with real choices.
//!
//! A pitch is set the way a setter does it (Route::generate): a climber's
//! stances up each line, one move apart, the hold each hand move takes and
//! the foothold before it; the moves in order are the line's beta (the
//! demo climbs it, the hints show it). Two lines fork from one stance, 1.2 m
//! apart: the easy line (jugs and slopers, about 0.55 m apart, yellow tape)
//! and the harder line (crimps, slopers, pockets, about 0.75 m apart, blue
//! tape). The pitch ends at a lip the hands reach from the last stance;
//! over it, the top.

use dadtainment_sdk::scene3d::Vec3;

use crate::body::Dims;
use crate::geo::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A big hold you wrap your hand round.
    Jug,
    /// A small edge for the fingertips.
    Crimp,
    /// A round, open hold (pressing the palm on).
    Sloper,
    /// A hole for two or three fingers.
    Pocket,
    /// A foothold (a ledge, a nub).
    Foot,
    /// The top edge.
    Lip,
}

impl Kind {
    pub fn for_hands(self) -> bool {
        !matches!(self, Kind::Foot)
    }
    pub fn for_feet(self) -> bool {
        !matches!(self, Kind::Lip)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Easy,
    Hard,
    /// A choice off the lines (or shared: the start, the lip).
    Off,
}

#[derive(Clone, Copy, Debug)]
pub struct Hold {
    /// Face coordinates: x along the face, y up (the face's z comes from
    /// the wall).
    pub x: f32,
    pub y: f32,
    pub kind: Kind,
    /// The hold's size (metres across).
    pub size: f32,
    pub line: Line,
}

#[derive(Clone, Debug)]
pub struct Route {
    pub holds: Vec<Hold>,
    /// The start: left hand, right hand, left foot, right foot.
    pub start: [usize; 4],
    /// The lip's height (the face ends; the top is over it).
    pub top: f32,
    /// The lane's centre (x).
    pub x0: f32,
    /// Where the start stance's feet stand (the placement).
    pub start_body: (f32, f32),
    /// The setter's beta for each line (easy, harder): the moves in order,
    /// (limb, hold); the demo climbs it, the easy line's hints show it.
    pub beta: [Vec<(usize, usize)>; 2],
}

/// How a pitch is set.
#[derive(Clone, Copy, Debug)]
pub struct Setting {
    /// Stances from the start to the lip on the easy line (the harder line
    /// takes fewer, longer moves).
    pub stances: usize,
    /// Only the easy line (the gym's first wall).
    pub easy_only: bool,
    pub seed: u32,
}

/// The lines' x from the lane's centre: 1.2 m apart, so each reads as its
/// own line and nothing sits between them (the bolt line runs there).
pub const EASY_X: f32 = -0.6;
pub const HARD_X: f32 = 0.6;

/// How a line is set: the hand holds' rise per move and how far each sits
/// out from the line's middle (they alternate sides, so consecutive holds
/// are about 0.5 m apart on the easy line and 0.7 m on the harder), and
/// how often a move has a second hold to choose.
#[derive(Clone, Copy, Debug)]
pub struct LineSet {
    pub rise: (f32, f32),
    pub out: f32,
    pub choice_every: usize,
}

impl LineSet {
    pub fn of(line: Line, s: f32) -> LineSet {
        let k = s / 1.15;
        match line {
            Line::Hard => LineSet {
                rise: (0.4 * k, 0.44 * k),
                out: 0.36 * k,
                choice_every: 4,
            },
            _ => LineSet {
                rise: (0.32 * k, 0.37 * k),
                out: 0.3 * k,
                choice_every: 3,
            },
        }
    }
}

impl Route {
    /// A pitch, set the way a route setter does it: a climber's stances up
    /// each line, one move apart; at each, the hold the moving hand takes
    /// (they alternate sides, near-straight arms over the shoulders) and
    /// the foothold the opposite foot steps to first (a hand hold lower
    /// down when one is there: feet use the holds the hands left). Now and
    /// then a second hold to choose for that hand.
    /// A pitch for this setting: the first of a few tries (seeds) that
    /// passes the setter's checks (climbable as set, no holds crowding).
    pub fn generate(d: &Dims, x0: f32, y0: f32, set: Setting) -> Route {
        let mut first = None;
        for k in 0..32u32 {
            let r = Route::generate_once(
                d,
                x0,
                y0,
                Setting {
                    seed: set.seed.wrapping_add(k * 7919),
                    ..set
                },
            );
            if r.sound(d) {
                return r;
            }
            first.get_or_insert(r);
        }
        first.unwrap()
    }

    fn generate_once(d: &Dims, x0: f32, y0: f32, set: Setting) -> Route {
        let mut rng = Rng(set.seed.wrapping_mul(2654435761).max(7));
        let mut holds: Vec<Hold> = Vec::new();
        let hand_up = d.sh_y + d.arm2 * 0.92;
        let hand_out = d.sh_half + 0.05;
        let (bx, by) = (x0, y0);
        let start_out = d.sh_half + 0.12;
        let push = |holds: &mut Vec<Hold>, h: Hold| -> usize {
            holds.push(h);
            holds.len() - 1
        };
        let lh = push(
            &mut holds,
            Hold {
                x: bx - start_out,
                y: by + hand_up,
                kind: Kind::Jug,
                size: 0.22,
                line: Line::Off,
            },
        );
        let rh = push(
            &mut holds,
            Hold {
                x: bx + start_out,
                y: by + hand_up + 0.02,
                kind: Kind::Jug,
                size: 0.22,
                line: Line::Off,
            },
        );
        // (The start's feet high enough for either line's first move.)
        let hard = LineSet::of(Line::Hard, d.scale);
        let foot_up = d.hip_y - (d.leg2 * 0.92 - hard.rise.1);
        let lf = push(
            &mut holds,
            Hold {
                x: bx - 0.15,
                y: by + foot_up - 0.02,
                kind: Kind::Foot,
                size: 0.16,
                line: Line::Off,
            },
        );
        let rf = push(
            &mut holds,
            Hold {
                x: bx + 0.15,
                y: by + foot_up,
                kind: Kind::Foot,
                size: 0.16,
                line: Line::Off,
            },
        );
        let start = [lh, rh, lf, rf];
        let lines: &[Line] = if set.easy_only {
            &[Line::Easy]
        } else {
            &[Line::Easy, Line::Hard]
        };
        let easy = LineSet::of(Line::Easy, d.scale);
        // The pitch's height: the easy line's stances; the lip a last
        // move over the final one.
        let climb = set.stances as f32 * (easy.rise.0 + easy.rise.1) * 0.5;
        let lip_rise = easy.rise.1;
        let top = by + climb + hand_up + lip_rise;
        let mut beta: [Vec<(usize, usize)>; 2] = [Vec::new(), Vec::new()];
        for &line in lines {
            let ls = LineSet::of(line, d.scale);
            let lx = match line {
                Line::Hard => HARD_X,
                _ if set.easy_only => 0.0,
                _ => EASY_X,
            };
            let kinds: &[Kind] = match line {
                Line::Hard => &[
                    Kind::Crimp,
                    Kind::Sloper,
                    Kind::Pocket,
                    Kind::Crimp,
                    Kind::Jug,
                ],
                _ => &[Kind::Jug, Kind::Jug, Kind::Sloper, Kind::Jug],
            };
            // The harder line climbs the same height in fewer moves.
            let n = ((climb / ((ls.rise.0 + ls.rise.1) * 0.5)).ceil() as usize).max(2);
            // (Both lines' first move is the same: they fork after it.)
            let first = easy_rise(d);
            let rise_rest = if n > 1 {
                (climb - first) / (n - 1) as f32
            } else {
                climb
            };
            // A foot steps as high as lets it stay on its hold, trailing,
            // while the body rises this move and the next.
            let leg_k = if line == Line::Hard { 0.88 } else { 0.86 };
            let foot_at = |b: f32, rise: f32, next: f32| b + rise + next + d.hip_y - d.leg2 * leg_k;
            let mut b = (bx, by);
            let mut seq = Vec::new();
            let foot_to = |holds: &mut Vec<Hold>,
                           seq: &mut Vec<(usize, usize)>,
                           limb: usize,
                           f: (f32, f32)| {
                // A hold already there (the hands' from below) serves.
                // (Not one another limb is on.)
                let mut occ = start;
                for &(l, i) in seq.iter() {
                    occ[l] = i;
                }
                // (Feet don't cross.)
                let mut f = f;
                let other = holds[occ[5 - limb]].x;
                f.0 = if limb == 3 {
                    f.0.max(other + 0.14)
                } else {
                    f.0.min(other - 0.14)
                };
                let near = (0..holds.len()).find(|&i| {
                    let h = &holds[i];
                    h.kind != Kind::Lip
                        && (h.x - f.0).hypot(h.y - f.1) < 0.21
                        && h.y - f.1 < 0.05
                        && f.1 - h.y < 0.08
                        && !occ.contains(&i)
                        && if limb == 3 {
                            h.x > other + 0.06
                        } else {
                            h.x < other - 0.06
                        }
                });
                let i = near.unwrap_or_else(|| {
                    add_dir(
                        holds,
                        Hold {
                            x: f.0,
                            y: f.1,
                            kind: Kind::Foot,
                            size: 0.13,
                            line,
                        },
                        if limb == 3 { 1.0 } else { -1.0 },
                    )
                });
                seq.push((limb, i));
            };
            let mut px = bx;
            for k in 1..=n {
                // The line forks from the start over the first moves, then
                // wanders a little (the harder line more).
                let t = ((k as f32 - 1.0) / 3.5).clamp(0.0, 1.0);
                let t = t * t * (3.0 - 2.0 * t);
                let wander = match line {
                    Line::Hard => (k as f32 * 1.3).sin() * 0.08,
                    _ => (k as f32 * 0.9).sin() * 0.07,
                };
                px = x0 + (lx + wander) * t;
                let s = if k % 2 == 1 { -1.0f32 } else { 1.0 };
                // The foot first (the opposite one, from the last stance),
                // then the hand from the new one.
                let foot = if s < 0.0 { 3 } else { 2 };
                let rise = if k == 1 { first } else { rise_rest };
                let next = if k < n { rise_rest } else { lip_rise };
                foot_to(
                    &mut holds,
                    &mut seq,
                    foot,
                    (
                        px - s * 0.15,
                        foot_at(b.1, rise, next) + rng.range(0.0, 0.03),
                    ),
                );
                b = (px, b.1 + rise);
                let kind = kinds[(rng.f() * kinds.len() as f32) as usize % kinds.len()];
                let x = px + s * (ls.out + rng.range(-0.03, 0.04));
                let y = b.1 + hand_up + rng.range(-0.03, 0.03);
                let i = add(
                    &mut holds,
                    Hold {
                        x,
                        y,
                        kind,
                        size: hold_size(kind),
                        line,
                    },
                );
                seq.push((if s < 0.0 { 0 } else { 1 }, i));
                // A second hold for the same hand: out wider and a little
                // lower (a side pull), or higher and further in.
                if k % ls.choice_every == 2 && k < n {
                    let (cx, cy) = if rng.f() < 0.5 {
                        (x + s * 0.24, y - 0.08)
                    } else {
                        (x - s * 0.2, y + 0.16)
                    };
                    let kind = if line == Line::Hard {
                        Kind::Crimp
                    } else {
                        Kind::Jug
                    };
                    // (Only where it has room.)
                    let h = Hold {
                        x: cx,
                        y: cy,
                        kind,
                        size: hold_size(kind),
                        line,
                    };
                    if cy < top - 0.15 && !holds.iter().any(|o| (o.x - h.x).hypot(o.y - h.y) < 0.24)
                    {
                        holds.push(h);
                    }
                }
            }
            // Over the top: a step up, a hand on the lip, the other.
            let s = if (n + 1) % 2 == 1 { -1.0f32 } else { 1.0 };
            let foot = if s < 0.0 { 3 } else { 2 };
            foot_to(
                &mut holds,
                &mut seq,
                foot,
                (px - s * 0.15, foot_at(b.1, lip_rise, 0.0)),
            );
            for (k, side) in [s, -s].into_iter().enumerate() {
                let i = holds.len();
                holds.push(Hold {
                    x: px + side * hand_out * 1.3,
                    y: top,
                    kind: Kind::Lip,
                    size: 0.3,
                    line: Line::Off,
                });
                seq.push((if side < 0.0 { 0 } else { 1 }, i));
                let _ = k;
            }
            beta[line_index(line)] = seq;
        }
        let mut route = Route {
            holds,
            start,
            top,
            x0,
            start_body: (bx, by),
            beta,
        };
        for li in 0..2 {
            route.beta[li] = route.settle(d, li);
        }
        route
    }

    /// The setter's checks: no two holds crowding (but the lip), and each
    /// line's beta climbable move by move.
    pub fn sound(&self, d: &Dims) -> bool {
        use crate::body::{arm_on, balance, can_reach, hang};
        for (i, a) in self.holds.iter().enumerate() {
            for b in &self.holds[i + 1..] {
                if a.kind != Kind::Lip && b.kind != Kind::Lip && (a.x - b.x).hypot(a.y - b.y) < 0.17
                {
                    return false;
                }
            }
        }
        for beta in &self.beta {
            if beta.is_empty() {
                continue;
            }
            let mut on = [
                Some(self.start[0]),
                Some(self.start[1]),
                Some(self.start[2]),
                Some(self.start[3]),
            ];
            let mut p = self.start_body;
            for &(limb, to) in beta {
                let (pp, st) = hang(d, self, &on, p);
                p = pp;
                if !can_reach(d, self, &on, limb, to, p, balance(&st, &on)) {
                    return false;
                }
                on[limb] = Some(to);
                // The arms after it: no arm folded shut.
                let (pp, _) = hang(d, self, &on, p);
                for k in 0..2 {
                    if let Some(i) = on[k] {
                        let (elbow, _) = arm_on(d, pp, k, &self.holds[i]);
                        // (The head: kept clear where the body is drawn,
                        // body.rs drawn_place, not here.)
                        if elbow < 26.0 {
                            return false;
                        }
                    }
                }
            }
        }
        true
    }

    /// Climbs a beta with the body model and, where a move can't be made
    /// from the stance before it, puts in the foot step that makes it
    /// (the way a setter checks a route by climbing it).
    fn settle(&self, d: &Dims, li: usize) -> Vec<(usize, usize)> {
        use crate::body::{balance, can_reach, candidates, hang};
        let mut out = Vec::new();
        let mut on = [
            Some(self.start[0]),
            Some(self.start[1]),
            Some(self.start[2]),
            Some(self.start[3]),
        ];
        let mut p = self.start_body;
        for &(limb, to) in &self.beta[li] {
            let (pp, st) = hang(d, self, &on, p);
            p = pp;
            let _ = &st;
            // Up to two foot steps first, the lower foot first, each to
            // the highest foothold it reaches, until the move goes.
            for _ in 0..2 {
                let (pp, st) = hang(d, self, &on, p);
                p = pp;
                if can_reach(d, self, &on, limb, to, p, balance(&st, &on)) {
                    break;
                }
                let y = |k: usize| on[k].map_or(f32::NEG_INFINITY, |i| self.holds[i].y);
                let mut feet = [2usize, 3];
                feet.sort_by(|&a, &b| y(a).total_cmp(&y(b)));
                let mut step = None;
                for f in feet {
                    if f == limb {
                        continue;
                    }
                    let best = candidates(d, self, &on, f, p, balance(&st, &on))
                        .into_iter()
                        .filter(|&i| self.holds[i].y > y(f) + 0.04)
                        .max_by(|&a, &b| self.holds[a].y.total_cmp(&self.holds[b].y));
                    if let Some(i) = best {
                        step = Some((f, i));
                        break;
                    }
                }
                let Some((f, i)) = step else { break };
                out.push((f, i));
                on[f] = Some(i);
            }
            out.push((limb, to));
            on[limb] = Some(to);
        }
        out
    }

    pub fn lips(&self) -> impl Iterator<Item = usize> + '_ {
        self.holds
            .iter()
            .enumerate()
            .filter(|(_, h)| h.kind == Kind::Lip)
            .map(|(i, _)| i)
    }

    /// Hand holds per metre of height on a line (its own and its choices),
    /// from its first to the lip.
    pub fn density(&self, line: Line) -> f32 {
        let lo = self
            .holds
            .iter()
            .filter(|h| h.line == line && h.kind != Kind::Foot)
            .map(|h| h.y)
            .fold(self.top, f32::min);
        let n = self
            .holds
            .iter()
            .filter(|h| h.line == line && h.kind != Kind::Foot)
            .count();
        n as f32 / (self.top - lo + 0.3).max(0.5)
    }

    /// Footholds of a line's own per metre of the pitch (feet mostly use the
    /// hand holds below).
    pub fn foot_density(&self, line: Line) -> f32 {
        let n = self
            .holds
            .iter()
            .filter(|h| h.line == line && h.kind == Kind::Foot)
            .count();
        n as f32 / (self.top - self.start_body.1).max(0.5)
    }
}

/// Hold sizes: every hand hold big enough to read at TV distance (the
/// smallest, 0.14 m, still shows its chalk ring from the sofa).
fn easy_rise(d: &Dims) -> f32 {
    let e = LineSet::of(Line::Easy, d.scale);
    (e.rise.0 + e.rise.1) * 0.5
}

fn hold_size(kind: Kind) -> f32 {
    match kind {
        Kind::Jug => 0.22,
        Kind::Crimp => 0.15,
        Kind::Sloper => 0.22,
        Kind::Pocket => 0.14,
        Kind::Foot => 0.13,
        Kind::Lip => 0.3,
    }
}

/// Adds a hold unless it crowds one already there (then nudged aside).
fn add(holds: &mut Vec<Hold>, h: Hold) -> usize {
    add_dir(holds, h, 0.0)
}

fn add_dir(holds: &mut Vec<Hold>, mut h: Hold, dir: f32) -> usize {
    for _ in 0..4 {
        let crowded = holds
            .iter()
            .find(|o| (o.x - h.x).hypot(o.y - h.y) < ((o.size + h.size) * 0.5 + 0.03).max(0.23));
        match crowded {
            // Two lines' holds in one place (where they fork): one hold.
            // A hand hold where a foothold is: the foothold becomes it.
            Some(o)
                if o.kind == Kind::Foot
                    && h.kind != Kind::Foot
                    && (o.x - h.x).hypot(o.y - h.y) < 0.16 =>
            {
                let i = holds.iter().position(|q| std::ptr::eq(q, o)).unwrap();
                holds[i] = Hold {
                    x: holds[i].x,
                    y: holds[i].y,
                    ..h
                };
                return i;
            }
            Some(o)
                if (o.x - h.x).abs() < 0.14
                    && (o.y - h.y).abs() < 0.05
                    && o.kind != Kind::Foot
                    && h.kind != Kind::Foot
                    && o.kind != Kind::Lip =>
            {
                return holds.iter().position(|q| std::ptr::eq(q, o)).unwrap();
            }
            Some(o) => {
                // (Feet step aside outward: never across the other foot.)
                let dx = if h.kind == Kind::Foot && dir != 0.0 {
                    dir
                } else if h.x >= o.x {
                    1.0
                } else {
                    -1.0
                };
                h.x += dx * 0.08;
            }
            None => break,
        }
    }
    holds.push(h);
    holds.len() - 1
}

pub fn line_index(line: Line) -> usize {
    if line == Line::Hard { 1 } else { 0 }
}

/// A hold's grip point in the world (on its top, toward the climber).
pub fn grip_point(h: &Hold, wall_z: f32) -> Vec3 {
    let out = match h.kind {
        Kind::Jug => 0.07,
        Kind::Sloper => 0.06,
        Kind::Crimp | Kind::Pocket => 0.035,
        Kind::Foot => 0.05,
        Kind::Lip => 0.02,
    };
    Vec3::new(h.x, h.y + h.size * 0.2, wall_z + out)
}
