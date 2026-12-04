//! The town's layout: where the spots, the houses, the lamps, the string
//! lights, the fountain, the bandstand and the trees are. One town, built
//! once: the town square, then the bakery street running on from it, then
//! the park with its bandstand, and a rooftop at the end of the street
//! looking out over the park, where the fireworks go up.
//!
//! The street runs along -Z (down the street, away from the camera); +Y is
//! up; metres. The ground shader reads the same regions (shaders.rs).

use dadtainment_sdk::scene3d::{Quat, Vec3};

use crate::party::Rand;

/// The square: its half width, and where it ends (the street begins).
pub const SQUARE_HALF: f32 = 17.0;
pub const SQUARE_NEAR: f32 = 12.0;
pub const SQUARE_FAR: f32 = -18.0;
/// The bakery street's half width, and where the park begins.
pub const STREET_HALF: f32 = 7.5;
pub const PARK_NEAR: f32 = -58.0;
pub const PARK_FAR: f32 = -112.0;
pub const PARK_HALF: f32 = 24.0;
/// The bandstand in the park, and the fountain in the square.
pub const BANDSTAND: Vec3 = Vec3::new(0.0, 0.0, -88.0);
pub const BANDSTAND_R: f32 = 4.6;
pub const FOUNTAIN: Vec3 = Vec3::new(-8.5, 0.0, -10.0);
/// The rooftop: the house at the street's end on the right.
pub const ROOF_MIN: (f32, f32) = (7.5, -58.0);
pub const ROOF_MAX: (f32, f32) = (17.5, -48.5);
pub const ROOF_Y: f32 = 10.4;
/// The flat-roofed house across the street from it (zombies cheer there).
pub const NEIGHBOUR: ((f32, f32), (f32, f32)) = ((-17.5, -58.0), (-7.5, -50.0));
pub const NEIGHBOUR_Y: f32 = 9.0;

/// A place the players stand: where, which way they face (radians about
/// +Y; 0 faces -Z, down the street) (its name is the creature's: creature.rs).
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub origin: Vec3,
    pub yaw: f32,
}

impl Spot {
    /// Ahead, and to the right, on the ground.
    pub fn forward(&self) -> Vec3 {
        Quat::from_rotation_y(self.yaw) * -Vec3::Z
    }
    pub fn right(&self) -> Vec3 {
        Quat::from_rotation_y(self.yaw) * Vec3::X
    }
    /// A point `x` right, `y` up and `z` ahead of the origin.
    pub fn at(&self, x: f32, y: f32, z: f32) -> Vec3 {
        self.origin + self.right() * x + Vec3::Y * y + self.forward() * z
    }
}

/// The three street spots, then the rooftop.
pub fn spot(k: usize) -> Spot {
    match k {
        0 => Spot {
            origin: Vec3::new(0.0, 0.0, 0.0),
            yaw: 0.0,
        },
        1 => Spot {
            origin: Vec3::new(0.0, 0.0, -36.0),
            yaw: 0.0,
        },
        2 => Spot {
            origin: Vec3::new(0.0, 0.0, -72.0),
            yaw: 0.0,
        },
        // On the rooftop, looking out over the park (turned a little left,
        // towards the bandstand).
        _ => Spot {
            origin: Vec3::new(12.2, ROOF_Y, -54.0),
            yaw: 0.36,
        },
    }
}

/// Which street spot a point is nearest (the façades' and the lights'
/// "lit" by spot).
#[cfg(test)]
pub fn spot_of(z: f32) -> usize {
    if z > SQUARE_FAR - 1.0 {
        0
    } else if z > PARK_NEAR + 2.0 {
        1
    } else {
        2
    }
}

