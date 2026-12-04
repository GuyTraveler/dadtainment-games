#![allow(dead_code)]
//! The bots: low, heavy arena machines, each built round its weapon.
//! Local frame: forward +Z, up +Y, ground at y = 0. Roughly 1 m long.

use crate::geo::*;
use dadtainment_sdk::Vec2;
use dadtainment_sdk::scene3d::{Quat, Vec3};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Drum,
    Flipper,
    Crusher,
    Hammer,
    Shell,
    Lifter,
    Plow,
    Disc,
}

impl Kind {
    pub fn spinner(self) -> bool {
        matches!(self, Kind::Drum | Kind::Shell | Kind::Disc)
    }
}

/// How a bot is finished.
#[derive(Clone, Copy)]
pub struct Look {
    /// Main armour.
    pub armour: M,
    /// Second armour (top plates, side pods).
    pub plate: M,
    /// Frame, uprights, weapon mounts.
    pub frame: M,
    /// Weapon steel.
    pub weapon: M,
    /// The team colour as paint (stripes).
    pub accent: M,
    /// The team colour as light (LED strips).
    pub led: M,
}

const V: fn(f32, f32, f32) -> Vec3 = Vec3::new;
const P: fn(f32, f32) -> Vec2 = Vec2::new;

fn rubber() -> M {
    m(RUBBER, srgb(0.09, 0.09, 0.095))
}
fn hub() -> M {
    m(STEEL, srgb(0.42, 0.43, 0.45))
}
fn dark_steel() -> M {
    m(STEEL, srgb(0.26, 0.27, 0.29))
}

pub fn wheel(g: &mut G, c: Vec3, r: f32, w: f32, lugs: bool) {
    g.at(c, Quat::IDENTITY, |g| {
        g.cyl_x(r, w, 20, r * 0.18, rubber(), rubber());
        if lugs {
            for i in 0..12 {
                let a = i as f32 / 12.0 * std::f32::consts::TAU;
                let rot = Quat::from_rotation_x(a);
                g.cbox_r(
                    rot * V(0.0, r, 0.0),
                    rot,
                    V(w * 0.95, 0.03, 0.045),
                    0.008,
                    rubber(),
                );
            }
        }
        let side = if c.x >= 0.0 { 1.0 } else { -1.0 };
        g.at(V(side * w * 0.5, 0.0, 0.0), Quat::IDENTITY, |g| {
            g.cyl_x(r * 0.55, 0.03, 14, 0.008, hub(), hub());
            for i in 0..5 {
                let a = i as f32 / 5.0 * std::f32::consts::TAU;
                g.bolt(
                    V(side * 0.015, a.cos() * r * 0.35, a.sin() * r * 0.35),
                    V(side, 0.0, 0.0),
                    0.012,
                    dark_steel(),
                );
            }
        });
    });
}

/// Rows of bolts along a top plate's long edges.
fn plate_bolts(g: &mut G, y: f32, x: f32, z0: f32, z1: f32, n: usize) {
    for sx in [-1.0f32, 1.0] {
        g.bolt_row(
            V(sx * x, y, z0),
            V(sx * x, y, z1),
            n,
            Vec3::Y,
            0.014,
            dark_steel(),
        );
    }
}

fn led_strip(g: &mut G, look: &Look, c: Vec3, size: Vec3) {
    g.cbox(c, size, 0.004, look.led);
}

pub fn build(kind: Kind, look: &Look, pose: f32) -> G {
    let mut g = G::new();
    match kind {
        Kind::Drum => drum(&mut g, look),
        Kind::Flipper => flipper(&mut g, look, pose),
        Kind::Crusher => crusher(&mut g, look, pose),
        Kind::Hammer => hammer(&mut g, look, pose),
        Kind::Shell => shell(&mut g, look),
        Kind::Lifter => lifter(&mut g, look, pose),
        Kind::Plow => plow(&mut g, look),
        Kind::Disc => disc(&mut g, look),
    }
    g
}

/// Where the drum's axle is, in the drum bot's frame.
pub const DRUM_AXLE: Vec3 = Vec3::new(0.0, 0.16, 0.6);
/// The flipper's lid hinge.
pub const LID_HINGE: Vec3 = Vec3::new(0.0, 0.29, -0.2);
/// The hammer's arm pivot.
pub const ARM_PIVOT: Vec3 = Vec3::new(0.0, 0.46, -0.34);
/// The hammer arm's length to the middle of its head.
pub const ARM_LEN: f32 = 1.30;
/// The grabber's fork pivot, the rammer's plough mount.
pub const FORK_PIVOT: Vec3 = Vec3::new(0.0, 0.2, -0.1);
pub const PLOUGH_AT: Vec3 = Vec3::new(0.0, 0.0, 0.3);
/// The lid's rest angle (lying on the wedge); less lifts it.
pub fn lid_rest() -> f32 {
    (0.25f32).atan2(0.66)
}
/// The hammer arm's angle on the floor in front (more negative lifts it):
/// a long, flat arc that comes down just over the chassis's top plate and
/// lands its head on the floor clear of the nose (`the_hammer_never_cuts_through_its_own_chassis`).
pub const ARM_DOWN: f32 = 0.2242;

