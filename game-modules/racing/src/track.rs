//! The three circuits: a
//! closed Catmull-Rom centreline sampled every metre, its heading and
//! curvature, the racing line (lateral offset, + right of travel), the
//! speed profile along it, the corners (turn-in, apex, exit), the kerbs,
//! the run-off widths and the three sectors.
//!
//! Heading convention (the kit's): yaw 0 faces -Z, +yaw turns left;
//! the right vector is (cos yaw, 0, -sin yaw).

use dadtainment_sdk::scene3d::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Id {
    Harbour,
    Parkland,
    Ridge,
}

impl Id {
    pub const ALL: [Id; 3] = [Id::Harbour, Id::Parkland, Id::Ridge];
    pub fn key(self) -> &'static str {
        match self {
            Id::Harbour => "harbour",
            Id::Parkland => "parkland",
            Id::Ridge => "ridge",
        }
    }
    pub fn from_key(k: &str) -> Option<Id> {
        Id::ALL.into_iter().find(|i| i.key() == k)
    }
}

/// How the edges are dressed.
#[derive(Clone, Copy, Debug)]
pub struct Edge {
    pub verge: f32,
    pub corner_extra: f32,
    /// The barrier's bottom, top and thickness.
    pub bar: (f32, f32, f32),
    pub fence: bool,
}

pub struct Def {
    pub id: Id,
    pub name: &'static str,
    pub short: &'static str,
    pub width: f32,
    pub vmax: f32,
    pub alat: f32,
    /// Control points (x, z, y).
    pub pts: &'static [(f32, f32, f32)],
    pub corners: &'static [(usize, &'static str)],
    pub signature: usize,
    pub conditions: &'static str,
    pub edge: Edge,
    pub wet: bool,
}

pub static DEFS: [Def; 3] = [
    Def {
        id: Id::Harbour,
        name: "Harbour Street Circuit",
        short: "Harbour",
        width: 10.0,
        vmax: 24.0,
        alat: 9.0,
        pts: &[
            (-120.0, 0.0, 0.0),
            (-40.0, 0.0, 0.0),
            (40.0, 0.0, 0.0),
            (120.0, 0.0, 0.0),
            (160.0, 4.0, 0.0),
            (180.0, 18.0, 0.0),
            (184.0, 40.0, 0.0),
            (168.0, 58.0, 0.0),
            (120.0, 64.0, 0.0),
            (70.0, 66.0, 0.0),
            (40.0, 72.0, 0.0),
            (14.0, 84.0, 0.0),
            (-10.0, 88.0, 0.0),
            (-32.0, 104.0, 0.0),
            (-55.0, 100.0, 0.0),
            (-75.0, 116.0, 0.0),
            (-105.0, 116.0, 0.0),
            (-140.0, 104.0, 0.0),
            (-168.0, 80.0, 0.0),
            (-178.0, 48.0, 0.0),
            (-166.0, 16.0, 0.0),
        ],
        corners: &[
            (5, "Breakwater Hairpin"),
            (10, "Drawbridge Kink"),
            (13, "Fish Market Esses"),
            (18, "Old Town Bend"),
        ],
        signature: 5,
        conditions: "Bright afternoon, dry",
        edge: Edge {
            verge: 2.6,
            corner_extra: 7.0,
            bar: (0.0, 1.05, 0.5),
            fence: true,
        },
        wet: false,
    },
    Def {
        id: Id::Parkland,
        name: "Oakwood Parkland Circuit",
        short: "Oakwood Parkland",
        width: 12.0,
        vmax: 30.0,
        alat: 11.0,
        pts: &[
            (-80.0, 0.0, 0.0),
            (0.0, 0.0, 0.0),
            (90.0, 0.0, 0.0),
            (150.0, 10.0, 0.0),
            (184.0, 50.0, 0.0),
            (178.0, 96.0, 0.0),
            (200.0, 136.0, 0.0),
            (186.0, 178.0, 0.0),
            (140.0, 204.0, 0.0),
            (80.0, 200.0, 0.0),
            (36.0, 214.0, 0.0),
            (-40.0, 210.0, 0.0),
            (-110.0, 196.0, 0.0),
            (-150.0, 170.0, 0.0),
            (-160.0, 132.0, 0.0),
            (-132.0, 112.0, 0.0),
            (-140.0, 76.0, 0.0),
            (-130.0, 30.0, 0.0),
        ],
        corners: &[
            (4, "Beacon Sweep"),
            (6, "Oakwood Esses"),
            (9, "Lake Double-Apex"),
            (14, "Keeper's Hairpin"),
        ],
        signature: 6,
        conditions: "Golden hour, dry",
        edge: Edge {
            verge: 4.0,
            corner_extra: 12.0,
            bar: (0.42, 0.78, 0.08),
            fence: false,
        },
        wet: false,
    },
    Def {
        id: Id::Ridge,
        name: "Ridgeback Hill Circuit",
        short: "Ridgeback Hill",
        width: 10.0,
        vmax: 22.0,
        alat: 8.0,
        pts: &[
            (-60.0, 0.0, 0.0),
            (20.0, 0.0, 1.0),
            (80.0, 4.0, 4.0),
            (112.0, 24.0, 7.0),
            (104.0, 54.0, 10.0),
            (128.0, 80.0, 14.0),
            (160.0, 92.0, 17.0),
            (186.0, 112.0, 18.0),
            (178.0, 140.0, 16.0),
            (148.0, 142.0, 13.0),
            (120.0, 124.0, 10.0),
            (84.0, 132.0, 7.0),
            (44.0, 150.0, 5.0),
            (4.0, 140.0, 3.0),
            (-34.0, 112.0, 2.0),
            (-56.0, 80.0, 1.0),
            (-92.0, 56.0, 0.0),
            (-100.0, 22.0, 0.0),
        ],
        corners: &[
            (4, "Chapel Climb"),
            (7, "Quarry Hairpin"),
            (11, "Crest Kink"),
            (15, "Long Valley Left"),
        ],
        signature: 7,
        conditions: "Overcast, wet",
        edge: Edge {
            verge: 3.0,
            corner_extra: 9.0,
            bar: (0.42, 0.78, 0.08),
            fence: false,
        },
        wet: true,
    },
];