/// A house: its footprint, its height, its wall colour (linear) and style.
#[derive(Clone, Copy, Debug)]
pub struct House {
    pub min: (f32, f32),
    pub max: (f32, f32),
    pub height: f32,
    pub wall: Vec3,
    pub style: Style,
    /// A pitched roof along x (true) or z, or flat.
    pub roof: Roof,
    pub seed: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    Plaster,
    Brick,
    /// The bakery: a big lit shop window, an awning.
    Bakery,
    /// Shops on the ground floor (the square's and the street's).
    Shops,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Roof {
    Flat,
    /// A gable whose ridge runs along x, or along z.
    AlongX,
    AlongZ,
}

/// Old town colours: plaster in ochre, cream, dusty rose, sage and slate
/// blue; brick in two reds.
const PLASTER: [[f32; 3]; 7] = [
    [0.78, 0.62, 0.42],
    [0.86, 0.8, 0.66],
    [0.75, 0.52, 0.48],
    [0.6, 0.66, 0.55],
    [0.55, 0.6, 0.68],
    [0.82, 0.7, 0.52],
    [0.7, 0.58, 0.62],
];
const BRICK: [[f32; 3]; 2] = [[0.55, 0.3, 0.24], [0.48, 0.32, 0.27]];

fn lin(c: [f32; 3]) -> Vec3 {
    let f = |c: f32| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    Vec3::new(f(c[0]), f(c[1]), f(c[2]))
}

/// A row of houses along a frontage: from `a` to `b` (along x or z),
/// `depth` deep away from the street (`out`: +1 or -1 on the other axis),
/// their fronts on the line `front`.
fn row(
    houses: &mut Vec<House>,
    r: &mut Rand,
    along_x: bool,
    a: f32,
    b: f32,
    front: f32,
    out: f32,
    depth: f32,
    heights: (f32, f32),
    shops: bool,
) {
    let (lo, hi) = (a.min(b), a.max(b));
    let mut p = lo;
    while p < hi - 0.5 {
        let w = r.range(6.0, 9.5).min(hi - p);
        let w = if hi - (p + w) < 4.0 { hi - p } else { w };
        let h = r.range(heights.0, heights.1);
        let (f0, f1) = (front, front + out * depth);
        let (min, max) = if along_x {
            ((p, f0.min(f1)), (p + w, f0.max(f1)))
        } else {
            ((f0.min(f1), p), (f0.max(f1), p + w))
        };
        let brick = r.f() < 0.3;
        let wall = if brick {
            lin(BRICK[(r.f() * 2.0) as usize % 2])
        } else {
            lin(PLASTER[(r.f() * 7.0) as usize % 7])
        };
        let style = if brick {
            Style::Brick
        } else if shops && r.f() < 0.6 {
            Style::Shops
        } else {
            Style::Plaster
        };
        let roof = if h > 11.5 && r.f() < 0.5 {
            Roof::Flat
        } else if along_x {
            Roof::AlongX
        } else {
            Roof::AlongZ
        };
        houses.push(House {
            min,
            max,
            height: h,
            wall,
            style,
            roof,
            seed: r.u32(),
        });
        p += w;
    }
}

/// Every house in town.
pub fn houses() -> Vec<House> {
    let mut v = Vec::new();
    let mut r = Rand::new(1234);
    let (sq, st) = (SQUARE_HALF, STREET_HALF);
    // The square: its two long sides, the far side either side of the
    // street, and a row behind the camera (seen in the puddles).
    row(
        &mut v,
        &mut r,
        false,
        SQUARE_NEAR + 10.0,
        SQUARE_FAR,
        -sq,
        -1.0,
        10.0,
        (8.5, 13.0),
        true,
    );
    row(
        &mut v,
        &mut r,
        false,
        SQUARE_NEAR + 10.0,
        SQUARE_FAR,
        sq,
        1.0,
        10.0,
        (8.5, 13.0),
        true,
    );
    row(
        &mut v,
        &mut r,
        true,
        -sq - 10.0,
        -st,
        SQUARE_FAR,
        -1.0,
        10.0,
        (9.0, 12.5),
        true,
    );
    row(
        &mut v,
        &mut r,
        true,
        st,
        sq + 10.0,
        SQUARE_FAR,
        -1.0,
        10.0,
        (9.0, 12.5),
        true,
    );
    row(
        &mut v,
        &mut r,
        true,
        -sq - 10.0,
        sq + 10.0,
        SQUARE_NEAR + 10.0,
        1.0,
        9.0,
        (9.0, 12.0),
        false,
    );
    // The bakery street: the left side, and the right side up to the
    // bakery, the bakery, then the rooftop's house at the end.
    row(
        &mut v,
        &mut r,
        false,
        SQUARE_FAR - 10.0,
        NEIGHBOUR.1.1,
        -st,
        -1.0,
        10.0,
        (7.0, 9.5),
        true,
    );
    v.push(House {
        min: NEIGHBOUR.0,
        max: NEIGHBOUR.1,
        height: NEIGHBOUR_Y,
        wall: lin([0.8, 0.68, 0.5]),
        style: Style::Shops,
        roof: Roof::Flat,
        seed: 76,
    });
    row(
        &mut v,
        &mut r,
        false,
        SQUARE_FAR - 10.0,
        -38.5,
        st,
        1.0,
        10.0,
        (7.0, 9.5),
        true,
    );
    v.push(House {
        min: (st, -46.0),
        max: (st + 10.0, -38.5),
        height: 7.6,
        wall: lin([0.86, 0.74, 0.58]),
        style: Style::Bakery,
        roof: Roof::AlongZ,
        seed: 77,
    });
    v.push(House {
        min: (st, -48.5),
        max: (st + 10.0, -46.0),
        height: 8.4,
        wall: lin([0.62, 0.66, 0.58]),
        style: Style::Plaster,
        roof: Roof::AlongZ,
        seed: 78,
    });
    v.push(House {
        min: ROOF_MIN,
        max: ROOF_MAX,
        height: ROOF_Y,
        wall: lin([0.72, 0.5, 0.44]),
        style: Style::Brick,
        roof: Roof::Flat,
        seed: 79,
    });
    // Round the park, and beyond it (the rooftop's view).
    row(
        &mut v,
        &mut r,
        false,
        PARK_NEAR,
        PARK_FAR - 10.0,
        -PARK_HALF - 4.0,
        -1.0,
        10.0,
        (9.0, 14.0),
        false,
    );
    row(
        &mut v,
        &mut r,
        false,
        PARK_NEAR,
        PARK_FAR - 10.0,
        PARK_HALF + 4.0,
        1.0,
        10.0,
        (9.0, 14.0),
        false,
    );
    row(
        &mut v,
        &mut r,
        true,
        -PARK_HALF - 14.0,
        PARK_HALF + 14.0,
        PARK_FAR - 6.0,
        -1.0,
        10.0,
        (10.0, 15.0),
        false,
    );
    row(
        &mut v,
        &mut r,
        true,
        -60.0,
        60.0,
        PARK_FAR - 30.0,
        -1.0,
        12.0,
        (12.0, 20.0),
        false,
    );
    v
}

/// The church tower beyond the park (a silhouette against the fireworks):
/// its footprint's middle, half width, the tower's and the spire's height.
pub const TOWER: (Vec3, f32, f32, f32) = (Vec3::new(-14.0, 0.0, -134.0), 3.2, 22.0, 12.0);

/// The street lamps.
pub fn lamps() -> Vec<Vec3> {
    let mut v = Vec::new();
    for x in [-14.6, 14.6] {
        for z in [6.0, -4.0, -14.0] {
            v.push(Vec3::new(x, 0.0, z));
        }
    }
    for x in [-5.8, 5.8] {
        v.push(Vec3::new(x, 0.0, -16.2));
        for z in [-25.0, -34.0, -43.0, -52.0] {
            v.push(Vec3::new(x, 0.0, z));
        }
    }
    // Along the park's path (not beside the players) and round the
    // bandstand (not the one in front of it, where the players stand).
    for x in [-2.7, 2.7] {
        for z in [-62.0, -104.0] {
            v.push(Vec3::new(x, 0.0, z));
        }
    }
    for k in RING_LAMPS {
        v.push(ring_lamp(k));
    }
    v
}

/// The lamps round the bandstand, by their place on the ring (the one
/// towards the players, 1, is left out).
const RING_LAMPS: [usize; 5] = [0, 2, 3, 4, 5];

fn ring_lamp(k: usize) -> Vec3 {
    let a = (k as f32 + 0.5) / 6.0 * std::f32::consts::TAU;
    BANDSTAND + Vec3::new(a.cos() * 12.6, 0.0, a.sin() * 12.6)
}

/// The park's trees (clear of the paths and the dancers).
pub fn trees() -> Vec<(Vec3, f32)> {
    vec![
        (Vec3::new(-9.0, 0.0, -63.0), 1.0),
        (Vec3::new(10.5, 0.0, -64.0), 1.15),
        (Vec3::new(-17.0, 0.0, -70.0), 1.25),
        (Vec3::new(17.5, 0.0, -73.0), 1.1),
        (Vec3::new(-20.0, 0.0, -83.0), 1.3),
        (Vec3::new(20.0, 0.0, -86.0), 1.2),
        (Vec3::new(-15.0, 0.0, -97.0), 1.15),
        (Vec3::new(15.0, 0.0, -99.0), 1.3),
        (Vec3::new(-7.0, 0.0, -106.0), 1.0),
        (Vec3::new(8.0, 0.0, -107.0), 1.1),
        (Vec3::new(-21.0, 0.0, -104.0), 1.2),
        (Vec3::new(21.5, 0.0, -108.0), 1.05),
    ]
}

/// A strand of string lights: its two ends and how far it sags.
#[derive(Clone, Copy, Debug)]
pub struct Strand {
    pub a: Vec3,
    pub b: Vec3,
    pub sag: f32,
    /// Bunting flags along it as well.
    pub flags: bool,
}

impl Strand {
    /// A point along it, 0..1 (a parabola: close enough to a catenary).
    pub fn at(&self, t: f32) -> Vec3 {
        self.a.lerp(self.b, t) - Vec3::Y * self.sag * 4.0 * t * (1.0 - t)
    }
}

/// The string lights of each spot (the square, the street, the park, the
/// rooftop).
pub fn strands(spot: usize) -> Vec<Strand> {
    let s = |a: Vec3, b: Vec3, sag: f32, flags: bool| Strand { a, b, sag, flags };
    match spot {
        0 => vec![
            s(
                Vec3::new(-16.6, 7.2, 1.0),
                Vec3::new(16.6, 7.6, -13.0),
                1.4,
                false,
            ),
            s(
                Vec3::new(-16.6, 7.4, -13.0),
                Vec3::new(16.6, 7.0, 1.0),
                1.4,
                false,
            ),
            s(
                Vec3::new(-16.6, 6.4, -6.0),
                Vec3::new(16.6, 6.6, -6.0),
                1.1,
                true,
            ),
            s(
                Vec3::new(-16.6, 6.8, 5.0),
                Vec3::new(16.6, 6.6, 5.5),
                1.0,
                true,
            ),
            s(
                Vec3::new(-7.2, 6.4, -17.6),
                Vec3::new(7.2, 6.6, -17.6),
                0.8,
                true,
            ),
        ],
        1 => {
            let mut v = Vec::new();
            let mut z = -21.0;
            let mut left = true;
            while z > -56.0 {
                let (xa, xb) = if left { (-7.3, 7.3) } else { (7.3, -7.3) };
                v.push(s(
                    Vec3::new(xa, 6.0, z),
                    Vec3::new(xb, 6.2, z - 4.5),
                    0.9,
                    z < -28.0 && z > -50.0,
                ));
                z -= 4.5;
                left = !left;
            }
            v
        }
        2 => {
            // From high on the bandstand's roof out to the lamps round it,
            // taut: a canopy over the parade's way, out of its camera's
            // foreground.
            let top = BANDSTAND + Vec3::Y * 5.0;
            RING_LAMPS
                .iter()
                .map(|&k| {
                    let d = (ring_lamp(k) - BANDSTAND).normalize();
                    s(
                        top + d * BANDSTAND_R * 0.6,
                        ring_lamp(k) + Vec3::Y * 3.4,
                        0.3,
                        false,
                    )
                })
                .collect()
        }
        _ => {
            let (x0, z0) = ROOF_MIN;
            let (x1, z1) = ROOF_MAX;
            let y = ROOF_Y + 1.15;
            vec![
                s(
                    Vec3::new(x0 + 0.2, y, z0 + 0.2),
                    Vec3::new(x1 - 0.2, y, z0 + 0.2),
                    0.35,
                    false,
                ),
                s(
                    Vec3::new(x0 + 0.2, y, z0 + 0.2),
                    Vec3::new(x0 + 0.2, y, z1 - 0.2),
                    0.35,
                    false,
                ),
                s(
                    Vec3::new(x1 - 0.2, y, z0 + 0.2),
                    Vec3::new(x1 - 0.2, y, z1 - 0.2),
                    0.35,
                    false,
                ),
                s(
                    Vec3::new(x0 + 1.5, ROOF_Y + 2.6, z1 - 0.6),
                    Vec3::new(x1 - 1.0, ROOF_Y + 2.4, z1 - 1.0),
                    0.5,
                    true,
                ),
            ]
        }
    }
}

/// The bulbs along a spot's strands (every ~0.55 m).
pub fn bulbs(spot: usize) -> Vec<Vec3> {
    let mut v = Vec::new();
    for st in strands(spot) {
        let n = ((st.b - st.a).length() / 0.55).max(2.0) as usize;
        for k in 0..=n {
            v.push(st.at(k as f32 / n as f32) - Vec3::Y * 0.06);
        }
    }
    v
}

/// Where the party's real lights hang at each spot (the bulbs glow
/// anyway; these light the street): the brightest places among them.
pub fn party_lights(spot: usize) -> Vec<Vec3> {
    match spot {
        0 => vec![
            Vec3::new(0.0, 5.6, -9.0),
            Vec3::new(-7.0, 5.5, -6.0),
            Vec3::new(7.0, 5.5, -11.0),
            Vec3::new(0.0, 5.4, -3.5),
        ],
        1 => vec![
            Vec3::new(0.0, 5.2, -45.0),
            Vec3::new(0.0, 5.2, -40.0),
            Vec3::new(-4.0, 5.0, -50.0),
            Vec3::new(5.0, 3.0, -43.0),
        ],
        2 => vec![
            BANDSTAND + Vec3::new(0.0, 3.2, 0.0),
            BANDSTAND + Vec3::new(-7.0, 3.0, 6.0),
            BANDSTAND + Vec3::new(7.0, 3.0, 6.0),
            Vec3::new(0.0, 3.2, -76.0),
        ],
        _ => vec![
            spot_xyz(3, 0.0, 2.2, 1.5),
            spot_xyz(3, -3.0, 2.0, -2.0),
            spot_xyz(3, 3.0, 2.0, -2.0),
            spot_xyz(3, 0.0, 2.0, -5.0),
        ],
    }
}

fn spot_xyz(k: usize, x: f32, y: f32, z: f32) -> Vec3 {
    spot(k).at(x, y, z)
}
#[cfg(test)]
mod tests {
    use super::*;