/// The paints a machine can wear (a clap changes it on the pick screen).
/// Never the players' red or blue: those are the team panels and lights.
pub const PAINTS: [(&str, [f32; 3]); 5] = [
    ("Gunmetal", [0.2, 0.21, 0.22]),
    ("Olive drab", [0.27, 0.29, 0.2]),
    ("Desert sand", [0.52, 0.47, 0.36]),
    ("Slate", [0.3, 0.33, 0.36]),
    ("Primer", [0.42, 0.42, 0.4]),
];

/// A machine's finish: its paint on the armour, bare steel elsewhere, and
/// the team's colour on one big panel (the lid, the top plate), its
/// stripes and its LED bar, so two players never look alike.
pub fn finish(paint: usize, team: [f32; 3]) -> Look {
    let p = PAINTS[paint % PAINTS.len()].1;
    let steel = m(STEEL, srgb(0.55, 0.55, 0.57));
    let k = |v: f32| (v * 0.75 + 0.35 * 0.25) * 0.85;
    // The panel: the team colour, muted toward the paint.
    let pn = |i: usize| (team[i] * 0.62 + p[i] * 0.38) * 0.8;
    Look {
        armour: m(PAINT, srgb(p[0], p[1], p[2])),
        plate: m(PAINT, srgb(pn(0), pn(1), pn(2))),
        frame: steel,
        weapon: m(STEEL, srgb(0.42, 0.42, 0.44)),
        accent: m(ACCENT, srgb(k(team[0]), k(team[1]), k(team[2]))),
        led: m(LED, srgb(team[0], team[1], team[2])),
    }
}

/// A wheel's place on a machine: centre, radius, width, lugged tread.
#[derive(Clone, Copy, Debug)]
pub struct WheelAt {
    pub c: Vec3,
    pub r: f32,
    pub w: f32,
    pub lugs: bool,
}

/// A wheel built round its own axle (local X; its hub on the +X side for
/// `right`), to turn as a node.
pub fn wheel_mesh(r: f32, w: f32, lugs: bool, right: bool) -> G {
    let mut g = G::new();
    let side = if right { 1e-3 } else { -1e-3 };
    wheel(&mut g, V(side, 0.0, 0.0), r, w, lugs);
    g
}

/// A machine split for animation: the body; the weapon built round its
/// pivot (spin a drum about local X, swing a lid, arm or forks about local
/// X, push a plough along local Z); a unit-length ram along +X for the
/// flipper (stretch it in x); the top panel a hard hit knocks off (centred,
/// with where it sits); the wheels (turned as nodes).
pub struct Parts {
    pub body: G,
    pub weapon: G,
    pub weapon_at: Vec3,
    pub ram: Option<G>,
    pub panel: G,
    pub panel_at: Vec3,
    pub wheels: Vec<WheelAt>,
}

pub fn parts(kind: Kind, k: &Look) -> Parts {
    match kind {
        Kind::Flipper => flipper_parts(k),
        Kind::Hammer => hammer_parts(k),
        Kind::Plow => plow_parts(k),
        Kind::Lifter => lifter_parts(k),
        _ => drum_parts(k),
    }
}

fn drum_parts(k: &Look) -> Parts {
    let mut body = G::new();
    let g = &mut body;
    let prof = [
        P(-0.48, 0.035),
        P(0.2, 0.035),
        P(0.24, 0.1),
        P(0.2, 0.25),
        P(-0.44, 0.25),
        P(-0.48, 0.2),
    ];
    g.prism(&prof, 0.6, 0.02, k.armour);
    let mut wheels = Vec::new();
    for sx in [-1.0f32, 1.0] {
        let up = [
            P(-0.1, 0.04),
            P(0.48, 0.06),
            P(0.5, 0.2),
            P(0.36, 0.3),
            P(-0.1, 0.3),
        ];
        g.at(V(sx * 0.35, 0.0, 0.15), Quat::IDENTITY, |g| {
            g.prism(&up, 0.07, 0.012, k.frame)
        });
        g.bolt_row(
            V(sx * 0.39, 0.12, 0.0),
            V(sx * 0.39, 0.12, 0.3),
            4,
            V(sx, 0.0, 0.0),
            0.016,
            dark_steel(),
        );
        g.bolt(
            V(sx * 0.39, 0.16, 0.52),
            V(sx, 0.0, 0.0),
            0.03,
            dark_steel(),
        );
        g.weld(V(sx * 0.3, 0.25, 0.05), V(sx * 0.3, 0.25, 0.22), 0.008);
        wheels.push(WheelAt {
            c: V(sx * 0.36, 0.11, -0.3),
            r: 0.11,
            w: 0.09,
            lugs: false,
        });
        g.cbox(
            V(sx * 0.315, 0.06, 0.0),
            V(0.01, 0.1, 0.25),
            0.003,
            k.accent,
        );
    }
    led_strip(g, k, V(0.0, 0.17, -0.485), V(0.4, 0.025, 0.01));
    let mut drum = G::new();
    drum.cyl_x(0.12, 0.6, 22, 0.015, k.weapon, k.weapon);
    for a in [0.4f32, 0.4 + std::f32::consts::PI] {
        let rot = Quat::from_rotation_x(a);
        drum.cbox_r(
            rot * V(0.0, 0.125, 0.0),
            rot,
            V(0.56, 0.05, 0.07),
            0.01,
            dark_steel(),
        );
    }
    let mut panel = G::new();
    panel.cbox(Vec3::ZERO, V(0.5, 0.02, 0.6), 0.008, k.plate);
    plate_bolts(&mut panel, 0.01, 0.23, -0.27, 0.27, 6);
    panel.cbox(V(-0.12, 0.012, 0.0), V(0.07, 0.006, 0.56), 0.002, k.accent);
    panel.cbox(V(0.12, 0.012, 0.0), V(0.07, 0.006, 0.56), 0.002, k.accent);
    Parts {
        body,
        weapon: drum,
        weapon_at: DRUM_AXLE,
        ram: None,
        panel,
        panel_at: V(0.0, 0.26, -0.13),
        wheels,
    }
}