pub fn def(id: Id) -> &'static Def {
    DEFS.iter().find(|d| d.id == id).unwrap()
}

/// A named corner on the built track: its marker points (sample indices).
#[derive(Clone, Debug)]
pub struct Corner {
    pub name: &'static str,
    pub turn_in: usize,
    pub apex: usize,
    pub exit: usize,
    /// +1 a left-hander (the inside on the left, -x), -1 a right-hander.
    pub left: bool,
    pub signature: bool,
}

pub struct Track {
    pub id: Id,
    pub n: usize,
    pub ds: f32,
    pub length: f32,
    pub width: f32,
    pub p: Vec<Vec3>,
    pub yaw: Vec<f32>,
    /// Smoothed curvature, + left.
    pub curv: Vec<f32>,
    /// The racing line's lateral offset (+ right of travel).
    pub lat: Vec<f32>,
    /// The speed profile on the racing line (m/s).
    pub v: Vec<f32>,
    pub tight: Vec<bool>,
    /// Run-off width each side [left, right] beyond the track's edge.
    pub edge_w: Vec<[f32; 2]>,
    pub corners: Vec<Corner>,
    pub lap_time: f32,
    /// The control point each sample came from.
    pub cid: Vec<usize>,
}

fn wrapi(i: isize, n: usize) -> usize {
    i.rem_euclid(n as isize) as usize
}

pub fn wrap_angle(a: f32) -> f32 {
    let t = std::f32::consts::TAU;
    (a + std::f32::consts::PI).rem_euclid(t) - std::f32::consts::PI
}

/// A closed Catmull-Rom through the points, resampled evenly every `step`.
fn catmull(pts: &[(f32, f32, f32)], step: f32) -> (Vec<Vec3>, Vec<usize>, f32) {
    let n = pts.len();
    let p = |i: usize| Vec3::new(pts[i % n].0, pts[i % n].1, pts[i % n].2);
    let mut out = Vec::new();
    let mut ids = Vec::new();
    for i in 0..n {
        let (p0, p1, p2, p3) = (p(i + n - 1), p(i), p(i + 1), p(i + 2));
        let d = Vec3::new(p1.x - p2.x, p1.y - p2.y, 0.0).length();
        let k = ((d / step * 1.5) as usize).max(2);
        for j in 0..k {
            let t = j as f32 / k as f32;
            let (t2, t3) = (t * t, t * t * t);
            let q = 0.5
                * ((2.0 * p1)
                    + (-p0 + p2) * t
                    + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
                    + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3);
            out.push(q);
            ids.push(i);
        }
    }
    let m0 = out.len();
    let mut l = vec![0.0f32];
    for i in 0..m0 {
        let (a, b) = (out[i], out[(i + 1) % m0]);
        l.push(l[i] + ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt());
    }
    let total = l[m0];
    let m = (total / step) as usize;
    let mut res = Vec::with_capacity(m);
    let mut rid = Vec::with_capacity(m);
    let mut j = 0;
    for i in 0..m {
        let s = i as f32 * total / m as f32;
        while l[j + 1] < s {
            j += 1;
        }
        let f = (s - l[j]) / (l[j + 1] - l[j]).max(1e-6);
        let (a, b) = (out[j], out[(j + 1) % m0]);
        res.push(a + (b - a) * f);
        rid.push(ids[j]);
    }
    (res, rid, total)
}

