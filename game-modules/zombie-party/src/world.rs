//! The 3D scene: built once on the title screen, then only moved, shown
//! and hidden.
//!
//! - The town (art.rs, town.rs): the houses, the ground, the props, the
//!   string lights of each spot, the street lamps with their halos.
//! - The night: a cool moon behind thin cloud, mist, the lamps' warm
//!   pools of light; a reflection view for the wet street. As a spot's
//!   zombies wake (`lit`), its bulbs come on one by one, its windows
//!   light up, real party lights switch on, the mist thins, the fog warms
//!   and lifts, the colour grade warms up: the gloomy square becomes a
//!   block party.
//! - The zombies, one set of nodes per character in the pool, posed by
//!   zombie.rs; their contact shadows; confetti bursts; the guide's spark
//!   and the conga's chevrons.
//! - The creatures' set pieces: the zombies' popped hats flying to the
//!   players' hands and their dance crew mirroring the players; the Day of
//!   the Dead's ofrenda candles lighting one by one and the procession's
//!   candles; the tomb's glyph tiles lighting the poses in turn, its
//!   sarcophagi and chests opening; the ballroom's bats swooping, its
//!   storm's lightning in the windows, everyone frozen while the music
//!   stops; each band leader's own instrument.

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::*;
use dadtainment_sdk::ui::PLAYER_COLORS;
use dadtainment_sdk::{Color, Ctx, MeshId, Node, Vec2};

use crate::art::{self, lin};
use crate::creature::Creature;
use crate::party::{GLYPHS, Glyph, HAT_FLIGHT, MAX_LANES, Party, State, Want};
use crate::quality::Tier;
use crate::town;
use crate::zlooks;
use crate::zombie::{self, Pose};

/// Render layers: everything; what the wet street mirrors; the zombies in
/// the mirror (the high tiers only).
pub const L_MAIN: u32 = 1;
pub const L_REFL: u32 = 2;
pub const L_ZREFL: u32 = 4;
const BOTH: u32 = L_MAIN | L_REFL;
/// Effect pools.
const CONFETTI: usize = 8;
const LAMP_LIGHTS: usize = 4;
/// The camera's exposure (Post::exposure_ev, over Bevy's default ev100 of
/// 9.7): what a light's radiance is scaled by before tonemapping.
const EXPOSURE_EV: f32 = 1.45;
/// The Glows each scene material draws (params 8..15), and each zombie
/// (13..15: its three strongest).
const SCENE_GLOWS: usize = 8;
const ZOMBIE_GLOWS: usize = 3;

/// A light the materials draw themselves (shaders.rs `zp_lights`) on the
/// tiers without real point lights (quality.rs `real_lights`): where it
/// is, how far it reaches (m), its linear colour times its lumens, on.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Glow {
    pos: Vec3,
    range: f32,
    lumens: Vec3,
    on: bool,
}

impl Glow {
    fn new(colour: Vec3, lumens: f32, range: f32, pos: Vec3) -> Glow {
        Glow {
            pos,
            range,
            lumens: colour * lumens,
            on: true,
        }
    }

    /// Its light at `p` (for picking the strongest): Bevy's distance
    /// attenuation and range window.
    fn strength(&self, p: Vec3) -> f32 {
        if !self.on {
            return 0.0;
        }
        let d2 = self.pos.distance_squared(p);
        let k = d2 / (self.range * self.range);
        let w = (1.0 - k * k).clamp(0.0, 1.0);
        self.lumens.max_element() * w * w / d2.max(0.01)
    }

    /// One vec4 as `zp_lights` reads it.
    fn pack(&self) -> [f32; 4] {
        if !self.on {
            return [0.0; 4];
        }
        // Luminous intensity (lm / 4 pi) times the exposure, in 64ths.
        let exposure = 2f32.powf(-(9.7 - EXPOSURE_EV)) / 1.2;
        let c = (self.lumens * (exposure / (4.0 * std::f32::consts::PI) / 64.0 * 255.0))
            .round()
            .clamp(Vec3::ZERO, Vec3::splat(255.0));
        let range = self.range.round().clamp(1.0, 60.0);
        [
            self.pos.x,
            self.pos.y + 1000.0 * range,
            self.pos.z,
            c.x + 256.0 * c.y + 65536.0 * c.z,
        ]
    }
}

/// The `n` strongest Glows at `p`, packed (unused slots off).
fn strongest(glows: &[Glow], p: Vec3, n: usize) -> Vec<[f32; 4]> {
    let mut g: Vec<(f32, &Glow)> = glows
        .iter()
        .map(|g| (g.strength(p), g))
        .filter(|(s, _)| *s > 0.0)
        .collect();
    g.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut out: Vec<[f32; 4]> = g.iter().take(n).map(|(_, g)| g.pack()).collect();
    out.resize(n, [0.0; 4]);
    out
}

fn p4(v: Vec3, w: f32) -> [f32; 4] {
    [v.x, v.y, v.z, w]
}

pub fn player(slot: usize) -> Vec3 {
    let c = PLAYER_COLORS[slot % 4].0;
    Vec3::new(c[0], c[1], c[2])
}

fn hide() -> Tf3 {
    Tf3 {
        pos: Vec3::new(0.0, -60.0, 0.0),
        rot: Quat::IDENTITY,
        scale: Vec3::ZERO,
    }
}

/// A piece the parade's camera may pass close to (a mesh of its own, or
/// one instance of many): how it shows, and its box.
struct Near {
    node: Node,
    index: Option<usize>,
    show: Tf3,
    lo: Vec3,
    hi: Vec3,
    /// Nearer the camera than this (m), it hides.
    reach: f32,
}

/// In the parade, nothing nearer the camera than this (m) shows: never a
/// prop filling a corner of the view.
pub const NEAR_CULL: f32 = 3.0;

/// How many mojigangas can show at once (a spot's, and the band's).
const MOJI: usize = 4;

/// TEMPORARY S10e cost probes (`zprobe=<bits>`): 1 no lamp lights, 2 no
/// party lights, 4 no focus lights, 8 no mist, 16 no halos, 32 façades
/// plain lit, 64 ground plain lit, 128 ground and façades unlit, 256 real
/// point lights at every tier (the old phone tiers), 512 no bloom, 1024 a 45 m far clip, 2048 no figures, 4096 no props.
static PROBE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub(crate) fn probe(b: u32) -> bool {
    PROBE.load(std::sync::atomic::Ordering::Relaxed) & b != 0
}
const PLAIN_LIT: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    var s = dad_surface(f);
    s.base_color = vec4<f32>(0.3, 0.3, 0.3, 1.0);
    return dad_lit(s, f);
}
"#;
const PLAIN_UNLIT: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    return vec4<f32>(0.05, 0.05, 0.06, 1.0);
}
"#;

fn shader(
    ctx: &mut Ctx,
    src: &'static str,
    params: &[[f32; 4]],
    m: ShaderMat<'static>,
) -> MaterialId {
    let src = match src {
        s if s == crate::shaders::GROUND && probe(128) => PLAIN_UNLIT,
        s if s == crate::shaders::FACADE && probe(128) => PLAIN_UNLIT,
        s if s == crate::shaders::GROUND && probe(64) => PLAIN_LIT,
        s if s == crate::shaders::FACADE && probe(32) => PLAIN_LIT,
        s => s,
    };
    ctx.shader_material(&ShaderMat {
        source: ShaderSrc::Inline(src),
        params,
        ..m
    })
}

/// The night's look at a mood: 0 gloomy (everyone asleep), 1 a block
/// party.
#[derive(Clone, Copy)]
struct Mood {
    fog: Vec3,
    fog_density: f32,
    ambient: Vec3,
    ambient_lux: f32,
    mist: f32,
    saturation: f32,
    warmth: f32,
    glow: f32,
}

fn mood(k: f32) -> Mood {
    let set = setting(Creature::now());
    let (a, b) = (set.gloom, set.party);
    let k = k.clamp(0.0, 1.0);
    let f = |x: f32, y: f32| x + (y - x) * k;
    Mood {
        fog: a.fog.lerp(b.fog, k),
        fog_density: f(a.fog_density, b.fog_density),
        ambient: a.ambient.lerp(b.ambient, k),
        ambient_lux: f(a.ambient_lux, b.ambient_lux),
        mist: f(a.mist, b.mist),
        saturation: f(a.saturation, b.saturation),
        warmth: f(a.warmth, b.warmth),
        glow: f(a.glow, b.glow),
    }
}

/// A creature's setting's light: its sky, its sun (or moon), its lamps,
/// its ground, and its gloomy and party moods.
struct Setting {
    /// The sky: zenith, horizon (and its glow), the moon's (or the low
    /// sun's) direction, size (a cosine) and colour (and halo), stars,
    /// clouds and their light, below the horizon.
    zenith: Vec3,
    horizon: Vec3,
    moon: Vec3,
    moon_size: f32,
    moon_colour: Vec3,
    halo: f32,
    stars: f32,
    clouds: f32,
    cloud_light: f32,
    below: Vec3,
    /// The light from the sky: its colour and strength.
    sun: (f32, f32, f32),
    sun_lux: f32,
    /// The street lamps' light, the windows' glow.
    lamp: (f32, f32, f32),
    window: Vec3,
    /// The ground: wet and puddles; the stones' colour and the grass.
    wet: f32,
    puddles: f32,
    stones: Vec3,
    grass: Vec3,
    gloom: Mood,
    party: Mood,
}

fn setting(c: Creature) -> Setting {
    let night = Setting {
        zenith: lin(0.008, 0.012, 0.035),
        horizon: lin(0.06, 0.075, 0.12),
        moon: MOON.normalize(),
        moon_size: 0.99968,
        moon_colour: lin(0.85, 0.9, 1.0),
        halo: 0.35,
        stars: 0.6,
        clouds: 0.85,
        cloud_light: 0.22,
        below: lin(0.03, 0.03, 0.04),
        sun: (0.55, 0.66, 1.0),
        sun_lux: 1100.0,
        lamp: (1.0, 0.74, 0.44),
        window: lin(1.0, 0.68, 0.36),
        wet: 1.0,
        puddles: 0.65,
        stones: lin(0.45, 0.43, 0.42),
        grass: lin(0.14, 0.24, 0.1),
        gloom: Mood {
            fog: lin(0.1, 0.12, 0.16),
            fog_density: 0.042,
            ambient: lin(0.42, 0.5, 0.78),
            ambient_lux: 330.0,
            mist: 0.32,
            saturation: 0.84,
            warmth: 0.0,
            glow: 0.06,
        },
        party: Mood {
            fog: lin(0.2, 0.13, 0.17),
            fog_density: 0.02,
            ambient: lin(0.75, 0.58, 0.6),
            ambient_lux: 520.0,
            mist: 0.06,
            saturation: 1.16,
            warmth: 1.0,
            glow: 0.26,
        },
    };
    match c {
        // Dusk over the plaza: an indigo sky glowing orange and rose low
        // down, the last warm sun from ahead, dry warm stones, candles.
        Creature::Skeletons => Setting {
            zenith: lin(0.035, 0.035, 0.13),
            horizon: lin(0.62, 0.26, 0.2),
            moon: Vec3::new(-0.5, 0.2, -0.84).normalize(),
            moon_size: 0.99992,
            moon_colour: lin(1.0, 0.75, 0.45),
            halo: 0.9,
            stars: 0.25,
            clouds: 0.7,
            cloud_light: 0.6,
            below: lin(0.08, 0.04, 0.05),
            sun: (1.0, 0.56, 0.32),
            sun_lux: 1500.0,
            lamp: (1.0, 0.66, 0.32),
            window: lin(1.0, 0.62, 0.28),
            wet: 0.15,
            puddles: 0.0,
            stones: lin(0.55, 0.46, 0.38),
            grass: lin(0.2, 0.28, 0.1),
            gloom: Mood {
                fog: lin(0.22, 0.15, 0.22),
                fog_density: 0.0095,
                ambient: lin(0.78, 0.68, 0.8),
                ambient_lux: 470.0,
                mist: 0.04,
                saturation: 0.98,
                warmth: 0.5,
                glow: 0.3,
            },
            party: Mood {
                fog: lin(0.34, 0.18, 0.18),
                fog_density: 0.009,
                ambient: lin(0.98, 0.66, 0.52),
                ambient_lux: 600.0,
                mist: 0.02,
                saturation: 1.18,
                warmth: 1.0,
                glow: 0.5,
            },
        },
        // A moonlit manor garden: a big bright moon, blue mist low over
        // the lawns, the windows and lanterns warm.
        Creature::Ghosts => Setting {
            zenith: lin(0.01, 0.02, 0.05),
            horizon: lin(0.08, 0.12, 0.18),
            moon_size: 0.9994,
            moon_colour: lin(0.9, 0.95, 1.0),
            halo: 0.6,
            stars: 0.8,
            clouds: 0.5,
            cloud_light: 0.3,
            sun: (0.62, 0.76, 1.0),
            sun_lux: 2300.0,
            stones: lin(0.42, 0.44, 0.46),
            grass: lin(0.2, 0.38, 0.16),
            wet: 0.4,
            puddles: 0.0,
            gloom: Mood {
                fog: lin(0.12, 0.17, 0.24),
                fog_density: 0.026,
                ambient: lin(0.5, 0.62, 0.9),
                ambient_lux: 420.0,
                mist: 0.36,
                saturation: 0.82,
                warmth: 0.0,
                glow: 0.05,
            },
            party: Mood {
                fog: lin(0.2, 0.2, 0.28),
                fog_density: 0.014,
                ambient: lin(0.74, 0.7, 0.84),
                ambient_lux: 560.0,
                mist: 0.14,
                saturation: 1.06,
                warmth: 0.6,
                glow: 0.2,
            },
            ..night
        },
        // The tomb hall by torchlight: a deep starry desert night, warm
        // dusty air, sand-coloured stone, flames.
        Creature::Mummies => Setting {
            zenith: lin(0.008, 0.006, 0.02),
            horizon: lin(0.12, 0.07, 0.05),
            moon_size: 0.99985,
            moon_colour: lin(1.0, 0.9, 0.75),
            halo: 0.2,
            stars: 1.0,
            clouds: 0.15,
            cloud_light: 0.2,
            below: lin(0.05, 0.035, 0.02),
            sun: (1.0, 0.62, 0.32),
            sun_lux: 700.0,
            lamp: (1.0, 0.55, 0.2),
            window: lin(1.0, 0.55, 0.2),
            wet: 0.0,
            puddles: 0.0,
            stones: lin(0.62, 0.5, 0.34),
            grass: lin(0.4, 0.33, 0.2),
            gloom: Mood {
                fog: lin(0.18, 0.11, 0.06),
                fog_density: 0.03,
                ambient: lin(0.8, 0.6, 0.42),
                ambient_lux: 340.0,
                mist: 0.1,
                saturation: 0.9,
                warmth: 0.5,
                glow: 0.1,
            },
            party: Mood {
                fog: lin(0.26, 0.15, 0.07),
                fog_density: 0.016,
                ambient: lin(0.98, 0.74, 0.48),
                ambient_lux: 540.0,
                mist: 0.03,
                saturation: 1.12,
                warmth: 1.0,
                glow: 0.3,
            },
            ..night
        },
        // The castle: a purple night, a big moon through the clouds,
        // candles and torches warm against the stone.
        Creature::Monsters => Setting {
            zenith: lin(0.02, 0.01, 0.045),
            horizon: lin(0.17, 0.08, 0.2),
            moon_size: 0.9993,
            moon_colour: lin(0.98, 0.92, 0.8),
            halo: 0.5,
            stars: 0.5,
            clouds: 0.9,
            cloud_light: 0.35,
            sun: (0.75, 0.62, 1.0),
            // (Indoors: only a little moonlight, so the columns throw no
            // long streaks of light and shadow across the floor; the
            // chandeliers and candles light the ballroom.)
            sun_lux: 220.0,
            lamp: (1.0, 0.6, 0.3),
            stones: lin(0.38, 0.36, 0.4),
            wet: 0.7,
            puddles: 0.0,
            gloom: Mood {
                fog: lin(0.13, 0.08, 0.17),
                fog_density: 0.026,
                ambient: lin(0.66, 0.52, 0.8),
                ambient_lux: 430.0,
                mist: 0.16,
                saturation: 0.9,
                warmth: 0.2,
                glow: 0.08,
            },
            party: Mood {
                fog: lin(0.25, 0.11, 0.22),
                fog_density: 0.014,
                ambient: lin(0.92, 0.66, 0.6),
                ambient_lux: 620.0,
                mist: 0.04,
                saturation: 1.15,
                warmth: 0.9,
                glow: 0.3,
            },
            ..night
        },
        // M2b: the block party at dusk, not night (friendly before anyone
        // wakes): a deep blue sky glowing rose low down, the lamps and
        // windows warm, the stones still damp.
        Creature::Zombies => Setting {
            zenith: lin(0.02, 0.03, 0.1),
            horizon: lin(0.42, 0.22, 0.24),
            moon_colour: lin(1.0, 0.86, 0.7),
            halo: 0.6,
            stars: 0.35,
            clouds: 0.7,
            cloud_light: 0.45,
            below: lin(0.06, 0.04, 0.05),
            sun: (0.92, 0.7, 0.62),
            sun_lux: 1500.0,
            wet: 0.6,
            puddles: 0.4,
            gloom: Mood {
                fog: lin(0.2, 0.15, 0.2),
                fog_density: 0.022,
                ambient: lin(0.66, 0.6, 0.78),
                ambient_lux: 450.0,
                mist: 0.14,
                saturation: 0.96,
                warmth: 0.4,
                glow: 0.18,
            },
            party: Mood {
                fog: lin(0.24, 0.14, 0.17),
                fog_density: 0.011,
                ambient: lin(0.8, 0.6, 0.6),
                ambient_lux: 560.0,
                mist: 0.05,
                saturation: 1.16,
                warmth: 1.0,
                glow: 0.3,
            },
            ..night
        },
    }
}