fn flipper_parts(k: &Look) -> Parts {
    let mut body = G::new();
    let g = &mut body;
    let prof = [
        P(-0.5, 0.03),
        P(0.46, 0.02),
        P(0.5, 0.04),
        P(-0.18, 0.27),
        P(-0.5, 0.27),
    ];
    g.prism(&prof, 0.84, 0.02, k.armour);
    let mut wheels = Vec::new();
    for sx in [-1.0f32, 1.0] {
        wheels.push(WheelAt {
            c: V(sx * 0.45, 0.1, -0.3),
            r: 0.1,
            w: 0.06,
            lugs: false,
        });
        g.cbox(
            V(sx * 0.421, 0.17, -0.3),
            V(0.004, 0.06, 0.32),
            0.001,
            k.accent,
        );
    }
    led_strip(g, k, V(0.0, 0.2, -0.505), V(0.5, 0.025, 0.01));
    let mut lid = G::new();
    let l = &mut lid;
    l.cbox(V(0.0, -0.01, 0.38), V(0.8, 0.025, 0.78), 0.008, k.plate);
    l.cbox(V(0.0, 0.006, 0.38), V(0.12, 0.006, 0.72), 0.002, k.accent);
    l.cbox(V(0.0, -0.02, 0.78), V(0.82, 0.02, 0.05), 0.006, k.weapon);
    for sx in [-1.0f32, 1.0] {
        l.bolt_row(
            V(sx * 0.37, 0.004, 0.05),
            V(sx * 0.37, 0.004, 0.72),
            7,
            Vec3::Y,
            0.012,
            dark_steel(),
        );
    }
    let mut ram = G::new();
    ram.ram(Vec3::ZERO, Vec3::X, 0.035, k.frame);
    let mut panel = G::new();
    panel.cbox(Vec3::ZERO, V(0.7, 0.05, 0.26), 0.01, k.armour);
    for i in 0..5 {
        panel.cbox(
            V(-0.24 + i as f32 * 0.12, 0.028, 0.0),
            V(0.07, 0.008, 0.18),
            0.002,
            dark_steel(),
        );
    }
    Parts {
        body,
        weapon: lid,
        weapon_at: LID_HINGE,
        ram: Some(ram),
        panel,
        panel_at: V(0.0, 0.29, -0.36),
        wheels,
    }
}

fn hammer_parts(k: &Look) -> Parts {
    let mut body = G::new();
    let g = &mut body;
    let prof = [
        P(-0.5, 0.04),
        P(0.42, 0.03),
        P(0.5, 0.08),
        P(0.36, 0.24),
        P(-0.5, 0.24),
    ];
    g.prism(&prof, 0.8, 0.025, k.armour);
    g.cbox(V(0.34, 0.255, 0.1), V(0.05, 0.006, 0.5), 0.002, k.accent);
    g.cbox(V(-0.34, 0.255, 0.1), V(0.05, 0.006, 0.5), 0.002, k.accent);
    // A pivot tower at the back: a low block and two side cheeks carrying
    // the bearing as high as a low machine allows; side rams brace them.
    g.cbox(V(0.0, 0.33, -0.34), V(0.3, 0.16, 0.22), 0.02, k.frame);
    for sx in [-1.0f32, 1.0] {
        let cheek = [
            P(-0.47, 0.24),
            P(-0.2, 0.24),
            P(-0.27, 0.49),
            P(-0.41, 0.49),
        ];
        g.at(V(sx * 0.13, 0.0, 0.0), Quat::IDENTITY, |g| {
            g.prism(&cheek, 0.05, 0.01, k.frame)
        });
        g.bolt(
            V(sx * 0.16, ARM_PIVOT.y, ARM_PIVOT.z),
            V(sx, 0.0, 0.0),
            0.03,
            dark_steel(),
        );
        g.ram(
            V(sx * 0.2, 0.25, 0.02),
            V(sx * 0.2, 0.4, -0.3),
            0.035,
            k.frame,
        );
    }
    let mut wheels = Vec::new();
    for sx in [-1.0f32, 1.0] {
        wheels.push(WheelAt {
            c: V(sx * 0.45, 0.11, -0.26),
            r: 0.11,
            w: 0.09,
            lugs: true,
        });
        wheels.push(WheelAt {
            c: V(sx * 0.45, 0.11, 0.18),
            r: 0.11,
            w: 0.09,
            lugs: true,
        });
    }
    led_strip(g, k, V(0.0, 0.14, -0.505), V(0.5, 0.025, 0.01));
    // A thick box-section arm and a heavy head.
    let mut arm = G::new();
    let l = ARM_LEN;
    arm.cbox(
        V(0.0, 0.0, (0.06 + l - 0.11) * 0.5),
        V(0.1, 0.09, l - 0.17),
        0.015,
        k.frame,
    );
    arm.weld(V(-0.05, 0.045, 0.1), V(-0.05, 0.045, l - 0.14), 0.006);
    arm.weld(V(0.05, 0.045, 0.1), V(0.05, 0.045, l - 0.14), 0.006);
    arm.cbox(V(0.0, 0.0, l), V(0.42, 0.2, 0.22), 0.035, k.weapon);
    arm.cbox(V(0.0, -0.11, l), V(0.36, 0.03, 0.16), 0.008, dark_steel());
    arm.cbox(V(0.0, 0.0, l), V(0.44, 0.06, 0.08), 0.01, k.plate);
    let mut panel = G::new();
    panel.cbox(Vec3::ZERO, V(0.62, 0.02, 0.36), 0.008, k.plate);
    plate_bolts(&mut panel, 0.01, 0.28, -0.16, 0.16, 4);
    Parts {
        body,
        weapon: arm,
        weapon_at: ARM_PIVOT,
        ram: None,
        panel,
        panel_at: V(0.0, 0.25, 0.12),
        wheels,
    }
}