fn smooth(a: &[f32], w: isize) -> Vec<f32> {
    let n = a.len();
    (0..n)
        .map(|i| (-w..=w).map(|k| a[wrapi(i as isize + k, n)]).sum::<f32>() / (2 * w + 1) as f32)
        .collect()
}

impl Track {
    pub fn build(id: Id) -> Track {
        let d = def(id);
        let (raw, cid, total) = catmull(d.pts, 1.0);
        let n = raw.len();
        let ds = total / n as f32;
        // The spline's (x, z, y) to world (x, y, z).
        let p: Vec<Vec3> = raw.iter().map(|q| Vec3::new(q.x, q.z, q.y)).collect();
        let yaw: Vec<f32> = (0..n)
            .map(|i| {
                let (a, b) = (p[wrapi(i as isize - 1, n)], p[(i + 1) % n]);
                (-(b.x - a.x)).atan2(-(b.z - a.z))
            })
            .collect();
        let curv: Vec<f32> = (0..n)
            .map(|i| wrap_angle(yaw[(i + 1) % n] - yaw[wrapi(i as isize - 1, n)]) / (2.0 * ds))
            .collect();
        let k = smooth(&curv, 6);
        let w = d.width;
        let lim = w / 2.0 - 1.2;
        let lat0: Vec<f32> = (0..n)
            .map(|i| {
                let apex = k[(i + 4) % n];
                let before = k[(i + 26) % n];
                let after = k[wrapi(i as isize - 30, n)];
                (-apex * 520.0 + (before + after) * 0.5 * 420.0).clamp(-lim, lim)
            })
            .collect();
        let lat = smooth(&smooth(&lat0, 18), 12);
        let mut v: Vec<f32> = (0..n)
            .map(|i| d.vmax.min((d.alat / k[i].abs().max(1e-4)).sqrt()))
            .collect();
        for _ in 0..2 {
            for i in 0..2 * n {
                let (a, b) = (i % n, (i + 1) % n);
                v[b] = v[b].min((v[a] * v[a] + 2.0 * 4.5 * ds).sqrt());
            }
            for i in (1..=2 * n).rev() {
                let (a, b) = (i % n, (i - 1) % n);
                v[b] = v[b].min((v[a] * v[a] + 2.0 * 8.0 * ds).sqrt());
            }
        }
        let lap_time = v.iter().map(|x| ds / x).sum();
        let t0: Vec<bool> = (0..n).map(|i| k[i].abs() > 1.0 / 55.0).collect();
        let tight: Vec<bool> = (0..n)
            .map(|i| (-4..=4).any(|dd| t0[wrapi(i as isize + dd, n)]))
            .collect();
        // Run-off: wider on the outside of corners.
        let mut outside = vec![0.0f32; n];
        for i in 0..n {
            if k[i].abs() > 1.0 / 70.0 {
                let sgn = if k[i] > 0.0 { 1.0 } else { -1.0 };
                for dd in -12..30isize {
                    let j = wrapi(i as isize + dd, n);
                    let ww = 1.0 - ((dd - 8).abs() - 14).max(0) as f32 / 10.0;
                    if ww > 0.0 && (outside[j] == 0.0 || (outside[j] > 0.0) == (sgn > 0.0)) {
                        outside[j] = sgn * outside[j].abs().max(ww);
                    }
                }
            }
        }
        let e = d.edge;
        let edge_w = (0..n)
            .map(|i| {
                let side = |sgn: f32| {
                    let oc = outside[i];
                    e.verge
                        + if oc != 0.0 && (oc > 0.0) == (sgn > 0.0) {
                            e.corner_extra * oc.abs()
                        } else {
                            0.0
                        }
                };
                [side(-1.0), side(1.0)]
            })
            .collect();
        let mut corners = Vec::new();
        for &(ci, name) in d.corners {
            // The apex: the tightest sample of the corner's stretch (the
            // control point's own samples and their neighbours').
            // (Within 20 m of the sample nearest the control point.)
            let cp = Vec3::new(d.pts[ci].0, d.pts[ci].2, d.pts[ci].1);
            let near = (0..n)
                .min_by(|&a, &b| {
                    p[a].distance_squared(cp)
                        .total_cmp(&p[b].distance_squared(cp))
                })
                .unwrap();
            let idx: Vec<usize> = (-20..=20isize)
                .map(|o| wrapi(near as isize + o, n))
                .collect();
            let apex = *idx
                .iter()
                .max_by(|&&a, &&b| k[a].abs().total_cmp(&k[b].abs()))
                .unwrap();
            let span = |dir: isize| {
                let mut j = apex as isize;
                for step in 1..80 {
                    j = apex as isize + dir * step;
                    if k[wrapi(j, n)].abs() < k[apex].abs() * 0.35 {
                        break;
                    }
                }
                wrapi(j, n)
            };
            let turn_in = wrapi(span(-1) as isize - 6, n);
            let exit = wrapi(span(1) as isize + 10, n);
            corners.push(Corner {
                name,
                turn_in,
                apex,
                exit,
                left: k[apex] > 0.0,
                signature: ci == d.signature,
            });
        }
        Track {
            id,
            n,
            ds,
            length: total,
            width: w,
            p,
            yaw,
            curv: k,
            lat,
            v,
            tight,
            edge_w,
            corners,
            lap_time,
            cid,
        }
    }