    fn inside(h: &House, x: f32, z: f32, margin: f32) -> bool {
        x > h.min.0 - margin && x < h.max.0 + margin && z > h.min.1 - margin && z < h.max.1 + margin
    }

    #[test]
    fn no_house_stands_on_a_spot_its_dancers_or_its_zombies_path() {
        let hs = houses();
        for k in 0..3 {
            let o = spot(k).origin;
            for z in [0.0, -2.0, -5.0, -9.0, -12.0] {
                for x in [-6.0, -3.0, 0.0, 3.0, 6.0] {
                    for h in &hs {
                        assert!(
                            !inside(h, o.x + x, o.z + z, 0.6),
                            "spot {k} at ({x}, {z}) in a house {h:?}"
                        );
                    }
                }
            }
            for &(x, z) in crate::party::DANCE_SPOTS.iter() {
                for h in &hs {
                    assert!(
                        !inside(h, o.x + x, o.z + z, 0.4),
                        "spot {k}'s dancers at ({x}, {z})"
                    );
                }
            }
        }
    }

    #[test]
    fn the_rooftop_stands_on_its_house() {
        let r = spot(3);
        let hs = houses();
        let h = hs
            .iter()
            .find(|h| h.height == ROOF_Y)
            .expect("the rooftop's house");
        for p in [
            r.origin,
            r.at(-1.2, 0.0, 0.0),
            r.at(1.2, 0.0, 0.0),
            r.at(0.0, 0.0, -3.0),
            r.at(0.0, 0.0, 1.6),
        ] {
            assert!(inside(h, p.x, p.z, -0.4), "{p:?}");
        }
        // It looks out over the park.
        let f = r.forward();
        assert!(f.z < -0.8 && f.x < 0.0);
    }

    #[test]
    fn lamps_and_trees_keep_off_the_houses_and_the_paths() {
        let hs = houses();
        for l in lamps() {
            for h in &hs {
                assert!(!inside(h, l.x, l.z, 0.2), "{l:?}");
            }
        }
        for (t, _) in trees() {
            assert!(t.x.abs() > 4.0, "{t:?} on the path");
            assert!(t.distance(BANDSTAND) > 9.0, "{t:?}");
        }
    }

    #[test]
    fn every_spot_has_string_lights_and_the_street_spots_are_in_order() {
        for k in 0..4 {
            assert!(bulbs(k).len() > 30, "{k}");
            assert!(!party_lights(k).is_empty());
        }
        for k in 0..3 {
            assert_eq!(spot_of(spot(k).origin.z), k);
        }
        assert!(spot(1).origin.z < spot(0).origin.z && spot(2).origin.z < spot(1).origin.z);
    }
}
