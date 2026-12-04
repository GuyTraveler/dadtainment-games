//! The three places a show can be held, their geography and their look.
//!
//! Each is a bay of still water seen from the end of a wooden jetty: the
//! players stand on the jetty (the camera just behind and above them), the
//! launch barges float out on the water about 300 m away, and across the
//! water lies the far shore with its town, its trees and its hills. The
//! shores curve in towards the jetty at the sides, framing the bay.
//!
//! - **Moonlit Lake:** a village and its church on the far shore, wooded
//!   hills behind, far mountains, a few rowing boats; the moon high left.
//! - **Harbour Lights:** a harbour town of tall coloured houses along the
//!   quay and up the hill, sailboats at their moorings, a lighthouse on the
//!   breakwater; a warm glow of town light low in the sky.
//! - **Mountain Lake:** pines down to the water, a few chalets, and great
//!   snowy mountains behind under a sky full of stars and the Milky Way.
//!
//! The heights are a plain function of (x, z), shared by the terrain mesh,
//! the trees and the town (art.rs), and tested below. Units are metres;
//! the water is y = 0, the camera looks down -Z.

use dadtainment_sdk::scene3d::{Grade, Vec3};

/// Where the camera stands (behind and above the players on the jetty).
pub const CAMERA: Vec3 = Vec3::new(0.0, 3.4, 9.0);
/// The jetty's deck height and where the players stand on it: out near
/// the jetty's end (7.8 m from the camera), so the view shows every player
/// from about the shins up. (At 4.0, 5 m away, it showed only a grown-up's
/// head and shoulders, and a small child next to them sank below the
/// bottom edge but for their raised arms: it was hard to tell the child
/// was playing at all, or what they were doing. Further out they're smaller, and
/// the fireworks keep the frame.)
pub const DECK: f32 = 0.9;
pub const STAND_Z: f32 = 1.2;
/// The jetty's front edge (towards the water) and how far back it runs.
pub const JETTY_FRONT: f32 = -1.0;
pub const JETTY_BACK: f32 = 34.0;
pub const JETTY_HALF: f32 = 3.6;
/// The launch barges' distance out on the water.
pub const BARGE_Z: f32 = -300.0;
/// Behind the camera the near shore rises from here.
const NEAR_SHORE: f32 = 32.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Place {
    Lake,
    Harbour,
    Mountains,
}

impl Place {
    pub const ALL: [Place; 3] = [Place::Lake, Place::Harbour, Place::Mountains];

    pub fn index(self) -> usize {
        Place::ALL.iter().position(|&p| p == self).unwrap_or(0)
    }

