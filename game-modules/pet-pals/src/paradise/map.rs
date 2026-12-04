//! The paradise's layout, in metres on the ground (x east, z south: the
//! players start in the south facing north, -z). Pure data and the rules
//! of where people and animals can go; build.rs draws it, sim.rs walks it.
//!
//! - A sunny meadow inside a ring of hedges and lollipop trees.
//! - The pond (west of the middle) with a sandy beach on its east shore and
//!   the ducklings' nest on its north-west bank.
//! - A stream from the pond's north-east shore out to the east, with a
//!   little arched bridge; north of it the far meadow and the bunnies'
//!   burrow (also reached round the pond's west side).
//! - Flower gardens in the middle, the play area in the east (tunnels and
//!   a ball pit), shady trees round the edge (Pepper is up the big one in
//!   the west), the picnic blanket by the start.

use dadtainment_sdk::Vec2;

/// The park: an ellipse (centre, radii) inside the hedges.
pub const PARK_C: Vec2 = Vec2::new(0.0, -2.0);
pub const PARK_R: Vec2 = Vec2::new(24.0, 21.0);
/// Where people may walk to (of the park's radius).
const PARK_IN: f32 = 0.93;

pub const POND_C: Vec2 = Vec2::new(-9.0, -3.0);
pub const POND_R: Vec2 = Vec2::new(6.0, 4.5);
/// The water's level and the pond bed's depth.
pub const WATER_Y: f32 = -0.06;
pub const POND_DEPTH: f32 = 0.35;

/// The stream's middle line (from the pond's north-east shore out past the
/// hedges) and its half width.
pub const STREAM: [Vec2; 7] = [
    Vec2::new(-4.6, -6.0),
    Vec2::new(-1.0, -8.5),
    Vec2::new(3.0, -9.8),
    Vec2::new(7.0, -10.2),
    Vec2::new(11.0, -11.5),
    Vec2::new(15.0, -13.5),
    Vec2::new(20.0, -17.0),
];
pub const STREAM_HALF: f32 = 1.15;

/// The bridge: its middle, its direction along the walk (across the
/// stream), half its length and half its width.
pub const BRIDGE_C: Vec2 = Vec2::new(5.0, -10.0);
pub const BRIDGE_DIR: Vec2 = Vec2::new(0.05, -1.0);
pub const BRIDGE_HALF_LEN: f32 = 2.6;
pub const BRIDGE_HALF_W: f32 = 0.95;
/// The bridge's arch over the water (m at its middle).
pub const BRIDGE_RISE: f32 = 0.45;

pub const START: [Vec2; 2] = [Vec2::new(-0.9, 11.0), Vec2::new(0.9, 11.0)];
pub const PICNIC: Vec2 = Vec2::new(2.0, 6.5);

/// Pepper's tree (the big oak in the west) and her branch's height.
pub const KITTEN_TREE: Vec2 = Vec2::new(-15.0, 7.5);
pub const BRANCH_Y: f32 = 1.75;
/// Clover's burrow in the far meadow.
pub const BURROW: Vec2 = Vec2::new(9.0, -16.0);
/// The ducklings' nest on the pond's north-west bank.
pub const NEST: Vec2 = Vec2::new(-14.0, -7.2);
/// The play area: the ball pit, the two tunnels (middle, direction).
pub const BALL_PIT: Vec2 = Vec2::new(12.5, 1.5);
pub const BALL_PIT_R: f32 = 1.5;
pub const TUNNELS: [(Vec2, f32); 2] = [(Vec2::new(13.6, 4.4), 0.3), (Vec2::new(15.2, -1.6), -0.9)];
pub const TUNNEL_LEN: f32 = 2.2;
pub const TUNNEL_R: f32 = 0.42;
/// The flower beds (centre, radii).
pub const BEDS: [(Vec2, Vec2); 4] = [
    (Vec2::new(-3.0, 3.0), Vec2::new(2.4, 1.5)),
    (Vec2::new(5.5, 5.0), Vec2::new(2.0, 1.3)),
    (Vec2::new(16.0, 6.0), Vec2::new(2.2, 1.4)),
    (Vec2::new(-7.0, -14.0), Vec2::new(2.6, 1.5)),
];