/// The ground shader's mode (its param 1 w) for a creature's place.
fn ground_mode(c: Creature) -> f32 {
    match c {
        Creature::Zombies => 0.0,
        Creature::Skeletons => 5.0,
        Creature::Monsters => 2.0,
        Creature::Mummies => 3.0,
        Creature::Ghosts => 4.0,
    }
}

/// How the waking burst and the ground's scatter look: 0 paper confetti
/// (the zombies), 1 marigold petals, 2 linen ribbons and gold, 3 bats and
/// pumpkin-orange, 4 pale ghost-lights.
fn burst_mode(c: Creature) -> f32 {
    match c {
        Creature::Zombies => 0.0,
        Creature::Skeletons => 1.0,
        Creature::Mummies => 2.0,
        Creature::Monsters => 3.0,
        Creature::Ghosts => 4.0,
    }
}

/// What the dressing looks like (by the look's seed): the awake skin,
/// jacket, shirt, trousers, hat, stripes and bow tie.
fn outfit(look: u32, leader: bool) -> [Vec3; 7] {
    let pick = |n: u32, k: u32| ((look >> (k * 3)) ^ (look >> 17)) % n;
    let skins = [
        lin(0.45, 0.66, 0.32),
        lin(0.52, 0.7, 0.38),
        lin(0.38, 0.6, 0.36),
        lin(0.56, 0.72, 0.44),
    ];
    let jackets = [
        lin(0.42, 0.2, 0.58),
        lin(0.08, 0.45, 0.5),
        lin(0.78, 0.56, 0.12),
        lin(0.58, 0.12, 0.2),
        lin(0.16, 0.24, 0.55),
        lin(0.86, 0.4, 0.1),
        lin(0.25, 0.52, 0.22),
        lin(0.86, 0.36, 0.58),
    ];
    let shirts = [
        lin(0.94, 0.93, 0.88),
        lin(0.95, 0.88, 0.7),
        lin(0.75, 0.86, 0.96),
        lin(0.98, 0.92, 0.6),
    ];
    let trousers = [
        lin(0.2, 0.2, 0.24),
        lin(0.32, 0.22, 0.15),
        lin(0.14, 0.18, 0.34),
        lin(0.3, 0.3, 0.28),
    ];
    let hats = [
        (lin(0.95, 0.2, 0.25), lin(1.0, 0.85, 0.2)),
        (lin(0.2, 0.45, 1.0), lin(0.95, 0.95, 0.95)),
        (lin(0.95, 0.4, 0.75), lin(0.6, 0.25, 0.9)),
        (lin(0.2, 0.8, 0.4), lin(1.0, 0.6, 0.15)),
        (lin(1.0, 0.8, 0.2), lin(0.2, 0.7, 0.95)),
    ];
    let bows = [
        lin(0.9, 0.12, 0.2),
        lin(0.15, 0.35, 0.95),
        lin(1.0, 0.8, 0.15),
        lin(0.6, 0.2, 0.85),
        lin(0.15, 0.7, 0.4),
    ];
    let skin = skins[pick(4, 0) as usize];
    if leader {
        // The band leader's uniform: red with gold, a navy cap.
        return [
            skin,
            lin(0.72, 0.08, 0.1),
            lin(0.95, 0.93, 0.88),
            lin(0.12, 0.14, 0.3),
            lin(0.1, 0.12, 0.3),
            lin(1.0, 0.78, 0.25),
            lin(1.0, 0.78, 0.25),
        ];
    }
    let (ha, hb) = hats[pick(5, 4) as usize];
    [
        skin,
        jackets[pick(8, 1) as usize],
        shirts[pick(4, 2) as usize],
        trousers[pick(4, 3) as usize],
        ha,
        hb,
        bows[pick(5, 5) as usize],
    ]
}

/// The other looks' dressing (zlooks.rs), by the look, the person and
/// the zombie's seed: the colours as `outfit`'s, and the ragged shader's
/// own params (2 w, 3 w; 9, 10).
fn ragged_outfit(
    zlook: u32,
    kind: u32,
    look: u32,
    leader: bool,
) -> ([Vec3; 7], [f32; 2], [[f32; 4]; 4]) {
    let pick = |n: u32, k: u32| ((look >> (k * 3)) ^ (look >> 17)) % n;
    let hats = [
        (lin(0.95, 0.2, 0.25), lin(1.0, 0.85, 0.2)),
        (lin(0.2, 0.45, 1.0), lin(0.95, 0.95, 0.95)),
        (lin(0.95, 0.4, 0.75), lin(0.6, 0.25, 0.9)),
        (lin(0.2, 0.8, 0.4), lin(1.0, 0.6, 0.15)),
        (lin(1.0, 0.8, 0.2), lin(0.2, 0.7, 0.95)),
    ];
    let (ha, hb) = hats[pick(5, 4) as usize];
    let hairs = [
        lin(0.13, 0.1, 0.08),
        lin(0.3, 0.27, 0.23),
        lin(0.06, 0.055, 0.05),
        lin(0.24, 0.16, 0.1),
    ];
    // (awake skin, asleep skin, how dark the sockets, holes' level, eye glow)
    let (awake, asleep, sockets, holes, glow) = match zlook {
        1 | 4 => (
            lin(0.56, 0.68, 0.46),
            lin(0.48, 0.56, 0.44),
            0.95,
            0.77,
            0.0,
        ),
        2 => (lin(0.8, 0.74, 0.62), lin(0.62, 0.66, 0.55), 0.95, 0.79, 0.0),
        zlooks::SKELETONS => (lin(0.96, 0.92, 0.84), lin(0.84, 0.82, 0.76), 1.0, 2.0, 60.0),
        zlooks::GHOSTS => (lin(0.95, 0.9, 0.82), lin(0.86, 0.8, 0.72), 0.55, 2.0, 0.0),
        zlooks::MUMMIES => (lin(0.9, 0.84, 0.7), lin(0.74, 0.68, 0.55), 1.0, 2.0, 300.0),
        zlooks::MONSTERS => match kind {
            0 => (lin(0.4, 0.31, 0.22), lin(0.34, 0.27, 0.2), 0.3, 0.8, 0.0),
            2 => (
                lin(0.58, 0.68, 0.52),
                lin(0.48, 0.57, 0.44),
                0.45,
                0.84,
                0.0,
            ),
            _ => (lin(0.9, 0.87, 0.88), lin(0.8, 0.79, 0.83), 0.45, 2.0, 0.0),
        },
        // (The engine's emissive is in physical units: the small eyes'
        // glow needs a big number to read at night.)
        _ => (
            lin(0.66, 0.68, 0.72),
            lin(0.5, 0.55, 0.62),
            1.0,
            0.77,
            400.0,
        ),
    };
    let skin = awake * (0.94 + 0.08 * pick(4, 0) as f32 / 3.0);
    let mut o: [Vec3; 6] = match (zlook, kind) {
        (1, _) => {
            let jackets = [
                lin(0.33, 0.25, 0.18),
                lin(0.3, 0.32, 0.2),
                lin(0.22, 0.27, 0.34),
                lin(0.36, 0.17, 0.17),
            ];
            let shirts = [
                lin(0.74, 0.71, 0.6),
                lin(0.55, 0.62, 0.68),
                lin(0.64, 0.55, 0.32),
            ];
            let trousers = [
                lin(0.2, 0.2, 0.22),
                lin(0.28, 0.24, 0.18),
                lin(0.18, 0.2, 0.26),
            ];
            let patches = [
                lin(0.45, 0.3, 0.2),
                lin(0.3, 0.38, 0.25),
                lin(0.42, 0.36, 0.25),
            ];
            [
                jackets[pick(4, 1) as usize],
                shirts[pick(3, 2) as usize],
                trousers[pick(3, 3) as usize],
                ha,
                hb,
                patches[pick(3, 5) as usize],
            ]
        }
        // The Day of the Dead: La Catrina in a period gown (rich dark
        // colours), in a white embroidered blouse and a bright skirt; El
        // Catrín's suit; the mariachis' charro suits, black or cream.
        (zlooks::SKELETONS, 0) => {
            let gowns = [
                lin(0.32, 0.08, 0.38),
                lin(0.07, 0.06, 0.08),
                lin(0.55, 0.05, 0.12),
                lin(0.04, 0.3, 0.24),
            ];
            let g = gowns[pick(4, 1) as usize];
            let rebozos = [
                lin(0.85, 0.1, 0.45),
                lin(0.05, 0.55, 0.6),
                lin(0.95, 0.45, 0.06),
            ];
            [
                g,
                lin(0.93, 0.89, 0.8),
                g * 1.15,
                lin(0.95, 0.75, 0.2),
                lin(0.95, 0.85, 0.9),
                rebozos[pick(3, 2) as usize],
            ]
        }
        (zlooks::SKELETONS, 1) => {
            let skirts = [
                lin(0.8, 0.08, 0.45),
                lin(0.04, 0.55, 0.6),
                lin(0.95, 0.42, 0.06),
                lin(0.2, 0.25, 0.8),
            ];
            let rebozos = [lin(0.5, 0.1, 0.6), lin(0.9, 0.2, 0.15), lin(0.05, 0.4, 0.5)];
            [
                lin(0.9, 0.86, 0.78),
                lin(0.95, 0.93, 0.88),
                skirts[pick(4, 1) as usize],
                lin(0.2, 0.7, 0.3),
                lin(0.95, 0.9, 0.9),
                rebozos[pick(3, 2) as usize],
            ]
        }
        (zlooks::SKELETONS, 2) => {
            let suits = [
                lin(0.07, 0.07, 0.09),
                lin(0.3, 0.05, 0.1),
                lin(0.12, 0.14, 0.3),
            ];
            let su = suits[pick(3, 1) as usize];
            [
                su,
                lin(0.94, 0.92, 0.88),
                su,
                lin(0.95, 0.75, 0.2),
                lin(0.95, 0.9, 0.9),
                lin(0.7, 0.05, 0.12),
            ]
        }
        (zlooks::SKELETONS, k) => {
            let suit = if k == 3 {
                lin(0.04, 0.04, 0.05)
            } else {
                lin(0.82, 0.76, 0.64)
            };
            let monos = [
                lin(0.75, 0.05, 0.1),
                lin(0.75, 0.08, 0.45),
                lin(0.05, 0.45, 0.55),
            ];
            [
                suit,
                lin(0.95, 0.94, 0.9),
                suit,
                lin(0.95, 0.75, 0.2),
                lin(0.95, 0.9, 0.9),
                monos[pick(3, 2) as usize],
            ]
        }
        // The ghosts' clothes of long ago (pale asleep, their colour back
        // when they wake).
        (zlooks::GHOSTS, 0) => [
            lin(0.55, 0.42, 0.72),
            lin(0.92, 0.9, 0.86),
            lin(0.6, 0.48, 0.75),
            ha,
            hb,
            lin(0.75, 0.6, 0.85),
        ],
        (zlooks::GHOSTS, 1) => [
            lin(0.22, 0.26, 0.38),
            lin(0.92, 0.9, 0.86),
            lin(0.3, 0.3, 0.34),
            ha,
            hb,
            lin(0.5, 0.1, 0.2),
        ],
        (zlooks::GHOSTS, 2) => [
            lin(0.35, 0.5, 0.62),
            lin(0.95, 0.94, 0.9),
            lin(0.4, 0.55, 0.68),
            ha,
            hb,
            lin(0.9, 0.9, 0.95),
        ],
        (zlooks::GHOSTS, _) => [
            lin(0.12, 0.17, 0.38),
            lin(0.92, 0.9, 0.86),
            lin(0.12, 0.17, 0.38),
            ha,
            hb,
            lin(0.8, 0.65, 0.2),
        ],
        // The mummies: linen, a collar of lapis and gold, a striped
        // headcloth.
        (zlooks::MUMMIES, _) => [
            lin(0.86, 0.78, 0.62),
            lin(0.86, 0.78, 0.62),
            lin(0.86, 0.78, 0.62),
            ha,
            hb,
            lin(0.1, 0.24, 0.7),
        ],
        // The monsters.
        (zlooks::MONSTERS, 0) => [
            lin(0.55, 0.12, 0.1),
            lin(0.7, 0.66, 0.58),
            lin(0.22, 0.26, 0.36),
            ha,
            hb,
            lin(0.3, 0.22, 0.15),
        ],
        (zlooks::MONSTERS, 1) => [
            lin(0.05, 0.05, 0.06),
            lin(0.94, 0.93, 0.9),
            lin(0.05, 0.05, 0.06),
            ha,
            hb,
            lin(0.03, 0.03, 0.04),
        ],
        (zlooks::MONSTERS, 2) => [
            lin(0.16, 0.16, 0.2),
            lin(0.55, 0.52, 0.45),
            lin(0.2, 0.2, 0.22),
            ha,
            hb,
            lin(0.35, 0.28, 0.2),
        ],
        (zlooks::MONSTERS, _) => [
            lin(0.32, 0.05, 0.26),
            lin(0.92, 0.9, 0.86),
            lin(0.28, 0.05, 0.22),
            ha,
            hb,
            lin(0.03, 0.03, 0.04),
        ],
        // The mix: the townsfolk's clothes (and a gardener and a dad).
        (4, 4) => [
            lin(0.5, 0.17, 0.13),
            lin(0.7, 0.68, 0.6),
            lin(0.2, 0.28, 0.42),
            ha,
            hb,
            lin(0.72, 0.6, 0.36),
        ],
        (4, 5) => {
            let cardigans = [
                lin(0.55, 0.42, 0.2),
                lin(0.36, 0.3, 0.22),
                lin(0.3, 0.4, 0.3),
            ];
            [
                cardigans[pick(3, 1) as usize],
                lin(0.68, 0.74, 0.8),
                lin(0.45, 0.4, 0.32),
                ha,
                hb,
                lin(0.2, 0.3, 0.5),
            ]
        }
        (2 | 4, 0) => [
            lin(0.16, 0.2, 0.33),
            lin(0.6, 0.68, 0.78),
            lin(0.14, 0.16, 0.25),
            ha,
            hb,
            lin(0.4, 0.24, 0.12),
        ],
        (2 | 4, 1) => [
            lin(0.86, 0.85, 0.81),
            lin(0.82, 0.8, 0.74),
            lin(0.62, 0.62, 0.62),
            ha,
            hb,
            lin(0.72, 0.12, 0.12),
        ],
        (2 | 4, 2) => {
            let cardigans = [
                lin(0.52, 0.35, 0.5),
                lin(0.25, 0.42, 0.42),
                lin(0.6, 0.45, 0.3),
            ];
            [
                cardigans[pick(3, 1) as usize],
                lin(0.86, 0.8, 0.7),
                lin(0.42, 0.33, 0.25),
                ha,
                hb,
                lin(0.6, 0.55, 0.5),
            ]
        }
        (2 | 4, _) => [
            lin(0.21, 0.21, 0.23),
            lin(0.84, 0.84, 0.82),
            lin(0.21, 0.21, 0.23),
            ha,
            hb,
            lin(0.62, 0.08, 0.1),
        ],
        _ => [
            lin(0.1, 0.085, 0.08),
            lin(0.26, 0.25, 0.23),
            lin(0.12, 0.11, 0.11),
            ha,
            hb,
            lin(0.2, 0.18, 0.16),
        ],
    };
    let hair = match (zlook, kind) {
        (2 | 4, 2) => lin(0.7, 0.7, 0.68),
        (2 | 4, 3) => lin(0.22, 0.21, 0.2),
        (4, 4) => lin(0.3, 0.26, 0.22),
        (zlooks::SKELETONS, _) => lin(0.06, 0.04, 0.035),
        (zlooks::GHOSTS, _) => lin(0.6, 0.62, 0.66),
        (zlooks::MONSTERS, 0) => lin(0.18, 0.13, 0.09),
        (zlooks::MONSTERS, _) => lin(0.02, 0.02, 0.025),
        (3, 0) => lin(0.035, 0.032, 0.035),
        (3, _) => lin(0.5, 0.5, 0.48),
        _ => hairs[pick(4, 6) as usize],
    };
    if leader && zlook == zlooks::SKELETONS {
        // The mariachi leader: black charro suit, a red moño.
        o = [
            lin(0.04, 0.04, 0.05),
            lin(0.95, 0.94, 0.9),
            lin(0.04, 0.04, 0.05),
            lin(0.95, 0.75, 0.2),
            lin(0.95, 0.9, 0.9),
            lin(0.75, 0.05, 0.1),
        ];
    } else if leader {
        // The band leader's uniform: red with gold, a navy cap.
        o = [
            lin(0.62, 0.1, 0.11),
            lin(0.85, 0.83, 0.78),
            lin(0.12, 0.14, 0.3),
            lin(0.1, 0.12, 0.3),
            lin(1.0, 0.78, 0.25),
            lin(1.0, 0.78, 0.25),
        ];
    }
    // The paint (the sugar skulls' and the embroidery's): two bright
    // colours each.
    let paints = [
        lin(0.92, 0.1, 0.5),
        lin(0.05, 0.75, 0.8),
        lin(1.0, 0.5, 0.04),
        lin(0.15, 0.3, 0.95),
        lin(0.5, 0.85, 0.1),
        lin(0.9, 0.12, 0.1),
        lin(0.55, 0.2, 0.9),
    ];
    let mut pa = paints[pick(7, 7) as usize];
    let mut pb = paints[(pick(7, 7) as usize + 1 + pick(5, 8) as usize) % 7];
    if zlook == zlooks::MUMMIES {
        // The headcloth's stripes in gold.
        pa = lin(0.9, 0.68, 0.2);
    }
    if zlook == zlooks::MONSTERS {
        // The eyes: the wolf's amber, the vampires' dark red, the giant's grey.
        pb = match kind {
            0 => lin(1.0, 0.62, 0.08),
            2 => lin(0.35, 0.4, 0.32),
            _ => lin(0.45, 0.06, 0.08),
        };
    }
    (
        [skin, o[0], o[1], o[2], o[3], o[4], o[5]],
        [
            if zlook == zlooks::MIX {
                1.0
            } else {
                zlook as f32
            },
            holes,
        ],
        [
            p4(hair, glow),
            p4(asleep, sockets),
            p4(pa, 0.0),
            p4(pb, 0.0),
        ],
    )
}