    pub fn name(self) -> &'static str {
        match self {
            Place::Lake => "Moonlit Lake",
            Place::Harbour => "Harbour Lights",
            Place::Mountains => "Mountain Lake",
        }
    }

    /// The place's card picture: key art captured from its show.
    pub fn card_image(self) -> &'static str {
        match self {
            Place::Lake => "cards/lake.jpg",
            Place::Harbour => "cards/harbour.jpg",
            Place::Mountains => "cards/mountains.jpg",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Place::Lake => "a village by a still lake",
            Place::Harbour => "a harbour town and its boats",
            Place::Mountains => "snowy peaks and the Milky Way",
        }
    }

    /// Its id on the Play Card (and in the `place=` start option).
    pub fn id(self) -> &'static str {
        match self {
            Place::Lake => "lake",
            Place::Harbour => "harbour",
            Place::Mountains => "mountains",
        }
    }

    pub fn from_arg(s: &str) -> Option<Place> {
        match s {
            "lake" => Some(Place::Lake),
            "harbour" | "harbor" => Some(Place::Harbour),
            "mountains" | "mountain" => Some(Place::Mountains),
            _ => None,
        }
    }

    /// A seed of its own for its trees, town and hills.
    pub fn seed(self) -> u32 {
        [11, 23, 37][self.index()]
    }

    /// The far shore's line: the water reaches to this z (it curves in
    /// towards the jetty at the sides).
    pub fn shore_z(self, x: f32) -> f32 {
        // The curve flattens out at the sides (the bay's side shores).
        let x2 = (x * x).min(620.0 * 620.0);
        match self {
            Place::Lake => {
                -470.0 + 0.00085 * x2 + 18.0 * (x / 90.0).sin() + 9.0 * (x / 37.0 + 1.0).sin()
            }
            Place::Harbour => -430.0 + 0.0011 * x2 + 6.0 * (x / 120.0).sin(),
            Place::Mountains => {
                -520.0 + 0.0007 * x2 + 25.0 * (x / 110.0 + 2.0).sin() + 8.0 * (x / 29.0).sin()
            }
        }
    }

    /// How far a point is inland of the far shore (negative: on the water).
    pub fn inland(self, x: f32, z: f32) -> f32 {
        self.shore_z(x) - z
    }

    /// Where the town is: a weight 0..1 (flatter ground, no trees).
    pub fn town(self, x: f32, z: f32) -> f32 {
        let s = self.inland(x, z);
        match self {
            Place::Lake => {
                smooth(-300.0, -240.0, x)
                    * (1.0 - smooth(40.0, 110.0, x))
                    * (1.0 - smooth(110.0, 170.0, s))
            }
            Place::Harbour => {
                (1.0 - smooth(260.0, 340.0, x.abs())) * (1.0 - smooth(330.0, 420.0, s))
            }
            Place::Mountains => {
                smooth(-40.0, 10.0, x)
                    * (1.0 - smooth(170.0, 230.0, x))
                    * (1.0 - smooth(60.0, 100.0, s))
            }
        }
    }

    /// The ground's height (the water is at 0; the lake bed under it).
    pub fn height(self, x: f32, z: f32) -> f32 {
        if z > NEAR_SHORE {
            return 0.6 + (z - NEAR_SHORE) * 0.06;
        }
        let s = self.inland(x, z);
        if s < 0.0 {
            return (s * 0.2).max(-4.0);
        }
        let seed = self.seed();
        let town = self.town(x, z);
        match self {
            Place::Lake => {
                let bank = (s * 0.09).min(5.0);
                let hills = 150.0
                    * fbm(x / 520.0, z / 520.0, 4, seed)
                    * smooth(40.0, 600.0, s)
                    * (1.0 - 0.75 * town);
                let far =
                    520.0 * ridge(x / 1500.0, z / 1500.0, 4, seed + 1) * smooth(1600.0, 2900.0, s);
                bank + hills + far
            }
            Place::Harbour => {
                // A flat quay, then the town's hill, then low hills.
                let quay = 2.2 * smooth(0.0, 4.0, s);
                let hill = (s - 45.0).max(0.0) * 0.16 * (1.0 - smooth(380.0, 700.0, s))
                    + 70.0 * smooth(380.0, 700.0, s);
                let hills = 110.0 * fbm(x / 450.0, z / 450.0, 4, seed) * smooth(250.0, 900.0, s);
                quay + hill * (0.6 + 0.4 * town) + hills
            }
            Place::Mountains => {
                let bank = (s * 0.14).min(8.0);
                let slopes = 230.0
                    * fbm(x / 380.0, z / 380.0, 4, seed)
                    * smooth(30.0, 700.0, s)
                    * (1.0 - 0.7 * town);
                let peaks = 1350.0
                    * ridge(x / 1700.0, z / 1700.0, 4, seed + 1).powf(1.6)
                    * smooth(1500.0, 3300.0, s);
                bank + slopes + peaks
            }
        }
    }

    /// The ground's normal (by finite differences).
    pub fn normal(self, x: f32, z: f32) -> Vec3 {
        let e = 1.5;
        let dx = self.height(x + e, z) - self.height(x - e, z);
        let dz = self.height(x, z + e) - self.height(x, z - e);
        Vec3::new(-dx, 2.0 * e, -dz).normalize()
    }
}

/// A place's look at night: sky, moon, water, ground and the post grade.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub zenith: Vec3,
    pub horizon: Vec3,
    /// A warm glow low in the sky (the town's light), its strength.
    pub glow: Vec3,
    pub glow_strength: f32,
    /// Towards the moon, and its brightness.
    pub moon_dir: Vec3,
    pub moon: f32,
    pub stars: f32,
    /// The Milky Way's strength.
    pub milky: f32,
    /// Cloud cover 0..1 and their moonlit brightness.
    pub clouds: f32,
    pub cloud_lit: f32,
    pub moonlight: Vec3,
    pub lux: f32,
    pub ambient: Vec3,
    pub ambient_lux: f32,
    pub fog: Vec3,
    pub fog_density: f32,
    pub exposure: f32,
    pub bloom: f32,
    pub grade: Grade,
    pub water_deep: Vec3,
    /// Grass/forest, rock, snow line (m) and snow.
    pub forest: Vec3,
    pub rock: Vec3,
    pub snow_line: f32,
    pub tree: Vec3,
    /// How many windows are lit (0..1).
    pub windows: f32,
}