/// The shady trees (trunk at, size): the first is Pepper's.
pub const TREES: [(Vec2, f32); 12] = [
    (KITTEN_TREE, 1.35),
    (Vec2::new(-7.0, 11.5), 1.0),
    (Vec2::new(16.5, 9.5), 1.1),
    (Vec2::new(-20.0, -3.0), 1.0),
    (Vec2::new(1.5, -15.5), 1.05),
    (Vec2::new(17.5, -7.5), 0.95),
    (Vec2::new(-11.0, -14.5), 1.1),
    (Vec2::new(20.5, 1.5), 0.9),
    (Vec2::new(-19.0, 8.5), 0.85),
    (Vec2::new(13.5, -19.0), 0.9),
    (Vec2::new(-3.0, -19.5), 1.0),
    (Vec2::new(9.0, 12.5), 0.9),
];
pub const TRUNK_R: f32 = 0.55;

/// The sandy paths (for the eye: everywhere on the grass is walkable).
pub const PATHS: [&[Vec2]; 5] = [
    &[
        Vec2::new(0.0, 14.0),
        Vec2::new(0.6, 9.0),
        PICNIC,
        Vec2::new(0.5, 3.5),
        Vec2::new(-1.5, 0.0),
        Vec2::new(-2.8, -1.4),
    ],
    &[
        Vec2::new(0.5, 3.5),
        Vec2::new(5.0, 2.0),
        Vec2::new(9.0, 0.8),
        Vec2::new(11.0, 0.0),
    ],
    &[
        Vec2::new(9.0, 0.8),
        Vec2::new(6.5, -3.5),
        Vec2::new(5.2, -7.0),
    ],
    &[
        Vec2::new(4.8, -13.0),
        Vec2::new(6.0, -15.0),
        Vec2::new(8.2, -15.2),
    ],
    &[
        Vec2::new(0.6, 9.0),
        Vec2::new(-5.0, 8.0),
        Vec2::new(-10.0, 7.2),
        Vec2::new(-13.5, 7.0),
    ],
];
pub const PATH_HALF: f32 = 0.55;

/// Who walks: people stay out of the water, the trunks and the play
/// area's things; the animals may go into the ball pit and the tunnels,
/// and ducklings swim.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Foot {
    Person,
    Animal,
    Swimmer,
}

/// The pond's normalised radius at p (1 on its shore).
pub fn pond_r(p: Vec2) -> f32 {
    ((p - POND_C) / POND_R).length()
}

/// Inside the pond, `margin` metres out from its shore (roughly).
pub fn in_pond(p: Vec2, margin: f32) -> bool {
    ((p - POND_C) / (POND_R + Vec2::splat(margin))).length() < 1.0
}

/// The distance from p to a polyline, and the parameter along it (0..1).
pub fn to_line(p: Vec2, line: &[Vec2]) -> (f32, f32) {
    let total: f32 = line.windows(2).map(|w| w[0].distance(w[1])).sum();
    let (mut best, mut at, mut run) = (f32::MAX, 0.0, 0.0);
    for w in line.windows(2) {
        let d = w[1] - w[0];
        let len2 = d.length_squared().max(1e-6);
        let t = ((p - w[0]).dot(d) / len2).clamp(0.0, 1.0);
        let q = w[0] + d * t;
        let dist = p.distance(q);
        if dist < best {
            best = dist;
            at = (run + t * len2.sqrt()) / total.max(1e-6);
        }
        run += len2.sqrt();
    }
    (best, at)
}

pub fn stream_dist(p: Vec2) -> f32 {
    to_line(p, &STREAM).0
}

/// The bridge's frame at p: (along, across) in metres from its middle.
pub fn bridge_local(p: Vec2) -> Vec2 {
    let d = BRIDGE_DIR.normalize();
    let n = Vec2::new(-d.y, d.x);
    let q = p - BRIDGE_C;
    Vec2::new(q.dot(d), q.dot(n))
}

pub fn on_bridge(p: Vec2) -> bool {
    let l = bridge_local(p);
    l.x.abs() <= BRIDGE_HALF_LEN && l.y.abs() <= BRIDGE_HALF_W
}

/// The ground's height at p for someone walking there (the bridge's arch;
/// the pond's water for a swimmer).
pub fn ground_y(p: Vec2) -> f32 {
    if on_bridge(p) {
        let l = bridge_local(p);
        let u = (l.x / BRIDGE_HALF_LEN).clamp(-1.0, 1.0);
        return 0.12 + BRIDGE_RISE * (1.0 - u * u);
    }
    0.0
}

/// Inside the park's hedges (the walkable part).
pub fn in_park(p: Vec2) -> bool {
    ((p - PARK_C) / PARK_R).length() < PARK_IN
}