/// One character's nodes.
struct ZNodes {
    root: Node,
    body: Node,
    upper: [Node; 2],
    fore: [Node; 2],
    legs: [Node; 2],
    hat: Node,
    /// The band leader's instrument (the creature's own).
    tuba: Node,
    mat: MaterialId,
    shown: bool,
    look: u32,
    /// Which of the look's people it is (its parts' meshes).
    kind: usize,
    awake_mesh: bool,
    hat_kind: u8,
    hat_on: bool,
    tuba_on: bool,
    /// Which instrument it holds (`World::instruments`, and its size).
    inst: i32,
    sent: [f32; 3],
}

/// What a lane's guide shows this frame.
#[derive(Clone, Copy, Debug)]
pub enum Guide {
    /// A soft spark at a place (where the player's hand should go), in
    /// the player's colour, `big` when the guide leads more.
    Spark { at: Vec3, slot: usize, big: bool },
    /// Chevrons on the ground gliding towards the conga line.
    Chevrons { at: Vec3, side: f32, slot: usize },
    /// The fiesta's lantern (wake.rs): a beam on the ground from the
    /// player's feet to the disc under the sleeper it lights.
    Lantern { from: Vec3, to: Vec3, slot: usize },
}

/// One person's part meshes (zlooks.rs `Parts`).
struct PartMeshes {
    body: [MeshId; 2],
    upper: [MeshId; 2],
    fore: [MeshId; 2],
    legs: [MeshId; 2],
}

pub struct World {
    scene: Node,
    meshes: Meshes,
    // Meshes swapped at run time.
    zlook: u32,
    people: Vec<PartMeshes>,
    hat_meshes: [MeshId; 3],
    /// Instruments a figure can hold: mesh, material, place on the body.
    instruments: Vec<(MeshId, MaterialId, Tf3)>,
    mist_mesh: MeshId,
    // Materials updated at run time.
    sky_mat: MaterialId,
    ground_mat: MaterialId,
    roof_mat: MaterialId,
    facade_mat: MaterialId,
    props_mat: MaterialId,
    bulb_mats: [MaterialId; 4],
    /// Each spot's bulbs (instances) and where they hang; hidden ones (near
    /// the parade's camera).
    bulb_nodes: Vec<(Node, Vec<Vec3>)>,
    bulbs_hidden: Vec<bool>,
    /// The pieces the parade's camera passes close to, and which are
    /// hidden now.
    near: Vec<Near>,
    near_hidden: Vec<bool>,
    halo_mat: MaterialId,
    mist_mat: MaterialId,
    confetti_mats: Vec<MaterialId>,
    guide_mats: [MaterialId; MAX_LANES],
    chevron_mats: [MaterialId; MAX_LANES],
    // Nodes.
    sky: Node,
    zombies: Vec<ZNodes>,
    shadows: Node,
    /// The Day of the Dead's Big Sleepers drawn as mojigangas (giant
    /// puppets): a few, each its body and its two arms.
    moji: Vec<[Node; 3]>,
    guides: [Node; MAX_LANES],
    chevrons: [Node; MAX_LANES],
    /// The lanterns' beams and discs (per lane), their materials.
    beams: [Node; MAX_LANES],
    discs: [Node; MAX_LANES],
    beam_mats: [MaterialId; MAX_LANES],
    disc_mats: [MaterialId; MAX_LANES],
    lamp_lights: Vec<Node>,
    /// A soft warm light over each lane's asking zombie (it stands
    /// out from the dark crowd).
    focus: [Node; MAX_LANES],
    /// Each spot's party lights: the real light (tiers with real lights),
    /// its spot and number, and the same light as a Glow.
    party_lights: Vec<(Option<Node>, usize, usize, Glow)>,
    /// Without real lights: the street lamps nearest the spot, and where
    /// each lane's focus light hangs.
    lamp_glows: Vec<Glow>,
    focus_at: [Option<Vec3>; MAX_LANES],
    /// The materials that draw the Glows (slots 8..15), and what they
    /// were last sent.
    lit_mats: Vec<MaterialId>,
    sent_glows: Vec<[f32; 4]>,
    moon: Option<Node>,
    mirror: Option<TexId>,
    // State.
    tier: Tier,
    mood: f32,
    lit: [f32; 4],
    sent_lit: [f32; 4],
    sent_mood: f32,
    lamps_at: usize,
    next_confetti: usize,
    flash: Vec3,
    /// Where each character's head and hands were drawn this frame (the
    /// thought bubbles, the bursts).
    pub heads: Vec<Vec3>,
    pub hands: Vec<[Vec3; 2]>,
    /// The set pieces (only the picked creature's are made).
    set: SetPieces,
    /// The ballroom's storm: seconds to the next lightning, the flash now.
    storm: f32,
    bolt: f32,
    bolt_t: f32,
    /// The dancers' clock: it stops while the music stops (a freeze).
    dance_time: f32,
    /// The crew's mirror, eased (per lane).
    crew: [Option<[Vec2; 2]>; MAX_LANES],
    /// Where each lane's popped hat is now (the guide's spark), if flying.
    pub hat_at: [Option<Vec3>; MAX_LANES],
}

/// The picked creature's set pieces' nodes and their state.
#[derive(Default)]
struct SetPieces {
    /// The ofrendas' candle flames (one instance each, each spot's in
    /// lighting order), then one per character (the procession's).
    candles: Option<Node>,
    candle_spots: Vec<Vec<Vec3>>,
    candles_lit: [usize; 3],
    candles_base: usize,
    candle_ease: [f32; 3],
    /// The tomb: the lids (spot, which, node), how open each is; the
    /// glyph tiles (side, k) and their materials, their brightness.
    lids: Vec<(usize, crate::scenes::Lid, Node, f32)>,
    tiles: Vec<(f32, usize, Node, MaterialId, f32)>,
    tiles_at: usize,
    /// The great door's leaves (side, node), the light beyond it, and how
    /// far it has opened (it opens in the finale).
    door: Vec<(f32, Node)>,
    door_glow: Option<Node>,
    door_open: f32,
    /// The ballroom: its windows' material; the bats (root, wings) per
    /// lane, their last place.
    windows: Option<MaterialId>,
    bats: Vec<(usize, Node, [Node; 2], Vec3)>,
    bats_out: [bool; MAX_LANES],
    /// The zombies' popped hats, one per lane, and whose material.
    hats: Vec<Node>,
    hat_of: [Option<usize>; MAX_LANES],
}

/// The interiors' ceilings.
const TOMB_H: f32 = 9.0;
const BALLROOM_H: f32 = 13.0;

/// The moon: ahead and to the left, high.
const MOON: Vec3 = Vec3::new(-0.45, 0.3, -0.85);

/// Mesh ids for a scene: a new creature's scene reuses the last one's
/// (their contents replaced), so picking again doesn't pile up meshes.
#[derive(Default)]
pub struct Meshes {
    free: Vec<MeshId>,
    used: Vec<MeshId>,
}

impl Meshes {
    fn get(&mut self, ctx: &mut Ctx, m: &Mesh3) -> MeshId {
        let id = match self.free.pop() {
            Some(id) => {
                ctx.replace_mesh3d(id, m);
                id
            }
            None => ctx.mesh3d(m),
        };
        self.used.push(id);
        id
    }
}

impl World {
    /// Takes the whole scene down (for another creature's), handing back
    /// its meshes to reuse.
    pub fn despawn(mut self, ctx: &mut Ctx) -> Meshes {
        if let Some(tex) = self.mirror.take() {
            ctx.view3d_off(tex);
        }
        ctx.despawn(self.scene);
        let mut m = std::mem::take(&mut self.meshes);
        m.free.append(&mut m.used);
        m.free.reverse();
        m
    }