/// The rammer: a heavy brick on six lugged wheels, a roll cage, and a V
/// plough on a push frame that punches out as it rams.
fn plow_parts(k: &Look) -> Parts {
    let mut body = G::new();
    let g = &mut body;
    g.cbox(V(0.0, 0.17, -0.08), V(0.62, 0.24, 0.86), 0.03, k.armour);
    let mut wheels = Vec::new();
    for sx in [-1.0f32, 1.0] {
        for z in [-0.38f32, -0.08, 0.22] {
            wheels.push(WheelAt {
                c: V(sx * 0.38, 0.12, z),
                r: 0.12,
                w: 0.1,
                lugs: true,
            });
        }
        g.cbox(
            V(sx * 0.38, 0.26, -0.08),
            V(0.12, 0.02, 0.86),
            0.006,
            k.armour,
        );
        g.cbox(
            V(sx * 0.38, 0.273, -0.08),
            V(0.05, 0.006, 0.8),
            0.002,
            k.accent,
        );
        g.ram(
            V(sx * 0.18, 0.16, 0.0),
            V(sx * 0.18, 0.16, 0.36),
            0.035,
            k.frame,
        );
    }
    let tube = m(STEEL, srgb(0.36, 0.37, 0.38));
    for z in [-0.4f32, 0.2] {
        g.rod(V(-0.27, 0.29, z), V(-0.2, 0.42, z), 0.022, 8, tube);
        g.rod(V(0.27, 0.29, z), V(0.2, 0.42, z), 0.022, 8, tube);
        g.rod(V(-0.2, 0.42, z), V(0.2, 0.42, z), 0.022, 8, tube);
    }
    g.rod(V(0.0, 0.42, -0.4), V(0.0, 0.42, 0.2), 0.022, 8, tube);
    led_strip(g, k, V(0.0, 0.2, -0.515), V(0.4, 0.03, 0.01));
    let mut plough = G::new();
    for sx in [-1.0f32, 1.0] {
        let rot = Quat::from_rotation_y(sx * 0.55);
        let c = V(sx * 0.22, 0.13, 0.18);
        plough.cbox_r(
            c,
            rot * Quat::from_rotation_x(-0.25),
            V(0.52, 0.2, 0.04),
            0.01,
            k.weapon,
        );
        plough.weld(
            c + rot * V(-0.24, 0.1, -0.03),
            c + rot * V(0.24, 0.1, -0.03),
            0.008,
        );
    }
    plough.cbox(V(0.0, 0.16, 0.06), V(0.4, 0.06, 0.06), 0.01, k.frame);
    let mut panel = G::new();
    panel.cbox(Vec3::ZERO, V(0.52, 0.02, 0.6), 0.008, k.plate);
    plate_bolts(&mut panel, 0.01, 0.23, -0.27, 0.27, 6);
    Parts {
        body,
        weapon: plough,
        weapon_at: PLOUGH_AT,
        ram: None,
        panel,
        panel_at: V(0.0, 0.3, -0.1),
        wheels,
    }
}

/// The grabber: a box with wide forks on a four-bar linkage that slide
/// under the other machine and lift, and a clamp arm that closes on top.
fn lifter_parts(k: &Look) -> Parts {
    let mut body = G::new();
    let g = &mut body;
    let prof = [
        P(-0.5, 0.04),
        P(0.3, 0.04),
        P(0.34, 0.1),
        P(0.3, 0.3),
        P(-0.5, 0.3),
    ];
    g.prism(&prof, 0.66, 0.025, k.armour);
    let mut wheels = Vec::new();
    for sx in [-1.0f32, 1.0] {
        g.bolt(
            V(sx * 0.39, 0.2, -0.1),
            V(sx, 0.0, 0.0),
            0.022,
            dark_steel(),
        );
        wheels.push(WheelAt {
            c: V(sx * 0.39, 0.11, -0.3),
            r: 0.11,
            w: 0.08,
            lugs: true,
        });
    }
    led_strip(g, k, V(0.0, 0.2, -0.505), V(0.4, 0.025, 0.01));
    // The weapon, built round the fork pivot: side links, the cross bar,
    // the forks, and the clamp arm over the top.
    let mut w = G::new();
    for sx in [-1.0f32, 1.0] {
        w.rod(
            V(sx * 0.36, 0.0, 0.0),
            V(sx * 0.36, 0.0, 0.5),
            0.025,
            10,
            k.frame,
        );
        w.rod(
            V(sx * 0.36, 0.08, 0.04),
            V(sx * 0.36, 0.08, 0.5),
            0.02,
            10,
            k.frame,
        );
    }
    w.cbox(V(0.0, 0.04, 0.5), V(0.8, 0.1, 0.06), 0.012, k.frame);
    for sx in [-0.3f32, 0.3] {
        let fk = [
            P(0.5, -0.17),
            P(0.92, -0.19),
            P(0.92, -0.165),
            P(0.5, -0.08),
        ];
        w.at(V(sx, 0.0, 0.0), Quat::IDENTITY, |g| {
            g.prism(&fk, 0.09, 0.01, k.weapon)
        });
    }
    // The clamp arm: up from the cross bar and over, its jaw pointing down.
    w.rod(V(0.0, 0.08, 0.5), V(0.0, 0.24, 0.42), 0.035, 8, k.frame);
    let clamp = [
        P(0.36, 0.28),
        P(0.8, 0.24),
        P(0.86, 0.08),
        P(0.8, 0.06),
        P(0.74, 0.2),
        P(0.36, 0.22),
    ];
    w.prism(&clamp, 0.14, 0.01, k.weapon);
    let mut panel = G::new();
    panel.cbox(Vec3::ZERO, V(0.56, 0.02, 0.7), 0.008, k.plate);
    plate_bolts(&mut panel, 0.01, 0.25, -0.32, 0.32, 7);
    Parts {
        body,
        weapon: w,
        weapon_at: FORK_PIVOT,
        ram: None,
        panel,
        panel_at: V(0.0, 0.31, -0.1),
        wheels,
    }
}