impl Look {
    pub fn of(place: Place) -> Look {
        let grade = Grade {
            lift: Vec3::new(0.004, 0.008, 0.02),
            gamma: Vec3::ONE,
            gain: Vec3::ONE,
            contrast: 1.08,
            saturation: 1.12,
            vignette: 0.32,
            vignette_softness: 0.65,
            tint: Vec3::ONE,
        };
        match place {
            Place::Lake => Look {
                zenith: Vec3::new(0.002, 0.004, 0.014),
                horizon: Vec3::new(0.022, 0.035, 0.07),
                glow: Vec3::new(0.06, 0.035, 0.02),
                glow_strength: 0.35,
                moon_dir: Vec3::new(0.5, 0.34, -0.8).normalize(),
                moon: 1.0,
                stars: 1.0,
                milky: 0.35,
                clouds: 0.45,
                cloud_lit: 1.0,
                moonlight: Vec3::new(0.62, 0.72, 1.0),
                lux: 1_600.0,
                ambient: Vec3::new(0.35, 0.45, 0.9),
                ambient_lux: 380.0,
                fog: Vec3::new(0.018, 0.026, 0.05),
                fog_density: 0.00042,
                exposure: 1.2,
                bloom: 0.3,
                grade,
                water_deep: Vec3::new(0.002, 0.005, 0.012),
                forest: Vec3::new(0.035, 0.06, 0.04),
                rock: Vec3::new(0.09, 0.09, 0.1),
                snow_line: 9_000.0,
                tree: Vec3::new(0.03, 0.06, 0.035),
                windows: 0.42,
            },
            Place::Harbour => Look {
                zenith: Vec3::new(0.003, 0.004, 0.016),
                horizon: Vec3::new(0.05, 0.045, 0.07),
                glow: Vec3::new(0.16, 0.08, 0.035),
                glow_strength: 0.8,
                moon_dir: Vec3::new(0.55, 0.36, -0.75).normalize(),
                moon: 0.9,
                stars: 0.7,
                milky: 0.1,
                clouds: 0.6,
                cloud_lit: 1.2,
                moonlight: Vec3::new(0.66, 0.74, 1.0),
                lux: 1_400.0,
                ambient: Vec3::new(0.45, 0.45, 0.8),
                ambient_lux: 420.0,
                fog: Vec3::new(0.03, 0.03, 0.05),
                fog_density: 0.0005,
                exposure: 1.1,
                bloom: 0.3,
                grade: Grade {
                    gain: Vec3::new(1.03, 1.0, 0.97),
                    ..grade
                },
                water_deep: Vec3::new(0.003, 0.006, 0.012),
                forest: Vec3::new(0.04, 0.055, 0.04),
                rock: Vec3::new(0.1, 0.09, 0.09),
                snow_line: 9_000.0,
                tree: Vec3::new(0.035, 0.06, 0.04),
                windows: 0.55,
            },
            Place::Mountains => Look {
                zenith: Vec3::new(0.0015, 0.003, 0.011),
                horizon: Vec3::new(0.016, 0.03, 0.065),
                glow: Vec3::new(0.03, 0.03, 0.05),
                glow_strength: 0.2,
                moon_dir: Vec3::new(0.62, 0.3, -0.72).normalize(),
                moon: 1.0,
                stars: 1.35,
                milky: 1.0,
                clouds: 0.2,
                cloud_lit: 0.9,
                moonlight: Vec3::new(0.6, 0.72, 1.0),
                lux: 1_400.0,
                ambient: Vec3::new(0.35, 0.45, 0.95),
                ambient_lux: 360.0,
                fog: Vec3::new(0.016, 0.026, 0.055),
                fog_density: 0.00042,
                exposure: 1.1,
                bloom: 0.3,
                grade,
                water_deep: Vec3::new(0.001, 0.004, 0.012),
                forest: Vec3::new(0.025, 0.05, 0.035),
                rock: Vec3::new(0.045, 0.05, 0.065),
                snow_line: 620.0,
                tree: Vec3::new(0.02, 0.05, 0.03),
                windows: 0.5,
            },
        }
    }
}

pub fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn hash2(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393)
        ^ (y as u32).wrapping_mul(668_265_263)
        ^ seed.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h & 0xff_ffff) as f32 / 16_777_216.0
}

/// Smooth value noise, 0..1.
pub fn vnoise(x: f32, y: f32, seed: u32) -> f32 {
    let (xi, yi) = (x.floor(), y.floor());
    let (fx, fy) = (x - xi, y - yi);
    let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (i, j) = (xi as i32, yi as i32);
    let a = hash2(i, j, seed);
    let b = hash2(i + 1, j, seed);
    let c = hash2(i, j + 1, seed);
    let d = hash2(i + 1, j + 1, seed);
    let top = a + (b - a) * ux;
    let bottom = c + (d - c) * ux;
    top + (bottom - top) * uy
}