    pub fn new(ctx: &mut Ctx, tier: &Tier, mut mm: Meshes) -> World {
        PROBE.store(
            ctx.arg("zprobe").and_then(|v| v.parse().ok()).unwrap_or(0),
            std::sync::atomic::Ordering::Relaxed,
        );
        // Everything hangs off one node (taken down at once).
        let scene = ctx.spawn3d_with(
            None,
            None,
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE,
            BOTH | L_ZREFL,
        );
        // Meshes.
        let zlook = art::zlook();
        let people: Vec<PartMeshes> = (0..zlooks::kinds(zlook))
            .map(|k| {
                let p = zlooks::parts(zlook, k);
                let mut up = |m: &[Mesh3; 2]| [mm.get(ctx, &m[0]), mm.get(ctx, &m[1])];
                PartMeshes {
                    body: up(&p.body),
                    upper: up(&p.upper),
                    fore: up(&p.fore),
                    legs: up(&p.legs),
                }
            })
            .collect();
        let hat_meshes = [
            mm.get(ctx, &art::hat(true)),
            mm.get(ctx, &art::hat(false)),
            mm.get(ctx, &art::band_cap()),
        ];
        let skeletons = Creature::now() == Creature::Skeletons;
        let creature = Creature::now();
        let tuba_mesh = mm.get(
            ctx,
            &match creature {
                Creature::Skeletons => art::guitarron(),
                Creature::Ghosts => art::violin(),
                Creature::Mummies => art::harp(),
                Creature::Monsters => art::organ(),
                Creature::Zombies => art::tuba(),
            },
        );
        let quad = mm.get(ctx, &Mesh3::quad(1.0, 1.0));
        let sprites_mesh = mm.get(ctx, &art::sprites(70, 5));
        let mist_mesh = mm.get(ctx, &art::sprites(tier.mist, 21));
        // Which place: the town (the zombies, the plaza re-painted), the
        // manor garden, or an interior (the tomb, the ballroom).
        let interior = matches!(creature, Creature::Mummies | Creature::Monsters);
        let garden = creature == Creature::Ghosts;
        let town_place = !interior && !garden;
        let mut houses = if interior {
            Vec::new()
        } else if garden {
            // The manor house beyond the gazebo.
            let ((x0, z0), (x1, z1), h) = crate::scenes::MANOR;
            vec![town::House {
                min: (x0, z0),
                max: (x1, z1),
                height: h,
                wall: lin(0.8, 0.78, 0.74),
                style: town::Style::Plaster,
                roof: town::Roof::AlongX,
                seed: 11,
            }]
        } else {
            town::houses()
        };
        let recolour = |houses: &mut Vec<town::House>, paints: &[Vec3], brick: bool| {
            for h in houses.iter_mut() {
                h.wall = paints[(h.seed as usize * 7 + 3) % paints.len()];
                if !brick && h.style == town::Style::Brick {
                    h.style = town::Style::Plaster;
                }
            }
        };
        match Creature::now() {
            // The manor's pale stone, the tomb's sandstone, the castle's
            // grey stone blocks.
            Creature::Ghosts => recolour(&mut houses, &[lin(0.78, 0.76, 0.72)], false),
            _ => {}
        }
        if Creature::now() == Creature::Skeletons {
            // The plaza's painted walls: ochre, magenta, turquoise, cobalt,
            // terracotta, saffron, rose; plaster all (no brick).
            let paints = [
                lin(0.86, 0.58, 0.22),
                lin(0.72, 0.16, 0.42),
                lin(0.12, 0.58, 0.6),
                lin(0.2, 0.3, 0.68),
                lin(0.72, 0.32, 0.18),
                lin(0.92, 0.74, 0.25),
                lin(0.9, 0.55, 0.58),
                lin(0.95, 0.9, 0.78),
            ];
            for h in houses.iter_mut() {
                h.wall = paints[(h.seed as usize * 7 + 3) % paints.len()];
                if h.style == town::Style::Brick {
                    h.style = town::Style::Plaster;
                }
                // Low adobe houses, one or two storeys, flat roofs behind
                // a parapet (the church and its towers rise over them).
                h.height = h.height.clamp(5.6, 7.6) - (h.seed % 3) as f32 * 0.6;
                h.roof = town::Roof::Flat;
            }
        }
        let (walls, tops) = art::houses(&houses);
        let walls_mesh = mm.get(ctx, &walls);
        let tops_mesh = mm.get(ctx, &tops);
        let ground_mesh = mm.get(ctx, &art::ground());
        let deck_mesh = mm.get(
            ctx,
            &art::deck(town::ROOF_MIN, town::ROOF_MAX, town::ROOF_Y + 0.01),
        );
        let neighbour_mesh = mm.get(
            ctx,
            &art::deck(
                town::NEIGHBOUR.0,
                town::NEIGHBOUR.1,
                town::NEIGHBOUR_Y + 0.01,
            ),
        );
        let lamp_mesh = mm.get(ctx, &art::lamp_post());
        let bulb_mesh = mm.get(ctx, &art::bulb());
        let strands: Vec<town::Strand> = (0..4).flat_map(town::strands).collect();
        let flags = match Creature::now() {
            Creature::Skeletons => art::Flags::Papel,
            Creature::Zombies => art::Flags::Bunting,
            _ => art::Flags::None,
        };
        let wires_mesh = mm.get(ctx, &art::wires(&strands, flags));
        let mut candle_spots: Vec<Vec<Vec3>> = Vec::new();
        // (The fiesta: the pieces the parade's camera passes close to, one
        // mesh each, so it can hide them.)
        let mut near_meshes: Vec<Mesh3> = Vec::new();
        // (The first this many hide from further: the park's ofrendas and
        // arch, low and wide beside the parade's way.)
        let mut near_wide = 0;
        let mut prop_meshes = match creature {
            Creature::Zombies => {
                // (The conga passes the park's benches and trees: apart, to hide
                // near the camera.)
                near_meshes.extend(art::bench_list());
                near_meshes.extend(art::tree_list(&town::trees()));
                vec![
                    art::fountain(),
                    art::bandstand(),
                    art::bakery(),
                    art::roof_props(),
                ]
            }
            Creature::Skeletons => {
                let (fiesta, candles, near) = crate::fiesta::fiesta();
                candle_spots = candles.to_vec();
                near_wide = near.len();
                near_meshes = near;
                near_meshes.extend(art::bench_list());
                near_meshes.extend(art::tree_list(&town::trees()));
                vec![art::bandstand(), fiesta]
            }
            Creature::Ghosts => {
                // (The lantern walk passes the park's benches and trees: apart,
                // to hide near the camera; the stone lanterns light as the
                // spots wake.)
                near_meshes.extend(art::bench_list());
                near_meshes.extend(art::tree_list(&town::trees()));
                candle_spots = crate::scenes::garden_lanterns().to_vec();
                let (garden, hedges) = crate::scenes::garden();
                near_meshes.extend(hedges);
                vec![garden]
            }
            Creature::Mummies => {
                candle_spots = tomb_torches().to_vec();
                let (hall, a) = crate::scenes::tomb();
                let (pieces, b) = crate::scenes::tomb_pieces();
                near_meshes = a;
                near_meshes.extend(b);
                vec![hall, pieces]
            }
            Creature::Monsters => {
                // (The sconces' candles light as each spot wakes.)
                candle_spots = crate::scenes::ballroom_candles().to_vec();
                let (hall, a) = crate::scenes::ballroom(BALLROOM_H);
                let (end, b) = crate::scenes::ballroom_end(BALLROOM_H);
                near_meshes = a;
                near_meshes.extend(b);
                vec![hall, end]
            }
        };
        // (The ballroom has its own shell: narrower, in three salons.)
        let hall_mesh = interior.then(|| {
            mm.get(
                ctx,
                &if creature == Creature::Monsters {
                    crate::scenes::ballroom_hall(BALLROOM_H)
                } else {
                    crate::scenes::hall(TOMB_H)
                },
            )
        });
        prop_meshes.retain(|m| !m.idx.is_empty());
        let props: Vec<MeshId> = prop_meshes.iter().map(|m| mm.get(ctx, m)).collect();
        let plane = mm.get(ctx, &Mesh3::plane(1.0, 1.0));

        // Materials.
        let plain = ShaderMat::new(ShaderSrc::Inline(""));
        let sky_mat = shader(
            ctx,
            crate::shaders::SKY,
            &[[0.0; 4]; 14],
            ShaderMat {
                double_sided: true,
                fog: false,
                ..plain
            },
        );
        let ground_mat = shader(ctx, crate::shaders::GROUND, &[[0.0; 4]; 8], plain);
        let roof_mat = shader(ctx, crate::shaders::GROUND, &[[0.0; 4]; 8], plain);
        for m in [ground_mat, roof_mat] {
            ctx.set_material_texture(m, 1, TexId::NOISE);
        }
        let facade_mat = shader(
            ctx,
            crate::shaders::FACADE,
            &[[0.0; 4]; 5],
            ShaderMat {
                double_sided: true,
                ..plain
            },
        );
        let props_mat = shader(
            ctx,
            crate::shaders::PROPS,
            &[[0.0; 4]; 4],
            ShaderMat {
                vertex: true,
                double_sided: true,
                ..plain
            },
        );
        let bulb_mats: [MaterialId; 4] = std::array::from_fn(|_| {
            shader(
                ctx,
                crate::shaders::BULB,
                &[[0.0, 6.0, 1.0, 0.5]],
                ShaderMat {
                    fog: false,
                    ..plain
                },
            )
        });
        let additive = ShaderMat {
            vertex: true,
            alpha: Alpha::Add,
            depth_write: false,
            fog: false,
            ..plain
        };
        let halo_mat = shader(
            ctx,
            crate::shaders::GLOW,
            &[p4(lin(1.0, 0.72, 0.42), 0.9), [0.0, 1.0, 0.0, 0.0]],
            additive,
        );
        let mist_mat = shader(
            ctx,
            crate::shaders::MIST,
            &[[0.0; 4]; 3],
            ShaderMat {
                vertex: true,
                alpha: Alpha::Premultiplied,
                depth_write: false,
                fog: false,
                ..plain
            },
        );
        let shadow_mat = shader(
            ctx,
            crate::shaders::SHADOW,
            &[[0.0, 0.0, 0.0, 0.55]],
            ShaderMat {
                alpha: Alpha::Blend,
                depth_write: false,
                ..plain
            },
        );
        let petals = burst_mode(Creature::now());
        let confetti_mats: Vec<MaterialId> = (0..CONFETTI)
            .map(|_| {
                shader(
                    ctx,
                    crate::shaders::CONFETTI,
                    &[
                        [0.0; 4],
                        [4.0, 3.0, 0.07, 0.0],
                        [1.0, 1.0, 1.0, 1.0],
                        [petals, 0.0, 0.0, 0.0],
                    ],
                    ShaderMat {
                        vertex: true,
                        alpha: Alpha::Premultiplied,
                        depth_write: false,
                        double_sided: true,
                        ..plain
                    },
                )
            })
            .collect();
        let guide_mats: [MaterialId; MAX_LANES] = std::array::from_fn(|_| {
            shader(
                ctx,
                crate::shaders::GLOW,
                &[[1.0, 1.0, 1.0, 1.0], [1.0, 4.0, 0.0, 0.0]],
                additive,
            )
        });
        let chevron_mats: [MaterialId; MAX_LANES] = std::array::from_fn(|_| {
            shader(
                ctx,
                crate::shaders::CHEVRONS,
                &[[1.0, 1.0, 1.0, 1.0], [1.0, 0.0, 0.0, 0.0]],
                ShaderMat {
                    alpha: Alpha::Add,
                    depth_write: false,
                    fog: false,
                    ..plain
                },
            )
        });
        // The instrument: the tuba's brass, the guitarrón's wood, or (the
        // painted ones) the props' classes.
        let (tuba_mat, tuba_tf) = match creature {
            Creature::Skeletons => (
                ctx.material3d(&Pbr {
                    base: Color::srgb(0.5, 0.28, 0.12),
                    roughness: 0.35,
                    metallic: 0.0,
                    reflectance: 0.5,
                    ..Pbr::default()
                }),
                Tf3::at(0.0, 0.12, 0.2),
            ),
            Creature::Zombies => (
                ctx.material3d(&Pbr {
                    base: Color::srgb(0.95, 0.72, 0.3),
                    roughness: 0.22,
                    metallic: 1.0,
                    reflectance: 0.6,
                    ..Pbr::default()
                }),
                Tf3::at(0.0, 0.12, 0.2),
            ),
            _ => (props_mat, Tf3::IDENTITY),
        };
        let _ = skeletons;
        // The fiesta's musicians' instruments too: a violin, and brass.
        let mut instruments = vec![(tuba_mesh, tuba_mat, tuba_tf)];
        if creature.fiesta() {
            let brass = ctx.material3d(&Pbr {
                base: Color::srgb(0.95, 0.72, 0.3),
                roughness: 0.22,
                metallic: 1.0,
                reflectance: 0.6,
                ..Pbr::default()
            });
            instruments.push((mm.get(ctx, &art::violin()), props_mat, Tf3::IDENTITY));
            instruments.push((mm.get(ctx, &art::tuba()), brass, Tf3::at(0.0, 0.12, 0.2)));
            if matches!(
                creature,
                Creature::Monsters | Creature::Mummies | Creature::Ghosts | Creature::Zombies
            ) {
                // (The ball's double bass and harp, the tomb's oud: wake.rs
                // `instrument`.)
                let wood = ctx.material3d(&Pbr {
                    base: Color::srgb(0.42, 0.2, 0.09),
                    roughness: 0.35,
                    metallic: 0.0,
                    reflectance: 0.5,
                    ..Pbr::default()
                });
                instruments.push((
                    mm.get(ctx, &art::guitarron()),
                    wood,
                    Tf3::at(0.0, 0.12, 0.2),
                ));
                instruments.push((mm.get(ctx, &art::harp()), props_mat, Tf3::IDENTITY));
            }
        }

        // The town: still, built once.
        let sky_mesh = mm.get(ctx, &art::sky());
        let sky = ctx.spawn3d_with(
            Some(sky_mesh),
            Some(sky_mat),
            Some(scene),
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            BOTH,
        );
        let still = op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW;
        ctx.spawn3d_with(
            Some(ground_mesh),
            Some(ground_mat),
            Some(scene),
            Tf3::IDENTITY,
            still,
            L_MAIN,
        );
        if town_place {
            ctx.spawn3d_with(
                Some(deck_mesh),
                Some(roof_mat),
                Some(scene),
                Tf3::IDENTITY,
                still,
                L_MAIN,
            );
            ctx.spawn3d_with(
                Some(neighbour_mesh),
                Some(roof_mat),
                Some(scene),
                Tf3::IDENTITY,
                still,
                L_MAIN,
            );
        }
        if !interior {
            ctx.spawn3d_with(
                Some(walls_mesh),
                Some(facade_mat),
                Some(scene),
                Tf3::IDENTITY,
                still,
                BOTH,
            );
            ctx.spawn3d_with(
                Some(tops_mesh),
                Some(props_mat),
                Some(scene),
                Tf3::IDENTITY,
                still | op::NODEF_CAST_SHADOW,
                BOTH,
            );
        }
        if town_place {
            ctx.spawn3d_with(
                Some(wires_mesh),
                Some(props_mat),
                Some(scene),
                Tf3::IDENTITY,
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                BOTH,
            );
        }
        // The materials that draw the town's lights themselves (Glow).
        let mut lit_mats = vec![ground_mat, roof_mat, facade_mat, props_mat];
        if let Some(h) = hall_mesh {
            let place = if creature == Creature::Monsters {
                [2.0, BALLROOM_H, 0.0, 0.0]
            } else {
                [1.0, TOMB_H, 0.0, 0.0]
            };
            let walls_mat = shader(
                ctx,
                crate::shaders::WALLS,
                &[place, [0.0; 4]],
                ShaderMat {
                    double_sided: true,
                    ..plain
                },
            );
            ctx.spawn3d_with(
                Some(h),
                Some(walls_mat),
                Some(scene),
                Tf3::IDENTITY,
                still,
                BOTH,
            );
            lit_mats.push(walls_mat);
        }
        for m in props {
            if !probe(4096) {
                ctx.spawn3d_with(
                    Some(m),
                    Some(props_mat),
                    Some(scene),
                    Tf3::IDENTITY,
                    op::NODEF_DEFAULT | op::NODEF_NO_CULL,
                    BOTH,
                );
            }
        }
        let mut near: Vec<Near> = Vec::new();
        if !probe(4096) {
            for (k, m) in near_meshes.iter().enumerate() {
                let (lo, hi) = m.pos.iter().fold(
                    (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
                    |(lo, hi), p| (lo.min(Vec3::from(*p)), hi.max(Vec3::from(*p))),
                );
                let id = mm.get(ctx, m);
                let node = ctx.spawn3d_with(
                    Some(id),
                    Some(props_mat),
                    Some(scene),
                    Tf3::IDENTITY,
                    op::NODEF_DEFAULT | op::NODEF_NO_CULL,
                    BOTH,
                );
                near.push(Near {
                    node,
                    index: None,
                    show: Tf3::IDENTITY,
                    lo,
                    hi,
                    reach: if k < near_wide || interior {
                        4.6
                    } else {
                        NEAR_CULL
                    },
                });
            }
        }
        let lamps = town::lamps();
        if !interior {
            let lamp_tfs: Vec<Tf3> = lamps.iter().map(|&p| Tf3::at_v(p)).collect();
            let node = ctx.instances3d(
                lamp_mesh,
                props_mat,
                Some(scene),
                &lamp_tfs,
                op::NODEF_DEFAULT,
                BOTH,
            );
            if matches!(
                creature,
                Creature::Skeletons | Creature::Zombies | Creature::Ghosts
            ) {
                near.extend(lamps.iter().enumerate().map(|(k, &p)| Near {
                    node,
                    index: Some(k),
                    show: Tf3::at_v(p),
                    lo: p - Vec3::new(0.3, 0.0, 0.3),
                    hi: p + Vec3::new(0.3, 3.9, 0.3),
                    reach: NEAR_CULL,
                }));
            }
        }
        // The lamps' halos (the torches', lower, inside; the ballroom's
        // on its chandeliers, sconces and candelabras).
        let (halo_y, halo_k) = if interior { (2.12, 0.9) } else { (3.48, 1.5) };
        let halos: Vec<Tf3> = if creature == Creature::Mummies {
            // (The tomb's torches are its candles: they flare as each spot
            // wakes, `tomb_torches`.)
            Vec::new()
        } else if creature == Creature::Monsters {
            crate::scenes::ballroom_flames()
                .into_iter()
                .filter(|&(_, k)| k != crate::scenes::SCONCE_HALO)
                .map(|(p, k)| Tf3::at_v(p).scaled(k))
                .collect()
        } else {
            lamps
                .iter()
                .map(|&p| Tf3::at_v(p + Vec3::Y * halo_y).scaled(halo_k))
                .collect()
        };
        if !probe(16) {
            let node = ctx.instances3d(
                quad,
                halo_mat,
                Some(scene),
                &halos,
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                BOTH,
            );
            if matches!(
                creature,
                Creature::Skeletons | Creature::Zombies | Creature::Ghosts
            ) {
                near.extend(halos.iter().enumerate().map(|(k, &t)| Near {
                    node,
                    index: Some(k),
                    show: t,
                    lo: lamps[k] - Vec3::new(0.3, 0.0, 0.3),
                    hi: lamps[k] + Vec3::new(0.3, 3.9, 0.3),
                    reach: NEAR_CULL,
                }));
            }
        }
        let mut bulb_nodes: Vec<(Node, Vec<Vec3>)> = Vec::new();
        if town_place {
            for (k, &m) in bulb_mats.iter().enumerate() {
                let pts = town::bulbs(k);
                let b: Vec<Tf3> = pts.iter().map(|&p| Tf3::at_v(p)).collect();
                let n = ctx.instances3d(
                    bulb_mesh,
                    m,
                    Some(scene),
                    &b,
                    op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                    BOTH,
                );
                bulb_nodes.push((n, pts));
            }
        }
        if !probe(8) {
            ctx.spawn3d_with(
                Some(mist_mesh),
                Some(mist_mat),
                Some(scene),
                Tf3::IDENTITY,
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                L_MAIN,
            );
        }
        for &m in &confetti_mats {
            ctx.spawn3d_with(
                Some(sprites_mesh),
                Some(m),
                Some(scene),
                Tf3::IDENTITY,
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                L_MAIN,
            );
        }
        let guides: [Node; MAX_LANES] = std::array::from_fn(|k| {
            ctx.spawn3d_with(
                Some(quad),
                Some(guide_mats[k]),
                Some(scene),
                hide(),
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                L_MAIN,
            )
        });
        let chevrons: [Node; MAX_LANES] = std::array::from_fn(|k| {
            ctx.spawn3d_with(
                Some(plane),
                Some(chevron_mats[k]),
                Some(scene),
                hide(),
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                L_MAIN,
            )
        });
        let ground_glow = ShaderMat {
            alpha: Alpha::Add,
            depth_write: false,
            fog: false,
            ..plain
        };
        let beam_mats: [MaterialId; MAX_LANES] = std::array::from_fn(|_| {
            shader(
                ctx,
                crate::shaders::LANTERN,
                &[[1.0, 1.0, 1.0, 1.0], [0.0, 1.0, 0.0, 0.0]],
                ground_glow,
            )
        });
        let disc_mats: [MaterialId; MAX_LANES] = std::array::from_fn(|_| {
            shader(
                ctx,
                crate::shaders::LANTERN,
                &[[1.0, 1.0, 1.0, 1.0], [1.0, 0.0, 0.0, 0.0]],
                ground_glow,
            )
        });
        let beams: [Node; MAX_LANES] = std::array::from_fn(|k| {
            ctx.spawn3d_with(
                Some(plane),
                Some(beam_mats[k]),
                Some(scene),
                hide(),
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                L_MAIN,
            )
        });
        let discs: [Node; MAX_LANES] = std::array::from_fn(|k| {
            ctx.spawn3d_with(
                Some(plane),
                Some(disc_mats[k]),
                Some(scene),
                hide(),
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                L_MAIN,
            )
        });

        // The characters.
        let zl = L_MAIN | L_ZREFL;
        let p0 = &people[0];
        let zombies: Vec<ZNodes> = (0..crate::party::POOL)
            .map(|_| {
                let mat = if zlook == 0 {
                    shader(ctx, crate::shaders::ZOMBIE, &[[0.0; 4]; 9], plain)
                } else {
                    // Open garments: both sides drawn.
                    shader(
                        ctx,
                        crate::shaders::ZOMBIE_RAGGED,
                        &[[0.0; 4]; 13],
                        ShaderMat {
                            double_sided: true,
                            ..plain
                        },
                    )
                };
                let root = ctx.spawn3d_with(None, None, Some(scene), hide(), 0, zl);
                let f = op::NODEF_DEFAULT;
                let body = ctx.spawn3d_with(
                    Some(p0.body[0]),
                    Some(mat),
                    Some(root),
                    Tf3::IDENTITY,
                    f,
                    zl,
                );
                let upper: [Node; 2] = std::array::from_fn(|i| {
                    ctx.spawn3d_with(
                        Some(p0.upper[i]),
                        Some(mat),
                        Some(body),
                        Tf3::IDENTITY,
                        f,
                        zl,
                    )
                });
                let fore: [Node; 2] = std::array::from_fn(|i| {
                    ctx.spawn3d_with(
                        Some(p0.fore[i]),
                        Some(mat),
                        Some(upper[i]),
                        Tf3::IDENTITY,
                        f,
                        zl,
                    )
                });
                let legs: [Node; 2] = std::array::from_fn(|i| {
                    ctx.spawn3d_with(
                        Some(p0.legs[i]),
                        Some(mat),
                        Some(root),
                        Tf3::IDENTITY,
                        f,
                        zl,
                    )
                });
                let hat = ctx.spawn3d_with(
                    Some(hat_meshes[0]),
                    Some(mat),
                    Some(body),
                    Tf3::IDENTITY,
                    f,
                    zl,
                );
                let tuba =
                    ctx.spawn3d_with(Some(tuba_mesh), Some(tuba_mat), Some(body), tuba_tf, f, zl);
                ctx.set_visible(tuba, false);
                ZNodes {
                    root,
                    body,
                    upper,
                    fore,
                    legs,
                    hat,
                    tuba,
                    mat,
                    shown: false,
                    look: 0,
                    kind: 0,
                    awake_mesh: false,
                    hat_kind: 0,
                    hat_on: true,
                    tuba_on: false,
                    inst: -1,
                    sent: [-1.0; 3],
                }
            })
            .collect();
        let shadows = ctx.instances3d(
            plane,
            shadow_mat,
            Some(scene),
            &[hide(); crate::party::POOL],
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            L_MAIN,
        );
        let mut moji = Vec::new();
        // (The Monster Ball's host is the patchwork giant himself.)
        if creature != Creature::Monsters && !probe(2048) {
            // (Two catrinas, then two catrines: a procession mixes its
            // giants, `place_moji`.)
            // (The tomb's: the giant pharaoh.)
            for k in 0..MOJI {
                let catrin = k >= MOJI / 2;
                let (body, arm) = if creature == Creature::Zombies {
                    (
                        crate::fiesta::giant_tuba_player(),
                        crate::fiesta::giant_arm(
                            lin(0.75, 0.2, 0.25),
                            lin(0.95, 0.8, 0.3),
                            lin(0.55, 0.78, 0.45),
                        ),
                    )
                } else if creature == Creature::Ghosts {
                    let sheet = lin(0.96, 0.95, 0.92);
                    (
                        crate::fiesta::giant_ghost(),
                        crate::fiesta::giant_arm(sheet, sheet, sheet),
                    )
                } else if creature == Creature::Mummies {
                    (
                        crate::fiesta::giant_pharaoh(),
                        crate::fiesta::giant_arm(
                            lin(0.93, 0.9, 0.82),
                            lin(0.95, 0.7, 0.2),
                            lin(0.95, 0.7, 0.2),
                        ),
                    )
                } else {
                    (
                        crate::fiesta::mojiganga(catrin),
                        crate::fiesta::mojiganga_arm(catrin),
                    )
                };
                let body = mm.get(ctx, &body);
                let arms = [mm.get(ctx, &art::mirrored(&arm)), mm.get(ctx, &arm)];
                let root = ctx.spawn3d_with(
                    Some(body),
                    Some(props_mat),
                    Some(scene),
                    hide(),
                    op::NODEF_VISIBLE,
                    L_MAIN,
                );
                let a = arms.map(|m| {
                    ctx.spawn3d_with(
                        Some(m),
                        Some(props_mat),
                        Some(root),
                        Tf3::IDENTITY,
                        op::NODEF_VISIBLE,
                        L_MAIN,
                    )
                });
                moji.push([root, a[0], a[1]]);
            }
        }
        let focus: [Node; MAX_LANES] = std::array::from_fn(|_| {
            let n = ctx.light3d(
                &Light::point(Color::srgb(1.0, 0.93, 0.82), 55_000.0, 6.0),
                Some(scene),
                Tf3::IDENTITY,
            );
            ctx.set_visible(n, false);
            n
        });

        // The set pieces.
        let mut set = SetPieces::default();
        let warm_glow = |ctx: &mut Ctx| {
            shader(
                ctx,
                crate::shaders::GLOW,
                &[p4(lin(1.0, 0.62, 0.26), 3.4), [0.0, 11.0, 0.0, 0.0]],
                ShaderMat {
                    vertex: true,
                    alpha: Alpha::Add,
                    depth_write: false,
                    fog: false,
                    ..ShaderMat::new(ShaderSrc::Inline(""))
                },
            )
        };
        if !candle_spots.is_empty() {
            let m = warm_glow(ctx);
            let total: usize = candle_spots.iter().map(|c| c.len()).sum();
            set.candles = Some(ctx.instances3d(
                quad,
                m,
                Some(scene),
                &vec![hide(); total + crate::party::POOL],
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                L_MAIN,
            ));
            set.candles_base = total;
            set.candle_spots = candle_spots;
            set.candles_lit = [usize::MAX; 3];
        }
        if creature == Creature::Mummies {
            let lid_meshes = [
                mm.get(ctx, &crate::scenes::case_lid(-1.0)),
                mm.get(ctx, &crate::scenes::case_lid(1.0)),
                mm.get(ctx, &crate::scenes::chest_lid()),
            ];
            for spot in 0..3 {
                for l in crate::scenes::lids(spot) {
                    let mesh = if l.case {
                        lid_meshes[if l.side > 0.0 { 1 } else { 0 }]
                    } else {
                        lid_meshes[2]
                    };
                    let n = ctx.spawn3d_with(
                        Some(mesh),
                        Some(props_mat),
                        Some(scene),
                        lid_tf(&l, 0.0),
                        op::NODEF_DEFAULT,
                        BOTH,
                    );
                    set.lids.push((spot, l, n, -1.0));
                }
            }
            let mut q = crate::art::Mb::new();
            let h = 0.5;
            q.quad(
                [
                    Vec3::new(-h, -h, 0.0),
                    Vec3::new(h, -h, 0.0),
                    Vec3::new(h, h, 0.0),
                    Vec3::new(-h, h, 0.0),
                ],
                Vec3::Z,
                [
                    Vec2::new(0.0, 0.0),
                    Vec2::new(1.0, 0.0),
                    Vec2::new(1.0, 1.0),
                    Vec2::new(0.0, 1.0),
                ],
                Vec2::ZERO,
                [1.0; 4],
            );
            let tile_mesh = mm.get(ctx, &q.m);
            for side in [-1.0f32, 1.0] {
                for k in 0..GLYPHS.len() {
                    let pose = if GLYPHS[k] == Glyph::Wide { 0.0 } else { 1.0 };
                    let mat = shader(
                        ctx,
                        crate::shaders::TILE,
                        &[[pose, 0.0, 0.0, 3.0], [1.0; 4]],
                        ShaderMat::new(ShaderSrc::Inline("")),
                    );
                    let n = ctx.spawn3d_with(
                        Some(tile_mesh),
                        Some(mat),
                        Some(scene),
                        hide(),
                        op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
                        BOTH,
                    );
                    set.tiles.push((side, k, n, mat, 0.0));
                    lit_mats.push(mat);
                }
            }
            set.tiles_at = usize::MAX;
            // The great door: its two leaves on their hinges, the light
            // beyond (hidden till it opens).
            for side in [-1.0f32, 1.0] {
                let mesh = mm.get(ctx, &crate::scenes::door_leaf(side));
                let n = ctx.spawn3d_with(
                    Some(mesh),
                    Some(props_mat),
                    Some(scene),
                    door_tf(side, 0.0),
                    op::NODEF_DEFAULT,
                    BOTH,
                );
                set.door.push((side, n));
            }
            let glow = mm.get(ctx, &crate::scenes::door_glow());
            let gold = ctx.material3d(&Pbr {
                base: Color::srgb(0.12, 0.08, 0.03),
                emissive: Vec3::new(1.5, 0.92, 0.3),
                roughness: 0.9,
                double_sided: true,
                ..Pbr::default()
            });
            let g = ctx.spawn3d_with(
                Some(glow),
                Some(gold),
                Some(scene),
                Tf3::IDENTITY,
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                BOTH,
            );
            ctx.set_visible(g, false);
            set.door_glow = Some(g);
        }
        if creature == Creature::Monsters {
            let wm = mm.get(ctx, &crate::scenes::ballroom_windows(BALLROOM_H));
            let mat = shader(
                ctx,
                crate::shaders::PROPS,
                &[[0.0; 4]; 4],
                ShaderMat {
                    vertex: true,
                    double_sided: true,
                    ..ShaderMat::new(ShaderSrc::Inline(""))
                },
            );
            ctx.spawn3d_with(
                Some(wm),
                Some(mat),
                Some(scene),
                Tf3::IDENTITY,
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                BOTH,
            );
            set.windows = Some(mat);
            lit_mats.push(mat);
            let wings = [mm.get(ctx, &bat_wing(-1.0)), mm.get(ctx, &bat_wing(1.0))];
            for lane in 0..MAX_LANES {
                for _ in 0..3 {
                    let root = ctx.spawn3d_with(
                        None,
                        None,
                        Some(scene),
                        hide(),
                        op::NODEF_VISIBLE,
                        L_MAIN,
                    );
                    let w: [Node; 2] = std::array::from_fn(|k| {
                        ctx.spawn3d_with(
                            Some(wings[k]),
                            Some(props_mat),
                            Some(root),
                            Tf3::IDENTITY,
                            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                            L_MAIN,
                        )
                    });
                    set.bats.push((lane, root, w, Vec3::ZERO));
                }
            }
        }
        if creature.fiesta() {
            // The gift sleepers' bunches of marigolds (wake.rs: caught).
            let bunch = mm.get(
                ctx,
                &match creature {
                    Creature::Monsters => crate::fiesta::rose(),
                    Creature::Mummies => crate::fiesta::scarab(),
                    Creature::Ghosts => crate::fiesta::moonflower(),
                    Creature::Zombies => crate::fiesta::cupcake(),
                    _ => crate::fiesta::bunch(),
                },
            );
            for _ in 0..MAX_LANES {
                let n = ctx.spawn3d_with(
                    Some(bunch),
                    Some(props_mat),
                    Some(scene),
                    hide(),
                    op::NODEF_VISIBLE,
                    L_MAIN,
                );
                set.hats.push(n);
            }
        }

        let mut w = World {
            scene,
            meshes: mm,
            focus,
            zlook,
            people,
            hat_meshes,
            instruments,
            mist_mesh,
            sky_mat,
            ground_mat,
            roof_mat,
            facade_mat,
            props_mat,
            bulb_mats,
            bulb_nodes,
            bulbs_hidden: Vec::new(),
            near_hidden: vec![false; near.len()],
            near,
            halo_mat,
            mist_mat,
            confetti_mats,
            guide_mats,
            chevron_mats,
            sky,
            zombies,
            shadows,
            moji,
            guides,
            chevrons,
            beams,
            discs,
            beam_mats,
            disc_mats,
            lamp_lights: Vec::new(),
            party_lights: Vec::new(),
            lamp_glows: Vec::new(),
            focus_at: [None; MAX_LANES],
            lit_mats,
            sent_glows: Vec::new(),
            moon: None,
            mirror: None,
            tier: *tier,
            mood: 0.0,
            lit: [0.0; 4],
            sent_lit: [-1.0; 4],
            sent_mood: -1.0,
            lamps_at: usize::MAX,
            next_confetti: 0,
            flash: Vec3::ZERO,
            heads: vec![Vec3::ZERO; crate::party::POOL],
            hands: vec![[Vec3::ZERO; 2]; crate::party::POOL],
            set,
            storm: 5.0,
            bolt: 0.0,
            bolt_t: 99.0,
            dance_time: 0.0,
            crew: [None; MAX_LANES],
            hat_at: [None; MAX_LANES],
        };
        w.set_still(ctx);
        w.apply_tier(ctx, tier);
        w.set_mood(ctx, 0.0, 0.0);
        w
    }

    /// The parts of the look that never change: the sky's moon, the
    /// ground's stones and grass, the post-processing.
    fn set_still(&mut self, ctx: &mut Ctx) {
        let set = setting(Creature::now());
        ctx.set_params(
            self.sky_mat,
            0,
            &[
                p4(set.zenith, 0.0),
                p4(set.horizon, 0.1),
                p4(set.moon, set.moon_size),
                p4(set.moon_colour, set.halo),
                [set.stars, set.clouds, set.cloud_light, 0.0],
                p4(set.below, 0.0),
            ],
        );
        for (m, roof) in [
            (self.ground_mat, ground_mode(Creature::now())),
            (self.roof_mat, 1.0),
        ] {
            ctx.set_params(m, 1, &[[set.wet, set.puddles, 0.0, roof]]);
            ctx.set_params(
                m,
                3,
                &[
                    p4(set.horizon.lerp(set.zenith, 0.4), 0.0),
                    p4(set.zenith * 1.5, 0.0),
                    p4(set.stones, 0.0),
                    p4(set.grass, 0.0),
                ],
            );
            ctx.set_params(m, 7, &[[burst_mode(Creature::now()), 0.0, 0.0, 0.0]]);
        }
        // (Param 4 w: the plaza's adobe walls and windows.)
        let adobe = if Creature::now() == Creature::Skeletons {
            1.0
        } else {
            0.0
        };
        ctx.set_params(
            self.facade_mat,
            1,
            &[
                p4(set.window, 2.6),
                p4(lin(0.02, 0.025, 0.035), 0.35),
                [0.0; 4],
                p4(set.horizon.lerp(set.zenith, 0.5), adobe),
            ],
        );
        ctx.set_params(
            self.props_mat,
            0,
            &[
                p4(Vec3::ONE, 5.0),
                [0.0; 4],
                [0.0, 0.0, 0.0, 0.06],
                p4(lin(0.06, 0.07, 0.11), 0.0),
            ],
        );
        if let Some(m) = self.set.windows {
            ctx.set_params(
                m,
                0,
                &[
                    p4(Vec3::ONE, 1.4),
                    [0.0; 4],
                    [0.0; 4],
                    p4(lin(0.06, 0.07, 0.11), 0.0),
                ],
            );
        }
        ctx.post3d(&Post {
            tonemap: op::TONEMAP_TONY,
            exposure_ev: EXPOSURE_EV,
            bloom: if probe(512) {
                0.0
            } else if Creature::now() == Creature::Monsters {
                0.16
            } else {
                0.24
            },
            bloom_boost: 0.7,
            bloom_threshold: 0.0,
        });
    }

    /// The moon, with the tier's shadow.
    fn set_moon(&mut self, ctx: &mut Ctx) {
        if let Some(m) = self.moon.take() {
            ctx.despawn(m);
        }
        let set = setting(Creature::now());
        let mut l = Light::sun(
            Color::srgb(set.sun.0, set.sun.1, set.sun.2),
            set.sun_lux,
            self.tier.shadows,
        );
        l.shadow_distance = self.tier.shadow_distance;
        self.moon = Some(ctx.light3d(&l, Some(self.scene), Tf3::looking_dir(-set.moon)));
    }

    /// A quality tier: the render scale, the moon's shadow, the
    /// reflection view, the party lights, the mist.
    pub fn apply_tier(&mut self, ctx: &mut Ctx, t: &Tier) {
        let t = &Tier {
            real_lights: t.real_lights || probe(256),
            ..*t
        };
        let mist_changed = t.mist != self.tier.mist;
        let real_changed = t.real_lights != self.tier.real_lights;
        let lights_changed =
            t.lights != self.tier.lights || self.party_lights.is_empty() || real_changed;
        self.tier = *t;
        if real_changed {
            // The street lamps and the focus lights switch between real
            // lights and Glows: placed afresh.
            for n in self.lamp_lights.drain(..) {
                ctx.despawn(n);
            }
            self.lamp_glows.clear();
            self.lamps_at = usize::MAX;
            for n in self.focus {
                ctx.set_visible(n, false);
            }
            self.focus_at = [None; MAX_LANES];
        }
        ctx.scene3d(&Scene3d {
            msaa: t.msaa,
            render_scale: t.render_scale,
            sharpen: 0.4,
            clear: Color::srgb(0.02, 0.025, 0.04),
        });
        self.set_mirror(ctx);
        self.set_moon(ctx);
        if mist_changed {
            ctx.replace_mesh3d(self.mist_mesh, &art::sprites(t.mist, 21));
        }
        if lights_changed {
            for (n, ..) in self.party_lights.drain(..) {
                if let Some(n) = n {
                    ctx.despawn(n);
                }
            }
            // Party lights at each spot (as many as the tier has), switched
            // on as the spot wakes: real lights, or Glows.
            let colours = [
                (1.0, 0.62, 0.32),
                (1.0, 0.45, 0.6),
                (1.0, 0.8, 0.55),
                (0.95, 0.55, 0.3),
            ];
            // (Softer in the ballroom: its polished floor would show each
            // as a white-hot pool.)
            let power = if Creature::now() == Creature::Monsters {
                110_000.0
            } else {
                260_000.0
            };
            for spot in 0..4 {
                for (k, &p) in town::party_lights(spot)
                    .iter()
                    .enumerate()
                    .take(if probe(2) { 0 } else { t.lights })
                {
                    let (r, g, b) = colours[k % 4];
                    let n = t.real_lights.then(|| {
                        let n = ctx.light3d(
                            &Light::point(Color::srgb(r, g, b), power, 22.0),
                            Some(self.scene),
                            Tf3::at_v(p),
                        );
                        ctx.set_visible(n, false);
                        n
                    });
                    let glow = Glow {
                        on: false,
                        ..Glow::new(lin(r, g, b), power, 22.0, p)
                    };
                    self.party_lights.push((n, spot, k, glow));
                }
            }
            self.sent_lit = [-1.0; 4];
        }
    }

    fn set_mirror(&mut self, ctx: &mut Ctx) {
        let t = self.tier;
        let plane = 0.0;
        let layers = if t.mirror_zombies {
            L_REFL | L_ZREFL
        } else {
            L_REFL
        };
        let view = View {
            mode: op::VIEW_MIRROR,
            plane_y: plane,
            scale: t.mirror,
            hdr: true,
            layers,
            clear: Color::srgb(0.02, 0.025, 0.04),
            ..View::default()
        };
        // The phone tiers (no real lights) keep the reflection, a second
        // view of the scene, only where there are puddles to show it (the
        // zombies' wet street): elsewhere it was a faint sheen for a large
        // share of the S10e's frame.
        let wanted = t.mirror > 0.0 && (t.real_lights || setting(Creature::now()).puddles > 0.0);
        match (self.mirror, wanted) {
            (None, true) => {
                let tex = ctx.view3d(&view);
                for m in [self.ground_mat, self.roof_mat] {
                    ctx.set_material_texture(m, 0, tex);
                }
                self.mirror = Some(tex);
            }
            (Some(tex), true) => ctx.set_view3d(tex, &view),
            (Some(tex), false) => {
                ctx.view3d_off(tex);
                for m in [self.ground_mat, self.roof_mat] {
                    ctx.set_material_texture(m, 0, TexId::BLACK);
                }
                self.mirror = None;
            }
            (None, false) => {
                for m in [self.ground_mat, self.roof_mat] {
                    ctx.set_material_texture(m, 0, TexId::BLACK);
                }
            }
        }
        let on = if self.mirror.is_some() { 1.0 } else { 0.0 };
        let set = setting(Creature::now());
        ctx.set_params(
            self.ground_mat,
            1,
            &[[set.wet, set.puddles, on, ground_mode(Creature::now())]],
        );
        ctx.set_params(self.roof_mat, 1, &[[set.wet, set.puddles * 1.2, on, 1.0]]);
    }
    /// The night at a mood (0 gloomy .. 1 a block party), and the
    /// fireworks' flash.
    fn set_mood(&mut self, ctx: &mut Ctx, k: f32, glow: f32) {
        let m = mood(k);
        let b = self.bolt * 0.35;
        ctx.ambient3d(
            Color::linear_rgba(
                m.ambient.x + self.flash.x * 2.0 + b * 0.7,
                m.ambient.y + self.flash.y * 2.0 + b * 0.8,
                m.ambient.z + self.flash.z * 2.0 + b,
                1.0,
            ),
            m.ambient_lux * (1.0 + b),
        );
        ctx.fog3d(
            &Fog::Exp {
                color: Color::linear_rgba(m.fog.x, m.fog.y, m.fog.z, 1.0),
                density: m.fog_density,
            },
            Some((Color::linear_rgba(0.35, 0.4, 0.55, 0.25), 12.0)),
        );
        let warm = m.warmth;
        ctx.grade3d(&Grade {
            lift: Vec3::new(0.005, 0.01, 0.03).lerp(Vec3::new(0.02, 0.01, 0.02), warm),
            gamma: Vec3::ONE,
            gain: Vec3::new(0.97, 1.0, 1.05).lerp(Vec3::new(1.06, 1.0, 0.95), warm),
            contrast: 1.08,
            saturation: m.saturation,
            vignette: 0.42,
            vignette_softness: 0.55,
            tint: Vec3::ONE,
        });
        ctx.set_params(
            self.sky_mat,
            1,
            &[p4(
                lin(0.06, 0.075, 0.12).lerp(lin(0.1, 0.07, 0.1), warm),
                m.glow + glow,
            )],
        );
        ctx.set_params(
            self.mist_mat,
            0,
            &[
                p4(m.fog * 2.2 + Vec3::new(0.01, 0.01, 0.015), m.mist),
                [14.0, 3.0, 13.0, 0.25],
                [4.5, 0.0, 0.0, 0.0],
            ],
        );
    }

    /// Where each spot's lights are: the bulbs, the windows, the party
    /// lights, the confetti on the ground.
    fn set_lit(&mut self, ctx: &mut Ctx) {
        for k in 0..4 {
            if (self.lit[k] - self.sent_lit[k]).abs() < 0.004 {
                continue;
            }
            self.sent_lit[k] = self.lit[k];
            let l = self.lit[k];
            // A few bulbs glow dimly even asleep; awake, all of them, in
            // party colours.
            ctx.set_params(
                self.bulb_mats[k],
                0,
                &[[
                    0.12 + 0.88 * l,
                    3.0 + 7.0 * l,
                    (l * 1.6 - 0.3).clamp(0.0, 1.0),
                    0.5,
                ]],
            );
            for (n, spot, i, glow) in self.party_lights.iter_mut() {
                if *spot == k {
                    let on = (l * 4.0).round() as usize > *i || (k == 3 && l > 0.01);
                    match n {
                        Some(n) => ctx.set_visible(*n, on),
                        None => glow.on = on,
                    }
                }
            }
        }
        let w = |l: f32| 0.1 + 0.6 * l;
        let far = 0.2 + 0.25 * self.lit[..3].iter().sum::<f32>() / 3.0;
        ctx.set_params(
            self.facade_mat,
            0,
            &[[w(self.lit[0]), w(self.lit[1]), w(self.lit[2]), far]],
        );
        for m in [self.ground_mat, self.roof_mat] {
            ctx.set_params(
                m,
                2,
                &[[self.lit[0], self.lit[1], self.lit[2], self.lit[3]]],
            );
        }
    }

    /// Without real lights: the Glows to the materials that draw them, the
    /// scene's the strongest round the spot, each zombie its own three.
    fn send_glows(&mut self, ctx: &mut Ctx, party: &Party, spot: usize) {
        if self.tier.real_lights {
            if !self.sent_glows.is_empty() {
                self.sent_glows.clear();
                for &m in &self.lit_mats {
                    ctx.set_params(m, 8, &[[0.0; 4]; SCENE_GLOWS]);
                }
                for n in &self.zombies {
                    ctx.set_params(n.mat, 13, &[[0.0; 4]; ZOMBIE_GLOWS]);
                }
            }
            return;
        }
        let mut glows: Vec<Glow> = self.lamp_glows.clone();
        glows.extend(self.party_lights.iter().map(|l| l.3).filter(|g| g.on));
        glows.extend(
            self.focus_at
                .iter()
                .flatten()
                .map(|&p| Glow::new(lin(1.0, 0.93, 0.82), 55_000.0, 6.0, p)),
        );
        // (As many as the tier draws, the rest off: a zero is skipped.)
        let mut scene = strongest(
            &glows,
            town::spot(spot).at(0.0, 0.0, 9.0),
            self.tier.glows.min(SCENE_GLOWS),
        );
        scene.resize(SCENE_GLOWS, [0.0; 4]);
        if scene != self.sent_glows {
            for &m in &self.lit_mats {
                ctx.set_params(m, 8, &scene);
            }
            self.sent_glows = scene;
        }
        for (i, z) in party.zombies.iter().enumerate() {
            if z.shown() {
                let at = self.heads[i] - Vec3::Y * 0.7;
                let mut own = strongest(&glows, at, self.tier.figure_glows.min(ZOMBIE_GLOWS));
                own.resize(ZOMBIE_GLOWS, [0.0; 4]);
                ctx.set_params(self.zombies[i].mat, 13, &own);
            }
        }
    }

    /// The street lamps' lights (real, or Glows): the four nearest `at`.
    fn place_lamps(&mut self, ctx: &mut Ctx, at: Vec3, spot: usize) {
        if self.lamps_at == spot {
            return;
        }
        self.lamps_at = spot;
        if probe(1) {
            return;
        }
        // (The ballroom's hang under its chandeliers.)
        let mut lamps = if Creature::now() == Creature::Monsters {
            crate::scenes::ballroom_lights()
        } else {
            town::lamps()
        };
        lamps.sort_by(|a, b| a.distance(at).total_cmp(&b.distance(at)));
        if !self.tier.real_lights {
            let (r, g, b) = setting(Creature::now()).lamp;
            self.lamp_glows = lamps
                .iter()
                .take(LAMP_LIGHTS)
                .map(|&p| Glow::new(lin(r, g, b), 150_000.0, 16.0, p + Vec3::Y * 3.45))
                .collect();
            return;
        }
        if self.lamp_lights.is_empty() {
            for _ in 0..LAMP_LIGHTS {
                let (r, g, b) = setting(Creature::now()).lamp;
                let n = ctx.light3d(
                    &Light::point(Color::srgb(r, g, b), 150_000.0, 16.0),
                    Some(self.scene),
                    Tf3::IDENTITY,
                );
                self.lamp_lights.push(n);
            }
        }
        for (k, &n) in self.lamp_lights.iter().enumerate() {
            let p = lamps.get(k).copied().unwrap_or(Vec3::new(0.0, -50.0, 0.0));
            ctx.set_transform3d(n, Tf3::at_v(p + Vec3::Y * 3.45));
        }
    }

    /// A burst of confetti at `at` (a woken zombie, a slap).
    pub fn confetti(&mut self, ctx: &mut Ctx, at: Vec3, big: bool) {
        let m = self.confetti_mats[self.next_confetti];
        self.next_confetti = (self.next_confetti + 1) % CONFETTI;
        let now = ctx.time().max(0.001);
        ctx.set_params(m, 3, &[[burst_mode(Creature::now()), 0.0, 0.0, 0.0]]);
        ctx.set_params(
            m,
            0,
            &[
                [now, at.x, at.y, at.z],
                [
                    if big { 5.5 } else { 3.6 },
                    3.2,
                    if big { 0.085 } else { 0.07 },
                    0.0,
                ],
            ],
        );
    }

    /// The bats of `lane` burst into confetti (they were clapped).
    pub fn bats_burst(&mut self, ctx: &mut Ctx, lane: usize) {
        let at: Vec<Vec3> = self
            .set
            .bats
            .iter()
            .filter(|b| b.0 == lane)
            .map(|b| b.3)
            .collect();
        if self.set.bats_out[lane] {
            for (k, p) in at.into_iter().enumerate() {
                if k < 2 {
                    self.confetti(ctx, p, k == 0);
                }
            }
        }
    }

    /// The ghosts' finale: lanterns floating up from `at` over the manor
    /// (the confetti's pool, rising, soft and glowing, slow).
    pub fn lanterns(&mut self, ctx: &mut Ctx, at: Vec3) {
        let m = self.confetti_mats[self.next_confetti];
        self.next_confetti = (self.next_confetti + 1) % CONFETTI;
        let now = ctx.time().max(0.001);
        ctx.set_params(m, 0, &[[now, at.x, at.y, at.z], [1.2, 9.0, 0.32, -100.0]]);
        ctx.set_params(m, 3, &[[4.0, 1.4, 0.0, 0.0]]);
    }

    /// Every frame: the characters, the effects, the lights and the mood.
    /// `finale`: 0 in the party, rising through the creature's finale.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        ctx: &mut Ctx,
        party: &Party,
        finale: f32,
        cam: &Camera3,
        spot: usize,
        mood_target: f32,
        guides: [Option<Guide>; MAX_LANES],
    ) {
        let dt = ctx.dt();
        let time = ctx.time();
        ctx.set_transform3d(self.sky, Tf3::at_v(cam.pos));
        self.place_lamps(ctx, town::spot(spot).at(0.0, 0.0, 9.0), spot);
        // The mood and the lights ease towards the party's.
        let k = 1.0 - (-dt / 0.9).exp();
        self.mood += (mood_target - self.mood) * k;
        let lit_target = [
            party.lit[0],
            party.lit[1],
            party.lit[2],
            if finale > 0.0 { 1.0 } else { 0.0 },
        ];
        for i in 0..4 {
            self.lit[i] += (lit_target[i] - self.lit[i]) * (1.0 - (-dt / 0.6).exp());
            if (lit_target[i] - self.lit[i]).abs() < 0.003 {
                self.lit[i] = lit_target[i];
            }
        }
        self.set_lit(ctx);
        // The finale: a warm pulse of light on everything, and the
        // dancers cheering with it.
        let joy = finale * (0.5 + 0.5 * (time * 2.2).sin()).max(0.0);
        let flash = setting(Creature::now()).window * 0.012 * joy;
        self.flash = self.flash.lerp(flash, 1.0 - (-dt / 0.2).exp());
        let fl = p4(self.flash, 0.0);
        for m in [self.ground_mat, self.roof_mat] {
            ctx.set_params(m, 0, &[fl]);
        }
        ctx.set_params(self.facade_mat, 3, &[fl]);
        ctx.set_params(self.props_mat, 1, &[fl]);
        if (self.mood - self.sent_mood).abs() > 0.004
            || self.flash.length() > 0.001
            || flash.length() > 0.0
        {
            self.sent_mood = self.mood;
            self.set_mood(ctx, self.mood, joy * 0.3);
        }
        let glass = 3.0 + 3.0 * self.mood;
        ctx.set_params(self.props_mat, 0, &[p4(Vec3::ONE, glass)]);
        // The dancers' clock stops while the music stops (a freeze).
        if !party.music_stopped() {
            self.dance_time += dt;
        }
        // The crew's mirror, eased.
        for l in 0..MAX_LANES {
            self.crew[l] = match (self.crew[l], party.crew[l]) {
                (Some(a), Some(b)) => {
                    let k = 1.0 - (-dt / 0.1).exp();
                    Some([a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k])
                }
                (_, b) => b,
            };
        }
        let creature = Creature::now();
        ctx.set_params(
            self.halo_mat,
            0,
            &[p4(lin(1.0, 0.72, 0.42), 0.55 + 0.35 * (1.0 - self.mood))],
        );

        // The characters.
        let mut bigs: Vec<(usize, Tf3)> = Vec::new();
        let mut shadows = Vec::with_capacity(self.zombies.len());
        for (i, z) in party.zombies.iter().enumerate() {
            let n = &mut self.zombies[i];
            if !z.shown() || probe(2048) {
                if n.shown {
                    n.shown = false;
                    ctx.set_visible(n.root, false);
                }
                shadows.push(hide());
                continue;
            }
            if !self.moji.is_empty() && z.big && bigs.len() < MOJI {
                // The Day of the Dead's Big Sleeper: the mojiganga, not the
                // figure (placed below).
                if n.shown {
                    n.shown = false;
                    ctx.set_visible(n.root, false);
                }
                let t = if matches!(z.state, State::Dancing | State::Cheering) {
                    self.dance_time
                } else {
                    time
                };
                let p: Pose = zombie::pose_in(z, t, joy, creature, None);
                bigs.push((i, p.root));
                self.heads[i] = p.root.pos + Vec3::Y * (crate::fiesta::MOJIGANGA_H - 0.45);
                self.hands[i] = [p.root.pos + Vec3::Y * 1.0; 2];
                shadows.push(Tf3 {
                    pos: p.root.pos + Vec3::Y * 0.015,
                    rot: Quat::IDENTITY,
                    scale: Vec3::new(1.6, 1.0, 1.4),
                });
                continue;
            }
            if z.big {
                // (A Big Sleeper the camera passes close to, as the band
                // walks along in a glide, is left out: never its back
                // across the view.)
                let h = crate::wake::FIGURE_H * crate::wake::BIG_SIZE + 0.2;
                let (lo, hi) = (
                    z.pos.with_y(0.0) - Vec3::new(0.7, 0.0, 0.7),
                    z.pos.with_y(0.0) + Vec3::new(0.7, h, 0.7),
                );
                if cam.pos.clamp(lo, hi).distance(cam.pos) < NEAR_CULL - 0.8 {
                    if n.shown {
                        n.shown = false;
                        ctx.set_visible(n.root, false);
                    }
                    shadows.push(hide());
                    continue;
                }
            }
            if !n.shown {
                n.shown = true;
                ctx.set_visible(n.root, true);
            }
            let zlook = self.zlook;
            let dress = |look: u32, leader: bool| {
                if zlook == 0 {
                    (outfit(look, leader), [0.0; 2], None)
                } else {
                    let kind = zlooks::leader_kind(zlook)
                        .filter(|_| leader)
                        .unwrap_or_else(|| zlooks::kind_of(zlook, look));
                    let (o, w, extra) = ragged_outfit(zlook, kind, look, leader);
                    (o, w, Some(extra))
                }
            };
            if n.look != z.look || n.sent[0] < 0.0 {
                n.look = z.look;
                let (o, w, extra) = dress(z.look, z.leader);
                ctx.set_params(
                    n.mat,
                    0,
                    &[
                        p4(o[0], z.wake),
                        p4(o[1], 0.35),
                        p4(o[2], w[0]),
                        p4(o[3], w[1]),
                        p4(o[4], 0.0),
                        p4(o[5], 0.0),
                        p4(o[6], 0.0),
                    ],
                );
                if let Some(extra) = extra {
                    ctx.set_params(n.mat, 9, &extra);
                }
                n.sent = [z.wake, -1.0, -1.0];
                // Its person's parts.
                let kind = if zlook == 0 {
                    0
                } else {
                    zlooks::leader_kind(zlook)
                        .filter(|_| z.leader)
                        .unwrap_or_else(|| zlooks::kind_of(zlook, z.look))
                        as usize
                };
                if kind != n.kind {
                    n.kind = kind;
                    let pm = &self.people[kind];
                    ctx.set_mesh3d(n.body, Some(pm.body[n.awake_mesh as usize]), None);
                    for k in 0..2 {
                        ctx.set_mesh3d(n.upper[k], Some(pm.upper[k]), None);
                        ctx.set_mesh3d(n.fore[k], Some(pm.fore[k]), None);
                        ctx.set_mesh3d(n.legs[k], Some(pm.legs[k]), None);
                    }
                }
            }
            // Whom it mirrors: the zombies' crew dancing at this spot copies
            // the player on its side; the ghost mirror its own player.
            let lanes = party.lanes.len();
            let side_lane = if lanes > 1 && z.pos.x > party.origin.x {
                1
            } else {
                0
            };
            let crew = match (creature, z.state) {
                (Creature::Zombies, State::Dancing)
                    if z.awake && !z.leader && z.spot == party.spot && finale == 0.0 =>
                {
                    self.crew[side_lane.min(MAX_LANES - 1)]
                }
                (Creature::Ghosts, State::Asking) if matches!(z.want, Some(Want::Dance(_))) => {
                    self.crew[z.lane.min(MAX_LANES - 1)]
                }
                _ => None,
            };
            let t = if matches!(z.state, State::Dancing | State::Cheering) {
                self.dance_time
            } else {
                time
            };
            let p: Pose = zombie::pose_in(z, t, joy, creature, crew);
            // Whose colour rims it: the player it's asking.
            // (The fiesta: also one chosen and coming over, and one in a
            // lantern's light, more softly.)
            let coming = party.is_fiesta()
                && z.state == State::Coming
                && !z.back
                && !z.awake
                && z.want.is_some();
            let asking = (z.state == State::Asking || coming) && !z.awake;
            let lit = z.lit_by.filter(|_| !asking);
            let rim_slot = if asking {
                party.lanes.get(z.lane).map(|l| l.slot)
            } else {
                lit
            };
            let glow = if asking {
                0.6 + 0.25 * (time * 3.0).sin()
            } else if lit.is_some() {
                0.45 + 0.15 * (time * 2.2).sin()
            } else {
                0.0
            };
            if (z.wake - n.sent[0]).abs() > 0.004
                || (glow - n.sent[1]).abs() > 0.02
                || self.flash.length() > 0.0005
                || n.sent[2] != p.root.pos.y
            {
                let rim = match (rim_slot, z.want) {
                    (_, Some(Want::Together)) | (None, _) => lin(0.35, 0.45, 0.75),
                    (Some(s), _) => player(s),
                };
                let o = dress(z.look, z.leader).0;
                ctx.set_params(n.mat, 0, &[p4(o[0], z.wake)]);
                ctx.set_params(n.mat, 7, &[p4(rim, glow), p4(self.flash, p.root.pos.y)]);
                n.sent = [z.wake, glow, p.root.pos.y];
            }
            if n.awake_mesh != p.awake {
                n.awake_mesh = p.awake;
                ctx.set_mesh3d(
                    n.body,
                    Some(self.people[n.kind].body[p.awake as usize]),
                    None,
                );
            }
            let hat_kind = if z.leader { 2 } else { p.awake as u8 };
            if n.hat_kind != hat_kind {
                n.hat_kind = hat_kind;
                ctx.set_mesh3d(n.hat, Some(self.hat_meshes[hat_kind as usize]), None);
            }
            // In the other looks the party hat comes with the wake (it pops
            // on); the band leader always wears his cap.
            let hat_on = creature == Creature::Zombies
                && (zlook == 0 || z.leader || p.awake)
                && !(z.state == State::Asking && z.want == Some(Want::Catch));
            if n.hat_on != hat_on {
                n.hat_on = hat_on;
                ctx.set_visible(n.hat, hat_on);
            }
            // The instrument: the band leader's own; the fiesta's musicians
            // theirs (wake.rs `instrument`), its mesh swapped as needed.
            let inst = if z.leader && z.awake && z.state != State::Woken {
                Some((0usize, 1.0f32))
            } else if creature.fiesta() && matches!(z.state, State::Dancing | State::Cheering) {
                crate::wake::instrument(z)
            } else {
                None
            };
            let key = inst.map_or(-1, |(k, s)| (k as i32) * 1000 + (s * 100.0) as i32);
            if n.inst != key {
                n.inst = key;
                if let Some((k, s)) = inst {
                    if let Some(&(mesh, mat, tf)) = self.instruments.get(k) {
                        ctx.set_mesh3d(n.tuba, Some(mesh), Some(mat));
                        ctx.set_transform3d(
                            n.tuba,
                            Tf3 {
                                scale: tf.scale * s,
                                ..tf
                            },
                        );
                    }
                }
            }
            let tuba = inst.is_some();
            if n.tuba_on != tuba {
                n.tuba_on = tuba;
                ctx.set_visible(n.tuba, tuba);
            }
            ctx.set_transform3d(n.root, p.root);
            ctx.set_transform3d(n.body, p.body);
            for k in 0..2 {
                ctx.set_transform3d(n.upper[k], p.upper[k]);
                ctx.set_transform3d(n.fore[k], p.fore[k]);
                ctx.set_transform3d(n.legs[k], p.legs[k]);
            }
            ctx.set_transform3d(n.hat, p.hat);
            self.heads[i] = zombie::head_world(&p);
            self.hands[i] = [
                zombie::hand_world(&p, crate::gesture::Side::Left),
                zombie::hand_world(&p, crate::gesture::Side::Right),
            ];
            shadows.push(Tf3 {
                pos: p.root.pos + Vec3::Y * 0.015,
                rot: Quat::IDENTITY,
                scale: Vec3::new(0.9, 1.0, 0.75) * p.root.scale.x,
            });
        }
        ctx.set_instances3d(self.shadows, 0, &shadows);
        self.place_moji(ctx, party, &bigs, time, cam.pos);

        // A warm light over each asking zombie, a little towards its
        // player: the one to look at stands out of the dark.
        for lane in 0..MAX_LANES {
            let asking = party.asked(lane).map(|(i, _)| party.zombies[i].pos);
            let at = asking
                .filter(|_| !probe(4))
                .map(|p| p + Vec3::new(0.0, 2.6, 1.2));
            if self.tier.real_lights {
                match at {
                    Some(p) => {
                        ctx.set_visible(self.focus[lane], true);
                        ctx.set_transform3d(self.focus[lane], Tf3::at_v(p));
                    }
                    None => ctx.set_visible(self.focus[lane], false),
                }
            } else {
                self.focus_at[lane] = at;
            }
        }
        self.send_glows(ctx, party, spot);

        // The guides: a spark where the hand should go, or chevrons.
        for lane in 0..MAX_LANES {
            if !matches!(guides[lane], Some(Guide::Lantern { .. })) {
                ctx.set_transform3d(self.beams[lane], hide());
                ctx.set_transform3d(self.discs[lane], hide());
            }
            match guides[lane] {
                Some(Guide::Spark { at, slot, big }) => {
                    let pulse = if big {
                        0.55 + 0.12 * (time * 5.0).sin()
                    } else {
                        0.38
                    };
                    ctx.set_transform3d(self.guides[lane], Tf3::at_v(at).scaled(pulse));
                    ctx.set_params(
                        self.guide_mats[lane],
                        0,
                        &[
                            p4(
                                player(slot).lerp(Vec3::ONE, 0.25),
                                if big { 2.4 } else { 1.6 },
                            ),
                            [0.6, 5.0, 0.0, 0.0],
                        ],
                    );
                    ctx.set_transform3d(self.chevrons[lane], hide());
                }
                Some(Guide::Lantern { from, to, slot }) => {
                    ctx.set_transform3d(self.guides[lane], hide());
                    ctx.set_transform3d(self.chevrons[lane], hide());
                    let d = (to - from).with_y(0.0);
                    let len = d.length().max(0.1);
                    let yaw = d.x.atan2(d.z);
                    let mid = (from + to) * 0.5;
                    let col = player(slot).lerp(Vec3::ONE, 0.2);
                    ctx.set_transform3d(
                        self.beams[lane],
                        Tf3 {
                            pos: mid.with_y(0.025),
                            rot: Quat::from_rotation_y(yaw),
                            scale: Vec3::new(0.75, 1.0, len),
                        },
                    );
                    ctx.set_params(
                        self.beam_mats[lane],
                        0,
                        &[p4(col, 3.2), [0.0, 1.0, 0.0, 0.0]],
                    );
                    ctx.set_transform3d(
                        self.discs[lane],
                        Tf3 {
                            pos: to.with_y(0.03),
                            rot: Quat::IDENTITY,
                            scale: Vec3::new(1.5, 1.0, 1.5),
                        },
                    );
                    ctx.set_params(
                        self.disc_mats[lane],
                        0,
                        &[p4(col, 1.7), [1.0, 0.0, 0.0, 0.0]],
                    );
                }
                Some(Guide::Chevrons { at, side, slot }) => {
                    ctx.set_transform3d(self.guides[lane], hide());
                    ctx.set_transform3d(
                        self.chevrons[lane],
                        Tf3 {
                            pos: at + Vec3::Y * 0.02,
                            rot: Quat::IDENTITY,
                            scale: Vec3::new(2.4, 1.0, 0.9),
                        },
                    );
                    ctx.set_params(
                        self.chevron_mats[lane],
                        0,
                        &[
                            p4(player(slot).lerp(Vec3::ONE, 0.2), 1.6),
                            [-side, 0.0, 0.0, 0.0],
                        ],
                    );
                }
                None => {
                    ctx.set_transform3d(self.guides[lane], hide());
                    ctx.set_transform3d(self.chevrons[lane], hide());
                }
            }
        }
        self.set_pieces(ctx, party, finale, cam, spot, dt, time);
        // The bulbs right by the camera (the parade passes under the
        // kiosk's strings) are left out: never a big blur across the view.
        let mut hidden = Vec::new();
        for (n, pts) in &self.bulb_nodes {
            for p in pts {
                hidden.push(p.distance(cam.pos) < 4.0 && finale > 0.0);
            }
            let _ = n;
        }
        if hidden != self.bulbs_hidden {
            let mut k = 0;
            for (n, pts) in &self.bulb_nodes {
                let tfs: Vec<Tf3> = pts
                    .iter()
                    .map(|&p| {
                        let h = hidden[k];
                        k += 1;
                        if h { hide() } else { Tf3::at_v(p) }
                    })
                    .collect();
                ctx.set_instances3d(*n, 0, &tfs);
            }
            self.bulbs_hidden = hidden;
        }
        // And the props, lamps and their halos (and the candles, below).
        let hidden: Vec<bool> = self
            .near
            .iter()
            .map(|n| cam.pos.clamp(n.lo, n.hi).distance(cam.pos) < n.reach)
            .collect();
        if hidden != self.near_hidden {
            for (n, (&h, &was)) in self
                .near
                .iter()
                .zip(hidden.iter().zip(self.near_hidden.iter()))
            {
                if h != was {
                    let tf = if h { hide() } else { n.show };
                    match n.index {
                        Some(k) => ctx.set_instances3d(n.node, k, &[tf]),
                        None => ctx.set_transform3d(n.node, tf),
                    }
                }
            }
            self.near_hidden = hidden;
            self.set.candles_lit = [usize::MAX; 3];
        }

        // Confetti's light: the night's, warmed by the party and the flash.
        let m = mood(self.mood);
        let light = m.ambient * (0.35 + 0.4 * self.mood) + self.flash * 6.0 + Vec3::splat(0.08);
        for &c in &self.confetti_mats {
            ctx.set_params(c, 2, &[p4(light, 1.0)]);
        }
    }
}