/// A vertical drum spinner: a low wedge-nosed chassis, two thick uprights
/// carrying a toothed drum across the nose.
fn drum(g: &mut G, k: &Look) {
    let prof = [
        P(-0.48, 0.035),
        P(0.2, 0.035),
        P(0.24, 0.1),
        P(0.2, 0.25),
        P(-0.44, 0.25),
        P(-0.48, 0.2),
    ];
    g.prism(&prof, 0.6, 0.02, k.armour);
    // Top plate and stripe.
    g.cbox(V(0.0, 0.26, -0.13), V(0.5, 0.02, 0.6), 0.008, k.plate);
    plate_bolts(g, 0.27, 0.23, -0.4, 0.14, 6);
    g.cbox(
        V(-0.12, 0.272, -0.13),
        V(0.07, 0.006, 0.56),
        0.002,
        k.accent,
    );
    g.cbox(V(0.12, 0.272, -0.13), V(0.07, 0.006, 0.56), 0.002, k.accent);
    // Uprights.
    for sx in [-1.0f32, 1.0] {
        let up = [
            P(-0.1, 0.04),
            P(0.48, 0.06),
            P(0.5, 0.2),
            P(0.36, 0.3),
            P(-0.1, 0.3),
        ];
        g.at(V(sx * 0.35, 0.0, 0.15), Quat::IDENTITY, |g| {
            g.prism(&up, 0.07, 0.012, k.frame)
        });
        g.bolt_row(
            V(sx * 0.39, 0.12, 0.0),
            V(sx * 0.39, 0.12, 0.3),
            4,
            V(sx, 0.0, 0.0),
            0.016,
            dark_steel(),
        );
        g.bolt(
            V(sx * 0.39, 0.16, 0.52),
            V(sx, 0.0, 0.0),
            0.03,
            dark_steel(),
        );
        g.weld(V(sx * 0.3, 0.25, 0.05), V(sx * 0.3, 0.25, 0.22), 0.008);
        wheel(g, V(sx * 0.36, 0.11, -0.3), 0.11, 0.09, false);
        g.cbox(
            V(sx * 0.315, 0.06, 0.0),
            V(0.01, 0.1, 0.25),
            0.003,
            k.accent,
        );
    }
    // The drum and its teeth.
    g.at(V(0.0, 0.16, 0.6), Quat::IDENTITY, |g| {
        g.cyl_x(0.12, 0.6, 22, 0.015, k.weapon, k.weapon);
        for a in [0.4f32, 0.4 + std::f32::consts::PI] {
            let rot = Quat::from_rotation_x(a);
            g.cbox_r(
                rot * V(0.0, 0.125, 0.0),
                rot,
                V(0.56, 0.05, 0.07),
                0.01,
                dark_steel(),
            );
        }
    });
    led_strip(g, k, V(0.0, 0.17, -0.485), V(0.4, 0.025, 0.01));
}