/// Fractal noise 0..1 (rolling hills).
pub fn fbm(x: f32, y: f32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut f, mut norm) = (0.0, 1.0, 1.0, 0.0);
    for o in 0..octaves {
        sum += vnoise(x * f, y * f, seed + o * 17) * amp;
        norm += amp;
        amp *= 0.5;
        f *= 2.03;
    }
    sum / norm
}

/// Ridged fractal noise 0..1 (mountain crests).
pub fn ridge(x: f32, y: f32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut f, mut norm) = (0.0, 1.0, 1.0, 0.0);
    for o in 0..octaves {
        let n = 1.0 - (vnoise(x * f, y * f, seed + o * 31) * 2.0 - 1.0).abs();
        sum += n * n * amp;
        norm += amp;
        amp *= 0.5;
        f *= 2.1;
    }
    sum / norm
}

/// A small deterministic random source (xorshift).
#[derive(Clone, Debug)]
pub struct Rand(u32);

impl Rand {
    pub fn new(seed: u32) -> Rand {
        Rand(seed.wrapping_mul(2_654_435_761).max(1))
    }
    pub fn u(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
    /// 0..1.
    pub fn f(&mut self) -> f32 {
        (self.u() >> 8) as f32 / 16_777_216.0
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    pub fn pick(&mut self, n: usize) -> usize {
        (self.u() as usize) % n.max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_place_has_a_name_a_blurb_and_an_arg() {
        for p in Place::ALL {
            assert!(!p.name().is_empty() && !p.blurb().is_empty());
        }
        assert_eq!(Place::from_arg("harbour"), Some(Place::Harbour));
        assert_eq!(Place::from_arg("sea"), None);
    }

    #[test]
    fn the_jetty_and_the_barges_are_on_open_water() {
        for p in Place::ALL {
            // The jetty's end, the barges' line and the bursts' spread are
            // all over the water (the bay is wide enough).
            for x in [-180.0, -95.0, 0.0, 95.0, 180.0] {
                assert!(
                    p.inland(x, BARGE_Z) < -60.0,
                    "{p:?} barge line at {x}: {}",
                    p.inland(x, BARGE_Z)
                );
                assert!(p.height(x, BARGE_Z) < 0.0);
            }
            assert!(
                p.height(0.0, JETTY_FRONT) < 0.0 && p.height(0.0, STAND_Z) < 0.0,
                "{p:?}"
            );
        }
    }

    #[test]
    fn the_far_shore_rises_into_hills() {
        for p in Place::ALL {
            let shore = p.shore_z(0.0);
            assert!(p.height(0.0, shore - 3.0) > 0.0, "{p:?}");
            // Something tall stands against the sky far behind.
            let far = (0..40)
                .map(|i| p.height(-1500.0 + i as f32 * 75.0, -2600.0))
                .fold(0.0, f32::max);
            assert!(far > 120.0, "{p:?}: {far}");
        }
        // The mountains are the tallest, with snow on them.
        let peak = |p: Place| {
            (0..80)
                .flat_map(|i| [-3600.0f32, -4200.0].map(move |z| (i, z)))
                .map(|(i, z)| p.height(-2000.0 + i as f32 * 50.0, z))
                .fold(0.0, f32::max)
        };
        let (m, l) = (peak(Place::Mountains), peak(Place::Lake));
        assert!(m > l && m > Look::of(Place::Mountains).snow_line, "{m} {l}");
    }

    #[test]
    fn every_town_stands_on_its_shore() {
        for p in Place::ALL {
            let mut on_land = 0;
            for i in 0..60 {
                let x = -300.0 + i as f32 * 10.0;
                let z = p.shore_z(x) - 30.0;
                if p.town(x, z) > 0.5 {
                    assert!(p.height(x, z) > 0.5, "{p:?} at {x}");
                    on_land += 1;
                }
            }
            assert!(on_land >= 6, "{p:?}: {on_land}");
        }
    }

    #[test]
    fn noise_stays_in_range() {
        for i in 0..500 {
            let (x, y) = (i as f32 * 0.37 - 50.0, i as f32 * 0.91 - 120.0);
            for v in [vnoise(x, y, 3), fbm(x, y, 4, 5), ridge(x, y, 4, 7)] {
                assert!((0.0..=1.0).contains(&v), "{v}");
            }
        }
    }
}