impl World {
    /// The mojigangas: each Big Sleeper's giant puppet where its figure
    /// would be. Asleep it slumps forward, its arms hanging, nodding; carried
    /// along it bobs; awake it stands tall and sways, its arms swinging
    /// loosely.
    fn place_moji(
        &mut self,
        ctx: &mut Ctx,
        party: &Party,
        bigs: &[(usize, Tf3)],
        time: f32,
        eye: Vec3,
    ) {
        // (Each spot's giant in turn a catrina, a catrín: the pool's first
        // half catrinas, its second catrines.)
        let mut slot: [Option<usize>; MOJI] = [None; MOJI];
        for (b, &(i, _)) in bigs.iter().enumerate() {
            let half = if party.zombies[i].spot % 2 == 1 {
                MOJI / 2..MOJI
            } else {
                0..MOJI / 2
            };
            if let Some(k) = half
                .clone()
                .find(|&k| slot[k].is_none())
                .or_else(|| (0..MOJI).find(|&k| slot[k].is_none()))
            {
                slot[k] = Some(b);
            }
        }
        for (k, nodes) in self.moji.iter().enumerate() {
            let Some(&(i, root)) = slot[k].and_then(|b| bigs.get(b)) else {
                ctx.set_transform3d(nodes[0], hide());
                continue;
            };
            // (Never a giant hat across the view: one the camera passes
            // close to, as the band walks with it, is left out.)
            let (lo, hi) = (
                root.pos.with_y(0.0) - Vec3::new(0.8, 0.0, 0.8),
                root.pos.with_y(0.0) + Vec3::new(0.8, crate::fiesta::MOJIGANGA_H + 0.2, 0.8),
            );
            if eye.clamp(lo, hi).distance(eye) < NEAR_CULL - 0.8 {
                ctx.set_transform3d(nodes[0], hide());
                continue;
            }
            let z = &party.zombies[i];
            let ph = i as f32 * 1.7;
            let moving = z.pos.with_y(0.0).distance(z.to.with_y(0.0)) > 0.25;
            let (tilt, roll, swing, out) = if z.awake {
                (
                    0.0,
                    (time * 2.2 + ph).sin() * 0.06,
                    (time * 2.2 + ph).sin() * 0.45,
                    0.16 + 0.06 * (time * 4.4 + ph).sin(),
                )
            } else {
                (
                    0.2 + 0.04 * (time * 0.8 + ph).sin(),
                    0.0,
                    (time * 1.1 + ph).sin() * 0.06,
                    0.05,
                )
            };
            let bob = if moving || z.awake {
                0.05 * (time * 4.6 + ph).sin().abs()
            } else {
                0.0
            };
            let rot = root.rot * Quat::from_rotation_x(tilt) * Quat::from_rotation_z(roll);
            ctx.set_transform3d(
                nodes[0],
                Tf3 {
                    pos: root.pos.with_y(0.0) + Vec3::Y * bob,
                    rot,
                    scale: Vec3::ONE,
                },
            );
            let sh = crate::fiesta::MOJIGANGA_SHOULDER;
            for (a, s) in [(1usize, -1.0f32), (2, 1.0)] {
                let at = Vec3::new(sh.x * s, sh.y, sh.z);
                let r = Quat::from_rotation_x(swing * s) * Quat::from_rotation_z(out * s);
                ctx.set_transform3d(
                    nodes[a],
                    Tf3 {
                        pos: at,
                        rot: r,
                        scale: Vec3::ONE,
                    },
                );
            }
        }
    }