/// A flipper: a wide, very low wedge whose whole front lid is the flipper,
/// hinged at the back, with two big pneumatic rams under it.
fn flipper(g: &mut G, k: &Look, pose: f32) {
    let prof = [
        P(-0.5, 0.03),
        P(0.46, 0.02),
        P(0.5, 0.04),
        P(-0.18, 0.27),
        P(-0.5, 0.27),
    ];
    g.prism(&prof, 0.84, 0.02, k.armour);
    // Rear box with vents.
    g.cbox(V(0.0, 0.29, -0.36), V(0.7, 0.05, 0.26), 0.01, k.plate);
    for i in 0..5 {
        #[allow(clippy::approx_constant)] // 0.318 is a height, not 1/pi
        g.cbox(
            V(-0.24 + i as f32 * 0.12, 0.318, -0.36),
            V(0.07, 0.008, 0.18),
            0.002,
            dark_steel(),
        );
    }
    // The lid: hinged at the back top, lifted by `pose` (0 down .. 1 up).
    let hinge = V(0.0, 0.29, -0.2);
    let rest = (0.25f32).atan2(0.66);
    let a = rest - pose * 1.0;
    let rot = Quat::from_rotation_x(a);
    g.at(hinge, rot, |g| {
        g.cbox(V(0.0, -0.01, 0.38), V(0.8, 0.025, 0.78), 0.008, k.plate);
        g.cbox(V(0.0, 0.006, 0.38), V(0.12, 0.006, 0.72), 0.002, k.accent);
        g.cbox(V(-0.3, 0.006, 0.38), V(0.04, 0.006, 0.72), 0.002, k.accent);
        g.cbox(V(0.3, 0.006, 0.38), V(0.04, 0.006, 0.72), 0.002, k.accent);
        g.cbox(V(0.0, -0.02, 0.78), V(0.82, 0.02, 0.05), 0.006, k.weapon);
        for sx in [-1.0f32, 1.0] {
            g.bolt_row(
                V(sx * 0.37, 0.004, 0.05),
                V(sx * 0.37, 0.004, 0.72),
                7,
                Vec3::Y,
                0.012,
                dark_steel(),
            );
        }
    });
    // Rams from the floor pan up to the lid's underside.
    for sx in [-0.2f32, 0.2] {
        let top = hinge + rot * V(sx, -0.03, 0.45);
        g.ram(V(sx, 0.05, -0.05), top, 0.035, k.frame);
    }
    for sx in [-1.0f32, 1.0] {
        wheel(g, V(sx * 0.45, 0.1, -0.3), 0.1, 0.06, false);
        g.cbox(
            V(sx * 0.421, 0.17, -0.3),
            V(0.004, 0.06, 0.32),
            0.001,
            k.accent,
        );
    }
    led_strip(g, k, V(0.0, 0.2, -0.505), V(0.5, 0.025, 0.01));
}

/// A crusher: a heavy box with a front scoop and a tall arm whose blunt
/// jaw comes down on top of the other bot, driven by one huge ram.
fn crusher(g: &mut G, k: &Look, pose: f32) {
    let prof = [
        P(-0.48, 0.04),
        P(0.3, 0.04),
        P(0.34, 0.12),
        P(0.3, 0.28),
        P(-0.48, 0.28),
    ];
    g.prism(&prof, 0.7, 0.025, k.armour);
    // Front scoop forks.
    for sx in [-0.22f32, 0.22] {
        let fork = [P(0.25, 0.02), P(0.66, 0.0), P(0.66, 0.025), P(0.32, 0.12)];
        g.at(V(sx, 0.0, 0.0), Quat::IDENTITY, |g| {
            g.prism(&fork, 0.12, 0.008, k.weapon)
        });
    }
    // Tower.
    let tower = [P(-0.4, 0.27), P(-0.12, 0.27), P(-0.16, 0.5), P(-0.34, 0.5)];
    for sx in [-0.12f32, 0.12] {
        g.at(V(sx, 0.0, 0.0), Quat::IDENTITY, |g| {
            g.prism(&tower, 0.05, 0.01, k.frame)
        });
        g.bolt(
            V(sx * 1.5, 0.46, -0.25),
            V(sx.signum(), 0.0, 0.0),
            0.025,
            dark_steel(),
        );
    }
    g.rod(
        V(-0.2, 0.46, -0.25),
        V(0.2, 0.46, -0.25),
        0.03,
        12,
        m(CHROME, srgb(0.8, 0.8, 0.8)),
    );
    // The arm (pose 0 raised, 1 closed).
    let a = -0.55 + pose * 0.75;
    let rot = Quat::from_rotation_x(a);
    let piv = V(0.0, 0.46, -0.25);
    g.at(piv, rot, |g| {
        let beam = [
            P(-0.06, -0.05),
            P(0.72, -0.04),
            P(0.78, 0.0),
            P(0.72, 0.05),
            P(-0.06, 0.05),
        ];
        g.prism(&beam, 0.14, 0.015, k.plate);
        g.cbox(V(0.0, 0.052, 0.36), V(0.06, 0.006, 0.66), 0.002, k.accent);
        // The jaw: a blunt wedge pointing down.
        let jaw = [P(0.62, -0.02), P(0.8, -0.03), P(0.74, -0.24), P(0.7, -0.26)];
        g.prism(&jaw, 0.1, 0.012, k.weapon);
        g.weld(V(-0.07, 0.05, 0.6), V(0.07, 0.05, 0.6), 0.008);
    });
    let arm_pt = piv + rot * V(0.0, -0.05, 0.38);
    g.ram(V(0.0, 0.2, 0.18), arm_pt, 0.05, k.frame);
    for sx in [-1.0f32, 1.0] {
        wheel(g, V(sx * 0.38, 0.12, -0.25), 0.12, 0.08, true);
        wheel(g, V(sx * 0.38, 0.12, 0.12), 0.12, 0.08, true);
        g.cbox(
            V(sx * 0.352, 0.2, -0.06),
            V(0.006, 0.05, 0.6),
            0.002,
            k.accent,
        );
    }
    plate_bolts(g, 0.285, 0.3, -0.45, 0.25, 6);
    led_strip(g, k, V(0.0, 0.18, -0.485), V(0.4, 0.025, 0.01));
}