/// Can `foot` stand at p?
pub fn walkable(p: Vec2, foot: Foot) -> bool {
    if !in_park(p) {
        return false;
    }
    if on_bridge(p) {
        return true;
    }
    let wet = in_pond(p, 0.35) || stream_dist(p) < STREAM_HALF + 0.25;
    if wet {
        // Ducklings swim in the pond, and paddle out over its shore (the
        // stream is too quick for them).
        return foot == Foot::Swimmer && in_pond(p, 0.4);
    }
    if TREES
        .iter()
        .any(|(t, s)| p.distance(*t) < TRUNK_R * s + 0.15)
    {
        return false;
    }
    if foot == Foot::Person {
        if p.distance(BALL_PIT) < BALL_PIT_R + 0.3 {
            return false;
        }
        for (c, a) in TUNNELS {
            let d = Vec2::from_angle(a);
            let q = p - c;
            if q.dot(d).abs() < TUNNEL_LEN * 0.5 + 0.2 && q.perp_dot(d).abs() < TUNNEL_R + 0.3 {
                return false;
            }
        }
        if p.distance(BURROW) < 1.1 || p.distance(NEST) < 0.7 {
            return false;
        }
    }
    true
}

/// A step from `from` by `step`, sliding along whatever is in the way
/// (never into it): the new place.
pub fn slide(from: Vec2, step: Vec2, foot: Foot) -> Vec2 {
    let to = from + step;
    if walkable(to, foot) {
        return to;
    }
    for s in [Vec2::new(step.x, 0.0), Vec2::new(0.0, step.y)] {
        if s.length() > 1e-5 && walkable(from + s, foot) {
            return from + s;
        }
    }
    // Round the corner a little either way.
    for a in [0.6f32, -0.6, 1.1, -1.1] {
        let s = Vec2::from_angle(a).rotate(step) * 0.7;
        if walkable(from + s, foot) {
            return from + s;
        }
    }
    from
}

/// The nearest walkable place to p (searching outwards).
pub fn nearest_walkable(p: Vec2, foot: Foot) -> Vec2 {
    if walkable(p, foot) {
        return p;
    }
    for r in 1..40 {
        let r = r as f32 * 0.25;
        for k in 0..16 {
            let q = p + Vec2::from_angle(k as f32 / 16.0 * std::f32::consts::TAU) * r;
            if walkable(q, foot) {
                return q;
            }
        }
    }
    PICNIC
}

// ---- the way round (the autopilot and the guide) ---------------------------------

/// Waypoints people can walk between in a straight line.
pub const WAYS: [Vec2; 15] = [
    Vec2::new(0.0, 11.0),   // 0 the start
    PICNIC,                 // 1 the picnic blanket
    Vec2::new(-0.5, 1.0),   // 2 the gardens
    Vec2::new(-2.2, -1.2),  // 3 the beach
    Vec2::new(9.0, 3.5),    // 4 the play area
    Vec2::new(5.2, -6.6),   // 5 the bridge, south end
    Vec2::new(4.8, -13.4),  // 6 the bridge, north end
    Vec2::new(8.0, -14.0),  // 7 by the burrow
    Vec2::new(-13.0, 6.0),  // 8 by Pepper's tree
    Vec2::new(-11.5, 3.0),  // 9 the pond's south-west
    Vec2::new(-17.0, -3.0), // 10 the pond's west
    Vec2::new(-14.0, -9.5), // 11 by the nest
    Vec2::new(-7.0, -11.0), // 12 the far meadow, west
    Vec2::new(-6.5, 2.4),   // 13 the pond's south shore
    Vec2::new(11.0, -1.2),  // 14 the play area, south
];

/// Which waypoints see each other.
pub const LINKS: [(usize, usize); 19] = [
    (0, 1),
    (1, 2),
    (2, 3),
    (2, 4),
    (1, 4),
    (4, 5),
    (5, 6),
    (6, 7),
    (1, 8),
    (8, 9),
    (9, 10),
    (10, 11),
    (11, 12),
    (12, 6),
    (2, 13),
    (13, 9),
    (3, 13),
    (4, 14),
    (14, 5),
];

/// Is the straight walk from a to b clear?
pub fn clear(a: Vec2, b: Vec2, foot: Foot) -> bool {
    let n = (a.distance(b) / 0.25).ceil().max(1.0) as usize;
    (0..=n).all(|i| walkable(a.lerp(b, i as f32 / n as f32), foot))
}