    /// The creature's set pieces this frame.
    #[allow(clippy::too_many_arguments)]
    fn set_pieces(
        &mut self,
        ctx: &mut Ctx,
        party: &Party,
        finale: f32,
        cam: &Camera3,
        spot: usize,
        dt: f32,
        time: f32,
    ) {
        let spot = spot.min(2);
        // The ofrendas' candles: as many lit at each spot as its share,
        // one by one (a little pop of petals at each newly lit); the
        // procession's candles in its walkers' hands.
        if let Some(node) = self.set.candles {
            let mut changed = false;
            let mut pop = None;
            for k in 0..3 {
                let want = party.candles[k].max(if self.lit[k] > 0.99 { 1.0 } else { 0.0 });
                self.set.candle_ease[k] +=
                    (want - self.set.candle_ease[k]) * (1.0 - (-dt / 1.2).exp());
                let n = (self.set.candle_ease[k] * self.set.candle_spots[k].len() as f32 + 0.02)
                    as usize;
                if n != self.set.candles_lit[k] {
                    if self.set.candles_lit[k] != usize::MAX
                        && n > self.set.candles_lit[k]
                        && k == spot
                    {
                        pop = self.set.candle_spots[k].get(n - 1).copied();
                    }
                    self.set.candles_lit[k] = n;
                    changed = true;
                }
            }
            if changed {
                // (Not on a piece hidden by the parade's camera.)
                let gone = |p: Vec3| {
                    self.near.iter().zip(&self.near_hidden).any(|(n, &h)| {
                        h && p.cmpge(n.lo - Vec3::splat(0.3)).all()
                            && p.cmple(n.hi + Vec3::splat(0.3)).all()
                    })
                };
                let mut tfs = Vec::with_capacity(self.set.candles_base);
                for k in 0..3 {
                    for (i, &p) in self.set.candle_spots[k].iter().enumerate() {
                        let jar = p.y < 0.4;
                        tfs.push(if i < self.set.candles_lit[k] && !gone(p) {
                            Tf3::at_v(p).scaled(if jar { 0.46 } else { 0.52 })
                        } else {
                            hide()
                        });
                    }
                }
                ctx.set_instances3d(node, 0, &tfs);
            }
            if let Some(p) = pop {
                if time > 1.0 {
                    let m = self.confetti_mats[self.next_confetti];
                    self.next_confetti = (self.next_confetti + 1) % CONFETTI;
                    ctx.set_params(m, 3, &[[1.0, 0.0, 0.0, 0.0]]);
                    ctx.set_params(
                        m,
                        0,
                        &[[time.max(0.001), p.x, p.y, p.z], [1.6, 2.2, 0.05, 0.0]],
                    );
                }
            }
            let hands: Vec<Tf3> = party
                .zombies
                .iter()
                .enumerate()
                .map(|(i, z)| {
                    if finale > 0.0 && z.shown() && z.walking && z.awake && !z.leader {
                        Tf3::at_v(self.hands[i][0] + Vec3::Y * 0.1).scaled(0.22)
                    } else {
                        hide()
                    }
                })
                .collect();
            ctx.set_instances3d(node, self.set.candles_base, &hands);
        }

        // The tomb: the lids open as each spot wakes (the chests first, the
        // sarcophagi when everyone's awake), a burst of linen and gold.
        for i in 0..self.set.lids.len() {
            let (s, l, n, sent) = self.set.lids[i];
            let lit = self.lit[s];
            let open = if l.case {
                crate::art::smooth(0.9, 1.0, lit)
            } else {
                crate::art::smooth(0.3, 0.6, lit)
            };
            if (open - sent).abs() > 0.002 {
                if sent < 0.05 && open >= 0.05 && sent >= 0.0 && s == spot {
                    let at = l.hinge + l.face * 0.6 + Vec3::Y * if l.case { 1.2 } else { 0.4 };
                    self.confetti(ctx, at, l.case);
                }
                ctx.set_transform3d(n, lid_tf(&l, open));
                self.set.lids[i].3 = open;
            }
        }
        // The great door opens in the finale: slowly (about four seconds,
        // eased in and out) on the gold light beyond, with a burst of
        // linen and gold as it parts. (Closed again for a new round.)
        if !self.set.door.is_empty() {
            let before = self.set.door_open;
            let now = if finale > 0.0 {
                (before + dt / 4.0).min(1.0)
            } else {
                0.0
            };
            if now != before {
                self.set.door_open = now;
                let k = crate::art::smooth(0.0, 1.0, now);
                for &(side, n) in &self.set.door {
                    ctx.set_transform3d(n, door_tf(side, k));
                }
                if let Some(g) = self.set.door_glow {
                    ctx.set_visible(g, now > 0.0);
                }
                if before < 0.05 && now >= 0.05 {
                    let at = Vec3::new(0.0, 3.0, crate::scenes::DOOR_Z + 2.0);
                    self.confetti(ctx, at, true);
                }
            }
        }
        // The glyph tiles at this spot: each lane's own stele (alone, both
        // show its sequence): first the poses light one by one, then the
        // one to strike now pulses, the done ones glow in the player's
        // colour; at a spot all awake, all glow gold.
        if !self.set.tiles.is_empty() {
            if self.set.tiles_at != spot {
                self.set.tiles_at = spot;
                for &(side, k, n, ..) in &self.set.tiles {
                    let (at, face) = crate::scenes::tile(spot, side, k);
                    let rot = Quat::from_mat3(&Mat3::from_cols(Vec3::Y.cross(face), Vec3::Y, face));
                    ctx.set_transform3d(
                        n,
                        Tf3 {
                            pos: at,
                            rot,
                            scale: Vec3::splat(crate::scenes::TILE),
                        },
                    );
                }
            }
            let lanes = party.lanes.len();
            for i in 0..self.set.tiles.len() {
                let (side, k, _, mat, bright) = self.set.tiles[i];
                let lane = if lanes > 1 && side > 0.0 { 1 } else { 0 };
                let slot = party.lanes.get(lane).map_or(0, |l| l.slot);
                let ask = party
                    .asked(lane)
                    .filter(|a| a.1 == Want::Wide)
                    .map(|(z, _)| &party.zombies[z]);
                let (state, want) = match ask {
                    Some(z) if z.t < 2.2 => {
                        (1.0, if (z.t / 0.7) as usize == k { 1.0 } else { 0.15 })
                    }
                    Some(z) => {
                        let (now, _) = Glyph::at(z.meter);
                        if k < now {
                            (2.0, 1.0)
                        } else if k == now {
                            (1.0, 1.0)
                        } else {
                            (0.0, 0.0)
                        }
                    }
                    None if self.lit[spot] > 0.99 => (1.0, 0.5),
                    None => (0.0, 0.0),
                };
                let b = bright + (want - bright) * (1.0 - (-dt / 0.15).exp());
                self.set.tiles[i].4 = b;
                let pose = if GLYPHS[k] == Glyph::Wide { 0.0 } else { 1.0 };
                ctx.set_params(mat, 0, &[[pose, state, b, 400.0], p4(player(slot), 1.0)]);
            }
        }

        // The ballroom's storm: now and then a soft flash of lightning in
        // the windows (never a strobe: one flash, a fainter flicker, a slow
        // fade), the ballroom lit cool a moment.
        if let Some(m) = self.set.windows {
            self.storm -= dt;
            self.bolt_t += dt;
            if self.storm <= 0.0 {
                self.storm = 8.0 + 5.0 * ((time * 12.9898).sin() * 43758.547).fract().abs();
                self.bolt_t = 0.0;
            }
            let t = self.bolt_t;
            let bolt = if t < 0.06 {
                t / 0.06
            } else if t < 0.16 {
                1.0 - (t - 0.06) * 6.0
            } else if t < 0.24 {
                0.4 + (t - 0.16) * 3.5
            } else {
                0.68 * (-(t - 0.24) * 4.0).exp()
            };
            let bolt = bolt.clamp(0.0, 1.0);
            if (bolt - self.bolt).abs() > 0.004 || bolt > 0.0 {
                self.bolt = bolt;
                ctx.set_params(m, 0, &[p4(lin(0.75, 0.85, 1.0), 1.4 + 9.0 * bolt)]);
                self.set_mood(ctx, self.mood, 0.0);
            }
        }

        // The bats: swooping round each lane's player while a clap is asked
        // (a figure of eight, dipping now and then); clapped, they burst
        // (lib.rs); in the finale they circle high over the waltz.
        if !self.set.bats.is_empty() {
            let mut out = [false; MAX_LANES];
            for l in 0..party.lanes.len().min(MAX_LANES) {
                out[l] = party.asked(l).is_some_and(|a| a.1 == Want::Clap);
            }
            let finale_on = finale > 0.0;
            for b in 0..self.set.bats.len() {
                let (lane, root, wings, _) = self.set.bats[b];
                let k = (b % 3) as f32;
                let at = if out[lane] && lane < party.lanes.len() {
                    let (zi, _) = party.asked(lane).unwrap_or((0, Want::Clap));
                    let c = (party.player_pos(lane) + party.zombies[zi].pos) * 0.5 + Vec3::Y * 2.0;
                    let a = time * 1.9 + k * 2.1;
                    let dip = (time * 0.8 + k).sin().max(0.0).powi(3) * 0.7;
                    Some(c + Vec3::new(a.cos() * 1.3, 0.3 * (a * 2.0).sin() - dip, a.sin() * 0.7))
                } else if finale_on && party.creature == Creature::Monsters && party.is_fiesta() {
                    // (The promenade: high over the dance floor, under the ceiling.)
                    let a = time * 0.6 + b as f32 * 1.05;
                    let c = party.fiesta.parade.centre;
                    Some(c + Vec3::new(a.cos() * 3.2, 8.2 + 0.4 * (a * 3.0).sin(), a.sin() * 3.2))
                } else if finale_on && party.creature == Creature::Monsters {
                    let a = time * 0.7 + b as f32 * 1.05;
                    Some(town::spot(spot).at(
                        a.cos() * 4.5,
                        4.6 + 0.4 * (a * 3.0).sin(),
                        7.0 + a.sin() * 2.5,
                    ))
                } else {
                    None
                };
                // (Never a bat across the lens.)
                let at = at.filter(|p| p.distance(cam.pos) > NEAR_CULL + 0.5);
                match at {
                    Some(p) => {
                        let to = (cam.pos - p).with_y(0.0).normalize_or(Vec3::Z);
                        let rot = Quat::from_rotation_y(to.x.atan2(to.z));
                        ctx.set_transform3d(
                            root,
                            Tf3 {
                                pos: p,
                                rot,
                                scale: Vec3::splat(1.5),
                            },
                        );
                        let flap = 0.75 * (time * 15.0 + k * 1.3).sin();
                        ctx.set_transform3d(
                            wings[0],
                            Tf3 {
                                pos: Vec3::ZERO,
                                rot: Quat::from_rotation_z(flap),
                                scale: Vec3::ONE,
                            },
                        );
                        ctx.set_transform3d(
                            wings[1],
                            Tf3 {
                                pos: Vec3::ZERO,
                                rot: Quat::from_rotation_z(-flap),
                                scale: Vec3::ONE,
                            },
                        );
                        self.set.bats[b].3 = p;
                    }
                    None => ctx.set_transform3d(root, hide()),
                }
            }
            self.set.bats_out = out;
        }

        // The zombies' popped hats: tossed from the asking zombie's head in
        // an arc to just in front of its player's hands, then bobbing
        // there, turning, till caught.
        for lane in 0..self.set.hats.len() {
            let n = self.set.hats[lane];
            let ask = party.asked(lane).filter(|a| a.1 == Want::Catch);
            match ask {
                Some((zi, _)) => {
                    let z = &party.zombies[zi];
                    if self.set.hat_of[lane] != Some(zi) {
                        self.set.hat_of[lane] = Some(zi);
                        if Creature::now() == Creature::Zombies {
                            ctx.set_mesh3d(n, Some(self.hat_meshes[1]), Some(self.zombies[zi].mat));
                        }
                    }
                    let from = self.heads[zi] + Vec3::Y * 0.25;
                    let player = party.player_pos(lane);
                    let to = player
                        + (z.pos - player).with_y(0.0).normalize_or(-Vec3::Z) * 0.55
                        + Vec3::Y * 1.2;
                    let k = (z.t / HAT_FLIGHT).clamp(0.0, 1.0);
                    let e = k * k * (3.0 - 2.0 * k);
                    let p = from.lerp(to, e)
                        + Vec3::Y * (1.1 * 4.0 * e * (1.0 - e))
                        + Vec3::Y * (0.06 * (time * 2.6).sin() * k);
                    let rot = Quat::from_rotation_y(time * (1.5 + 6.0 * (1.0 - k)))
                        * Quat::from_rotation_z(0.25 * (time * 1.7).sin());
                    ctx.set_transform3d(
                        n,
                        Tf3 {
                            pos: p,
                            rot,
                            scale: Vec3::splat(2.1),
                        },
                    );
                    self.hat_at[lane] = Some(p);
                }
                None => {
                    if self.hat_at[lane].is_some() {
                        ctx.set_transform3d(n, hide());
                    }
                    self.hat_at[lane] = None;
                    self.set.hat_of[lane] = None;
                }
            }
        }
    }
}