/// A hammer bot: flat and wide, a long tube arm and a heavy chamfered head.
fn hammer(g: &mut G, k: &Look, pose: f32) {
    let prof = [
        P(-0.5, 0.04),
        P(0.42, 0.03),
        P(0.5, 0.08),
        P(0.36, 0.22),
        P(-0.5, 0.22),
    ];
    g.prism(&prof, 0.78, 0.025, k.armour);
    g.cbox(V(0.0, 0.235, -0.12), V(0.6, 0.02, 0.6), 0.008, k.plate);
    plate_bolts(g, 0.25, 0.28, -0.38, 0.14, 6);
    g.cbox(V(0.33, 0.24, -0.1), V(0.05, 0.006, 0.6), 0.002, k.accent);
    g.cbox(V(-0.33, 0.24, -0.1), V(0.05, 0.006, 0.6), 0.002, k.accent);
    // Pivot block.
    g.cbox(V(0.0, 0.32, -0.3), V(0.22, 0.16, 0.16), 0.015, k.frame);
    // The arm: pose 0 down on the floor in front, 1 raised over the back.
    let a = 0.33 - pose * 2.6;
    let rot = Quat::from_rotation_x(a);
    let piv = V(0.0, 0.36, -0.3);
    g.at(piv, rot, |g| {
        g.rod(V(0.0, 0.0, 0.0), V(0.0, 0.0, 0.82), 0.035, 12, k.frame);
        g.cbox(V(0.0, 0.0, 0.88), V(0.34, 0.16, 0.16), 0.03, k.weapon);
        g.cbox(
            V(0.0, -0.085, 0.88),
            V(0.3, 0.02, 0.12),
            0.006,
            dark_steel(),
        );
        g.weld(V(-0.1, 0.06, 0.8), V(0.1, 0.06, 0.8), 0.008);
    });
    g.rod(
        V(-0.13, 0.36, -0.3),
        V(0.13, 0.36, -0.3),
        0.05,
        14,
        dark_steel(),
    );
    for sx in [-1.0f32, 1.0] {
        wheel(g, V(sx * 0.44, 0.1, -0.26), 0.1, 0.08, false);
        wheel(g, V(sx * 0.44, 0.1, 0.18), 0.1, 0.08, false);
    }
    led_strip(g, k, V(0.0, 0.14, -0.505), V(0.5, 0.025, 0.01));
}

/// A full-body shell spinner: a low dome ring with two heavy lugs.
fn shell(g: &mut G, k: &Look) {
    let prof = [
        P(0.56, 0.035),
        P(0.58, 0.08),
        P(0.52, 0.17),
        P(0.36, 0.25),
        P(0.16, 0.285),
        P(0.001, 0.29),
    ];
    g.lathe(&prof, 40, k.armour, &[0]);
    // Painted band and the hub cap.
    let band = [P(0.475, 0.198), P(0.415, 0.226)];
    g.lathe(&band, 40, k.accent, &[]);
    g.at(
        V(0.0, 0.29, 0.0),
        Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        |g| g.cyl_x(0.12, 0.02, 20, 0.006, k.frame, k.frame),
    );
    for i in 0..6 {
        let a = i as f32 / 6.0 * std::f32::consts::TAU;
        g.bolt(
            V(a.cos() * 0.09, 0.3, a.sin() * 0.09),
            Vec3::Y,
            0.012,
            dark_steel(),
        );
    }
    for a in [0.3f32, 0.3 + std::f32::consts::PI] {
        let rot = Quat::from_rotation_y(a);
        g.cbox_r(
            rot * V(0.0, 0.09, 0.57),
            rot,
            V(0.16, 0.09, 0.08),
            0.012,
            k.weapon,
        );
        g.bolt(rot * V(0.0, 0.16, 0.5), Vec3::Y, 0.015, dark_steel());
    }
    for i in 0..10 {
        let a = i as f32 / 10.0 * std::f32::consts::TAU;
        g.weld(
            V(a.cos() * 0.565, 0.09, a.sin() * 0.565),
            V((a + 0.18).cos() * 0.565, 0.09, (a + 0.18).sin() * 0.565),
            0.006,
        );
    }
    // A team-colour light ring in the cap.
    g.lathe(&[P(0.135, 0.296), P(0.12, 0.3)], 24, k.led, &[]);
}

/// A lifter: a box with a wide pair of forks on a four-bar linkage.
fn lifter(g: &mut G, k: &Look, pose: f32) {
    let prof = [
        P(-0.5, 0.04),
        P(0.3, 0.04),
        P(0.34, 0.1),
        P(0.3, 0.3),
        P(-0.5, 0.3),
    ];
    g.prism(&prof, 0.66, 0.025, k.armour);
    g.cbox(V(0.0, 0.31, -0.1), V(0.56, 0.02, 0.7), 0.008, k.plate);
    g.cbox(V(0.0, 0.322, -0.1), V(0.16, 0.006, 0.66), 0.002, k.accent);
    plate_bolts(g, 0.325, 0.25, -0.42, 0.22, 7);
    let a = -pose * 0.6;
    for sx in [-1.0f32, 1.0] {
        // Linkage arms on each side.
        let p0 = V(sx * 0.36, 0.2, -0.1);
        let tip = p0 + Quat::from_rotation_x(a) * V(0.0, 0.0, 0.5);
        g.rod(p0, tip, 0.025, 10, k.frame);
        g.rod(
            p0 + V(0.0, 0.08, 0.04),
            tip + V(0.0, 0.08, 0.0),
            0.02,
            10,
            k.frame,
        );
        g.bolt(
            p0 + V(sx * 0.03, 0.0, 0.0),
            V(sx, 0.0, 0.0),
            0.022,
            dark_steel(),
        );
        wheel(g, V(sx * 0.39, 0.11, -0.3), 0.11, 0.08, true);
    }
    // Forks and their cross bar.
    let base = V(0.0, 0.2, -0.1) + Quat::from_rotation_x(a) * V(0.0, 0.0, 0.5);
    g.cbox(base + V(0.0, 0.04, 0.0), V(0.8, 0.1, 0.06), 0.012, k.frame);
    for sx in [-0.3f32, 0.3] {
        let fk = [
            P(0.0, -0.17),
            P(0.42, -0.19),
            P(0.42, -0.165),
            P(0.0, -0.08),
        ];
        g.at(
            base + V(sx, 0.0, 0.0),
            Quat::from_rotation_x(a * 0.6),
            |g| g.prism(&fk, 0.09, 0.01, k.weapon),
        );
    }
    led_strip(g, k, V(0.0, 0.2, -0.505), V(0.4, 0.025, 0.01));
}