    pub fn def(&self) -> &'static Def {
        def(self.id)
    }

    /// The sample index at distance `s` (wraps), and the fraction to the next.
    pub fn idx(&self, s: f32) -> (usize, usize, f32) {
        let u = (s / self.ds).rem_euclid(self.n as f32);
        let i = (u as usize).min(self.n - 1);
        (i, (i + 1) % self.n, u - i as f32)
    }

    /// The centreline point and heading at `s`.
    pub fn frame(&self, s: f32) -> (Vec3, f32) {
        let (i, j, f) = self.idx(s);
        (
            self.p[i].lerp(self.p[j], f),
            self.yaw[i] + wrap_angle(self.yaw[j] - self.yaw[i]) * f,
        )
    }

    pub fn right(yaw: f32) -> Vec3 {
        Vec3::new(yaw.cos(), 0.0, -yaw.sin())
    }

    pub fn forward(yaw: f32) -> Vec3 {
        Vec3::new(-yaw.sin(), 0.0, -yaw.cos())
    }

    /// The point `l` right of the centreline at `s`, `dy` up.
    pub fn at(&self, s: f32, l: f32, dy: f32) -> Vec3 {
        let (p, y) = self.frame(s);
        p + Self::right(y) * l + Vec3::Y * dy
    }

    pub fn lerp(&self, a: &[f32], s: f32) -> f32 {
        let (i, j, f) = self.idx(s);
        a[i] + (a[j] - a[i]) * f
    }

    pub fn line(&self, s: f32) -> f32 {
        self.lerp(&self.lat, s)
    }

    pub fn speed(&self, s: f32) -> f32 {
        self.lerp(&self.v, s)
    }

    pub fn curvature(&self, s: f32) -> f32 {
        self.lerp(&self.curv, s)
    }

    /// The run-off's width on a side (-1 left, +1 right) at `s`.
    pub fn runoff(&self, s: f32, side: f32) -> f32 {
        let (i, _, _) = self.idx(s);
        self.edge_w[i][(side > 0.0) as usize]
    }

    /// Which third of the lap (0..2) `s` is in.
    pub fn sector(&self, s: f32) -> usize {
        ((s.rem_euclid(self.length) / self.length * 3.0) as usize).min(2)
    }

    /// Ground height at `s` (the ridge climbs).
    pub fn height(&self, s: f32) -> f32 {
        self.frame(s).0.y
    }

    pub fn s_of(&self, i: usize) -> f32 {
        i as f32 * self.ds
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_three_circuits_build_like_the_maps() {
        for id in Id::ALL {
            let t = Track::build(id);
            println!(
                "{:?}: {:.0} m, lap {:.1} s, n {}, corners {:?}",
                id,
                t.length,
                t.lap_time,
                t.n,
                t.corners
                    .iter()
                    .map(|c| (c.name, c.turn_in, c.apex, c.exit))
                    .collect::<Vec<_>>()
            );
            assert!(t.length > 600.0 && t.length < 1400.0);
            assert!(t.lap_time > 30.0 && t.lap_time < 70.0);
            assert_eq!(t.corners.len(), 4);
            assert!(t.corners.iter().filter(|c| c.signature).count() == 1);
            for c in &t.corners {
                let (a, b, e) = (t.s_of(c.turn_in), t.s_of(c.apex), t.s_of(c.exit));
                let fwd = |x: f32, y: f32| (y - x).rem_euclid(t.length);
                assert!(
                    fwd(a, b) < 120.0 && fwd(b, e) < 120.0,
                    "{} {a} {b} {e}",
                    c.name
                );
            }
            // The line stays on the road.
            assert!(t.lat.iter().all(|l| l.abs() <= t.width / 2.0 - 1.0));
        }
        // Harbour as on its map: about 836 m.
        let h = Track::build(Id::Harbour);
        assert!((h.length - 836.0).abs() < 25.0, "{}", h.length);
    }

    #[test]
    fn the_harbour_starts_down_the_pit_straight() {
        let t = Track::build(Id::Harbour);
        let (p, y) = t.frame(0.0);
        assert!(p.x < -100.0 && p.z.abs() < 2.0);
        // Travelling +x.
        assert!(Track::forward(y).x > 0.95, "{:?}", Track::forward(y));
    }
}