/// A lid's transform, `open` 0..1: a sarcophagus' swings out on its
/// outer edge; a chest's lifts at the back.
fn lid_tf(l: &crate::scenes::Lid, open: f32) -> Tf3 {
    let base = Quat::from_mat3(&Mat3::from_cols(Vec3::Y.cross(l.face), Vec3::Y, l.face));
    let r = if l.case {
        Quat::from_rotation_y(l.side * 1.75 * open)
    } else {
        Quat::from_rotation_x(-1.9 * open)
    };
    Tf3 {
        pos: l.hinge,
        rot: base * r,
        scale: Vec3::ONE,
    }
}

/// A leaf of the great door, `open` 0..1: it swings into the hall on its
/// hinge at the frame's outer edge (100 degrees at most).
fn door_tf(side: f32, open: f32) -> Tf3 {
    Tf3 {
        pos: crate::scenes::door_hinge(side),
        rot: Quat::from_rotation_y(side * 1.75 * open),
        scale: Vec3::ONE,
    }
}

/// A bat's wing (the props shader cuts the bat's shape: uv1.x 3), from
/// its body out to side `s`, front on.
fn bat_wing(s: f32) -> Mesh3 {
    let mut m = crate::art::Mb::new();
    let col = [
        lin(0.12, 0.05, 0.16).x,
        lin(0.12, 0.05, 0.16).y,
        lin(0.12, 0.05, 0.16).z,
        crate::art::class::CLOTH,
    ];
    let (u0, u1) = if s < 0.0 { (0.0, 0.5) } else { (0.5, 1.0) };
    let (x0, x1) = if s < 0.0 { (-0.34, 0.0) } else { (0.0, 0.34) };
    let (y0, y1) = (-0.17, 0.17);
    let mark = Vec2::new(3.0, 0.0);
    let i = [
        m.v(
            Vec3::new(x0, y1, 0.0),
            Vec3::Z,
            Vec2::new(u0, 0.0),
            mark,
            col,
        ),
        m.v(
            Vec3::new(x1, y1, 0.0),
            Vec3::Z,
            Vec2::new(u1, 0.0),
            mark,
            col,
        ),
        m.v(
            Vec3::new(x1, y0, 0.0),
            Vec3::Z,
            Vec2::new(u1, 1.0),
            mark,
            col,
        ),
        m.v(
            Vec3::new(x0, y0, 0.0),
            Vec3::Z,
            Vec2::new(u0, 1.0),
            mark,
            col,
        ),
    ];
    m.tri_out(i[0], i[1], i[2]);
    m.tri_out(i[0], i[2], i[3]);
    m.m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lids_open_outwards_and_up() {
        for spot in 0..3 {
            for l in crate::scenes::lids(spot) {
                let shut = lid_tf(&l, 0.0);
                let open = lid_tf(&l, 1.0);
                if l.case {
                    // The lid's free edge comes forward, away from the aisle.
                    let edge = |t: Tf3| t.pos + t.rot * Vec3::new(-l.side, 1.0, 0.0);
                    assert!((edge(open) - l.hinge).dot(l.face) > 0.3, "{l:?}");
                } else {
                    let front = |t: Tf3| t.pos + t.rot * Vec3::new(0.0, 0.0, 0.6);
                    assert!(front(open).y > front(shut).y + 0.4, "{l:?}");
                }
            }
        }
    }

    #[test]
    fn the_mood_lifts_the_fog_and_warms_the_night() {
        let (a, b) = (mood(0.0), mood(1.0));
        assert!(b.fog_density < a.fog_density * 0.6);
        assert!(b.mist < a.mist && b.saturation > a.saturation);
        assert!(b.fog.x > a.fog.x && b.ambient.x > a.ambient.x);
    }

    #[test]
    fn every_zombie_dresses_in_colours() {
        for look in [0u32, 1, 77, 1234, 0xdead_beef, u32::MAX] {
            let o = outfit(look, false);
            for c in o {
                assert!(
                    c.max_element() > 0.03 && c.max_element() <= 1.0,
                    "{look}: {c:?}"
                );
            }
        }
        // The band leader in red.
        let l = outfit(5, true);
        assert!(l[1].x > 0.4 && l[1].y < 0.05);
    }

    #[test]
    fn a_glow_packs_as_the_shader_reads_it() {
        let g = Glow::new(
            lin(1.0, 0.74, 0.44),
            150_000.0,
            16.0,
            Vec3::new(-6.5, 3.45, -21.0),
        );
        let q = g.pack();
        // shaders.rs zp_lights: the range and height from y, the colour from w.
        let range = (q[1] * 0.001).round();
        assert_eq!(range, 16.0);
        assert!((q[1] - range * 1000.0 - 3.45).abs() < 0.01);
        let b = (q[3] / 65536.0).floor();
        let gr = ((q[3] - b * 65536.0) / 256.0).floor();
        let r = q[3] - b * 65536.0 - gr * 256.0;
        // Bevy's radiance: lm / 4 pi x exposure (ev 9.7 - 1.45).
        let want = 150_000.0 / (4.0 * std::f32::consts::PI) * 2f32.powf(-8.25) / 1.2;
        assert!((r * 64.0 / 255.0 - want).abs() < 0.2, "{r} {want}");
        assert!(gr < r && b < gr && b > 0.0);
        assert_eq!(Glow { on: false, ..g }.pack(), [0.0; 4]);
        // The strongest first; out of reach, none.
        let near = Glow::new(Vec3::ONE, 1000.0, 10.0, Vec3::ZERO);
        let far = Glow::new(Vec3::ONE, 1000.0, 10.0, Vec3::new(6.0, 0.0, 0.0));
        let s = strongest(&[far, near], Vec3::new(1.0, 0.0, 0.0), 3);
        assert_eq!(s[0], near.pack());
        assert_eq!(s[1], far.pack());
        assert_eq!(s[2], [0.0; 4]);
        assert_eq!(
            strongest(&[far], Vec3::new(-20.0, 0.0, 0.0), 1),
            vec![[0.0; 4]]
        );
    }
}

/// The tomb's torches' flames by spot (the fiesta's candles role: each
/// spot's torches flare as it wakes), nearest first.
fn tomb_torches() -> [Vec<Vec3>; 3] {
    std::array::from_fn(|k| {
        let o = town::spot(k).origin;
        let mut v: Vec<Vec3> = town::lamps()
            .into_iter()
            .filter(|p| (p.z - o.z).abs() < 15.0)
            .map(|p| p + Vec3::Y * 2.12)
            .collect();
        v.sort_by(|a, b| a.distance(o).total_cmp(&b.distance(o)));
        v
    })
}