/// A rammer: a heavy brick on six lugged wheels, a V plough, a roll cage.
fn plow(g: &mut G, k: &Look) {
    g.cbox(V(0.0, 0.17, -0.08), V(0.62, 0.24, 0.86), 0.03, k.armour);
    for sx in [-1.0f32, 1.0] {
        for z in [-0.38f32, -0.08, 0.22] {
            wheel(g, V(sx * 0.38, 0.12, z), 0.12, 0.1, true);
        }
        // Mudguard plates.
        g.cbox(
            V(sx * 0.38, 0.26, -0.08),
            V(0.12, 0.02, 0.86),
            0.006,
            k.plate,
        );
        g.cbox(
            V(sx * 0.38, 0.273, -0.08),
            V(0.05, 0.006, 0.8),
            0.002,
            k.accent,
        );
    }
    // The V plough.
    for sx in [-1.0f32, 1.0] {
        let rot = Quat::from_rotation_y(sx * 0.55);
        let c = V(sx * 0.22, 0.13, 0.48);
        g.cbox_r(
            c,
            rot * Quat::from_rotation_x(-0.25),
            V(0.52, 0.2, 0.04),
            0.01,
            k.weapon,
        );
        g.weld(
            c + rot * V(-0.24, 0.1, -0.03),
            c + rot * V(0.24, 0.1, -0.03),
            0.008,
        );
    }
    // Roll cage tubes.
    let tube = m(STEEL, srgb(0.36, 0.37, 0.38));
    for z in [-0.4f32, 0.2] {
        g.rod(V(-0.27, 0.29, z), V(-0.2, 0.42, z), 0.022, 8, tube);
        g.rod(V(0.27, 0.29, z), V(0.2, 0.42, z), 0.022, 8, tube);
        g.rod(V(-0.2, 0.42, z), V(0.2, 0.42, z), 0.022, 8, tube);
    }
    g.rod(V(0.0, 0.42, -0.4), V(0.0, 0.42, 0.2), 0.022, 8, tube);
    plate_bolts(g, 0.29, 0.27, -0.45, 0.28, 7);
    led_strip(g, k, V(0.0, 0.2, -0.515), V(0.4, 0.03, 0.01));
}

/// An undercutter: a long boom ending in a low horizontal disc.
fn disc(g: &mut G, k: &Look) {
    let prof = [
        P(-0.48, 0.04),
        P(0.12, 0.04),
        P(0.16, 0.12),
        P(0.1, 0.26),
        P(-0.48, 0.26),
    ];
    g.prism(&prof, 0.68, 0.025, k.armour);
    g.cbox(V(0.0, 0.27, -0.18), V(0.56, 0.02, 0.56), 0.008, k.plate);
    g.cbox(V(0.0, 0.282, -0.18), V(0.08, 0.006, 0.5), 0.002, k.accent);
    plate_bolts(g, 0.285, 0.25, -0.42, 0.06, 5);
    // Boom.
    let boom = [P(0.0, 0.04), P(0.5, 0.07), P(0.52, 0.12), P(0.0, 0.16)];
    g.prism(&boom, 0.18, 0.012, k.frame);
    g.cbox(V(0.0, 0.165, 0.26), V(0.04, 0.006, 0.4), 0.002, k.accent);
    // Disc.
    g.at(
        V(0.0, 0.085, 0.6),
        Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        |g| {
            g.cyl_x(0.3, 0.035, 36, 0.008, k.weapon, k.weapon);
            g.cyl_x(0.06, 0.06, 16, 0.01, dark_steel(), dark_steel());
        },
    );
    for i in 0..3 {
        let a = i as f32 / 3.0 * std::f32::consts::TAU + 0.5;
        let rot = Quat::from_rotation_y(a);
        g.cbox_r(
            V(0.0, 0.085, 0.6) + rot * V(0.0, 0.0, 0.3),
            rot,
            V(0.07, 0.05, 0.08),
            0.01,
            dark_steel(),
        );
    }
    for sx in [-1.0f32, 1.0] {
        wheel(g, V(sx * 0.37, 0.11, -0.3), 0.11, 0.08, false);
        wheel(g, V(sx * 0.37, 0.11, 0.0), 0.11, 0.08, false);
        g.cbox(
            V(sx * 0.37, 0.235, -0.15),
            V(0.1, 0.02, 0.5),
            0.006,
            k.plate,
        );
    }
    led_strip(g, k, V(0.0, 0.16, -0.485), V(0.4, 0.025, 0.01));
}