/// The next place to walk towards on the way from `from` to `to`: `to`
/// itself if it's in clear sight, else the first waypoint of the shortest
/// way round.
pub fn next_on_way(from: Vec2, to: Vec2) -> Vec2 {
    if clear(from, to, Foot::Person) {
        return to;
    }
    let seen = |p: Vec2| -> Vec<usize> {
        (0..WAYS.len())
            .filter(|&i| clear(p, WAYS[i], Foot::Person))
            .collect()
    };
    let starts = seen(from);
    let ends = seen(to);
    if starts.is_empty() || ends.is_empty() {
        return to;
    }
    // Dijkstra over the waypoints from everything `from` sees.
    let n = WAYS.len();
    let mut dist = vec![f32::MAX; n];
    let mut first = vec![usize::MAX; n];
    let mut done = vec![false; n];
    for &s in &starts {
        dist[s] = from.distance(WAYS[s]);
        first[s] = s;
    }
    for _ in 0..n {
        let Some(u) = (0..n)
            .filter(|&i| !done[i] && dist[i] < f32::MAX)
            .min_by(|a, b| dist[*a].total_cmp(&dist[*b]))
        else {
            break;
        };
        done[u] = true;
        for (a, b) in LINKS {
            let v = if a == u {
                b
            } else if b == u {
                a
            } else {
                continue;
            };
            let d = dist[u] + WAYS[u].distance(WAYS[v]);
            if d < dist[v] {
                dist[v] = d;
                first[v] = first[u];
            }
        }
    }
    let best = ends
        .iter()
        .copied()
        .filter(|&e| dist[e] < f32::MAX)
        .min_by(|a, b| {
            (dist[*a] + WAYS[*a].distance(to)).total_cmp(&(dist[*b] + WAYS[*b].distance(to)))
        });
    match best {
        Some(e) => {
            let f = first[e];
            // Already at that waypoint: on to the next one along.
            if from.distance(WAYS[f]) < 0.8 && f != e {
                step_after(f, e, &dist)
            } else {
                WAYS[f]
            }
        }
        None => to,
    }
}

/// The waypoint after `at` on the shortest way to `end` (dist from the start).
fn step_after(at: usize, end: usize, _dist: &[f32]) -> Vec2 {
    // A small search from `at` to `end` over the links.
    let n = WAYS.len();
    let mut d = vec![f32::MAX; n];
    let mut prev = vec![usize::MAX; n];
    let mut done = vec![false; n];
    d[at] = 0.0;
    for _ in 0..n {
        let Some(u) = (0..n)
            .filter(|&i| !done[i] && d[i] < f32::MAX)
            .min_by(|a, b| d[*a].total_cmp(&d[*b]))
        else {
            break;
        };
        done[u] = true;
        for (a, b) in LINKS {
            let v = if a == u {
                b
            } else if b == u {
                a
            } else {
                continue;
            };
            let nd = d[u] + WAYS[u].distance(WAYS[v]);
            if nd < d[v] {
                d[v] = nd;
                prev[v] = u;
            }
        }
    }
    let mut v = end;
    while prev[v] != at && prev[v] != usize::MAX {
        v = prev[v];
    }
    WAYS[v]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_waypoints_and_their_links_are_walkable() {
        for (i, w) in WAYS.iter().enumerate() {
            assert!(walkable(*w, Foot::Person), "waypoint {i} at {w:?}");
        }
        for (a, b) in LINKS {
            assert!(clear(WAYS[a], WAYS[b], Foot::Person), "{a}-{b}");
        }
        for s in START {
            assert!(walkable(s, Foot::Person));
        }
    }

    #[test]
    fn the_stream_is_crossed_only_by_the_bridge() {
        // Straight across the stream away from the bridge: blocked.
        assert!(!clear(
            Vec2::new(11.0, -8.0),
            Vec2::new(11.0, -14.5),
            Foot::Person
        ));
        // Over the bridge: fine.
        assert!(clear(WAYS[5], WAYS[6], Foot::Person));
        assert!(ground_y(BRIDGE_C) > 0.4);
    }

    #[test]
    fn every_place_is_reached_from_the_start() {
        let mut p = START[0];
        for target in [
            BURROW + Vec2::new(-1.2, 1.4),
            NEST + Vec2::new(1.4, -1.2),
            KITTEN_TREE + Vec2::new(1.8, -1.0),
            BALL_PIT + Vec2::new(-2.2, 0.0),
        ] {
            let mut steps = 0;
            while p.distance(target) > 0.5 && steps < 4000 {
                let next = next_on_way(p, target);
                let d = next - p;
                p = slide(p, d.normalize_or_zero() * d.length().min(0.1), Foot::Person);
                steps += 1;
            }
            assert!(
                p.distance(target) <= 0.5,
                "stuck at {p:?} on the way to {target:?}"
            );
        }
    }

    #[test]
    fn ducklings_swim_and_people_do_not() {
        let mid = POND_C + Vec2::new(1.0, 0.5);
        assert!(walkable(mid, Foot::Swimmer));
        assert!(!walkable(mid, Foot::Person) && !walkable(mid, Foot::Animal));
        assert!(!walkable(KITTEN_TREE, Foot::Person));
    }
}
