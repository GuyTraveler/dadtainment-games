//! Sunny Harbour: a quay by the sea. A blue timber boathouse faces the
//! players across the quay, a red net loft and a yellow ice-cream hut
//! flank it, two fishing boats are moored in the basin behind and a
//! lighthouse stands out on the far side, cottages along the far quay.
//!
//! What wakes: the boathouse (window boxes bloom), the boats (they bob and
//! rock), the net loft, the ice-cream hut (the giant cone on its roof), the
//! lighthouse (its beams turn) and the flags.

use std::f32::consts::{FRAC_PI_2, PI};

use dadtainment_sdk::scene3d::{Quat, Vec3};

use crate::build::*;
use crate::paint::{REGION_PATCH, Surface};
use crate::props::*;
use crate::town::*;

pub const LM_BOATHOUSE: u32 = 1;
pub const LM_BOATS: u32 = 2;
pub const LM_LOFT: u32 = 3;
pub const LM_HUT: u32 = 4;
pub const LM_LIGHTHOUSE: u32 = 5;
pub const LM_FLAGS: u32 = 6;

pub fn palette() -> Pal {
    Pal {
        hall: hex(0x2F80ED),
        roof: hex(0xE0403A),
        bakery: hex(0xE63946),
        cafe: hex(0xFFD23F),
        houses: [
            hex(0xF9A8D4),
            hex(0x7DD3FC),
            hex(0xFDE047),
            hex(0x86EFAC),
            hex(0xC4B5FD),
        ],
        ground: hex(0xE9DCC0),
        stone: hex(0xF3EEE2),
        awning: [hex(0xFF5FA2), hex(0xFFFFFF)],
        water: hex(0x1FB5F0),
        sky_top: hex(0x2EA8F5),
        sky_horizon: hex(0xC9EEFF),
        ..crate::town::palette()
    }
}

/// The lighthouse on the far side of the basin.
const LIGHT: Vec3 = Vec3::new(15.5, 0.0, -25.0);
const LIGHT_H: f32 = 15.0;

pub fn build() -> Town {
    let pal = palette();
    let pal = &pal;
    let mut surfaces = vec![ground_surface()];
    let mut flowers = Vec::new();
    let mut landmarks = Vec::new();
    let mut movers = Vec::new();
    let mut regions = Vec::new();

    // ---- the quay, the basin behind it and the far quay
    let mut ground = Builder::default();
    ground_rect(
        &mut ground,
        -14.0,
        14.0,
        -12.0,
        10.0,
        0.0,
        p3(pal.ground, K_STONE, 0, 0),
    );
    let outer = p3(pal.ground * 0.92, K_STONE, LM_TOWN, -1);
    for (x0, x1, z0, z1) in [
        (-80.0, 80.0, 10.0, 40.0),
        (-80.0, -14.0, -12.0, 10.0),
        (14.0, 80.0, -12.0, 10.0),
        (-80.0, 80.0, -60.0, -23.0),
    ] {
        ground_rect(&mut ground, x0, x1, z0, z1, 0.0, outer);
    }
    water(
        &mut ground,
        -80.0,
        80.0,
        -23.0,
        -12.0,
        -0.45,
        p3(pal.water, K_GLASS, LM_TOWN, -1),
    );
    // The quay walls down to the water.
    let qw = p3(pal.stone * 0.8, K_STONE, LM_TOWN, -1);
    quad(
        &mut ground,
        [
            Vec3::new(-80.0, -0.45, -23.0),
            Vec3::new(80.0, -0.45, -23.0),
            Vec3::new(80.0, 0.0, -23.0),
            Vec3::new(-80.0, 0.0, -23.0),
        ],
        Vec3::Z,
        qw,
    );
    quad(
        &mut ground,
        [
            Vec3::new(-80.0, -0.45, -12.0),
            Vec3::new(80.0, -0.45, -12.0),
            Vec3::new(80.0, 0.0, -12.0),
            Vec3::new(-80.0, 0.0, -12.0),
        ],
        -Vec3::Z,
        qw,
    );

    // ---- the boathouse
    let mut hall = Builder::default();
    let (wh, rise) = (7.5, 5.0);
    surfaces.push(
        Surface::new(
            "boathouse",
            Vec3::new(-6.0, wh + rise, HALL_FRONT_Z),
            Vec3::X,
            -Vec3::Y,
            Vec3::Z,
            12.0,
            wh + rise,
            52.0,
            true,
        )
        .gabled(rise),
    );
    let hf = surfaces.len() as i32 - 1;
    let wall = p3(pal.hall, K_WOOD, LM_BOATHOUSE, -1);
    hall.ink = true;
    hall.cuboid_faces(
        Vec3::new(0.0, wh * 0.5, -12.0),
        Vec3::new(6.0, wh * 0.5, 4.0),
        Quat::IDENTITY,
        [wall, wall, wall, wall, wall.on(hf), wall],
    );
    hall.ink = false;
    let trim = p3(pal.trim, K_WOOD, LM_BOATHOUSE, hf);
    tiled_roof(
        &mut hall,
        Vec3::new(0.0, wh, -12.0),
        4.3,
        6.5,
        rise,
        Quat::from_rotation_y(FRAC_PI_2),
        p3(pal.roof, K_ROOF, LM_BOATHOUSE, -1),
        wall.on(hf),
        0.45,
        trim,
        [-1, -1],
    );
    let fw = Wall {
        o: Vec3::new(0.0, 0.0, HALL_FRONT_Z),
        rot: Quat::IDENTITY,
    };
    for s in [-1.0f32, 1.0] {
        blk(
            &mut hall,
            &fw,
            s * 5.85,
            wh * 0.5,
            0.17,
            wh * 0.5,
            0.22,
            0.0,
            0.04,
            trim,
        );
    }
    moulding(
        &mut hall,
        &fw,
        -6.1,
        6.1,
        wh - 0.25,
        &[(0.12, 0.12), (0.22, 0.14)],
        trim,
    );
    blk(
        &mut hall,
        &fw,
        0.0,
        0.25,
        6.0,
        0.25,
        0.14,
        0.0,
        0.03,
        p3(pal.stone, K_STONE, LM_BOATHOUSE, hf),
    );
    // The two big doors: a dark opening, a braced leaf, a rail above.
    let leaf = p3(pal.trim, K_WOOD, LM_BOATHOUSE, hf);
    for s in [-1.0f32, 1.0] {
        let x = s * 2.35;
        blk(
            &mut hall,
            &fw,
            x,
            2.35,
            1.9,
            2.35,
            0.04,
            0.0,
            0.0,
            p3(pal.door * 0.35, K_WOOD, LM_BOATHOUSE, hf),
        );
        blk(&mut hall, &fw, x, 2.3, 1.75, 2.2, 0.1, 0.0, 0.0, leaf);
        for (y, hh) in [(0.2, 0.1), (4.4, 0.1), (2.3, 0.08)] {
            blk(
                &mut hall,
                &fw,
                x,
                y,
                1.75,
                hh,
                0.06,
                0.1,
                0.0,
                p3(pal.hall * 0.75, K_WOOD, LM_BOATHOUSE, hf),
            );
        }
        let ang = (2.0f32).atan2(3.3);
        for sgn in [-1.0f32, 1.0] {
            hall.cuboid(
                fw.p(x, sgn.mul_add(1.1, 2.3), 0.19),
                Vec3::new(1.85, 0.07, 0.03),
                Quat::from_rotation_z(ang * s * -sgn),
                p3(pal.hall * 0.75, K_WOOD, LM_BOATHOUSE, hf),
            );
        }
    }
    blk(
        &mut hall,
        &fw,
        0.0,
        4.82,
        4.7,
        0.07,
        0.12,
        0.0,
        0.0,
        p3(pal.metal, K_METAL, LM_BOATHOUSE, hf),
    );
    // The sign: a board with a big fish on it.
    blk(
        &mut hall,
        &fw,
        0.0,
        5.55,
        2.4,
        0.45,
        0.14,
        0.0,
        0.04,
        p3(pal.trim, K_WOOD, LM_BOATHOUSE, hf),
    );
    let fish = p3(hex(0xFF8A1F), K_PLASTER, LM_BOATHOUSE, hf);
    hall.sphere(
        fw.p(-0.25, 5.55, 0.18),
        Vec3::new(0.95, 0.3, 0.08),
        4,
        12,
        fish,
    );
    sheet(
        &mut hall,
        &[
            fw.p(0.65, 5.55, 0.2),
            fw.p(1.35, 5.2, 0.2),
            fw.p(1.35, 5.9, 0.2),
        ],
        fish,
    );
    hall.sphere(
        fw.p(-0.85, 5.62, 0.26),
        Vec3::splat(0.07),
        3,
        6,
        p3(pal.metal, K_METAL, LM_BOATHOUSE, hf),
    );
    // Windows with flower boxes, and the round window in the gable.
    for x in [-4.3f32, 4.3] {
        let st = WinStyle {
            shutters: false,
            louvres: false,
            pediment: false,
            flowers: true,
        };
        window(
            &mut hall,
            &fw,
            x,
            5.9,
            0.9,
            1.0,
            pal,
            pal.shutter[0],
            LM_BOATHOUSE,
            hf,
            st,
            &mut flowers,
        );
    }
    hall.cylinder_axis(
        Vec3::new(0.0, 9.6, HALL_FRONT_Z + 0.02),
        Vec3::Z,
        0.95,
        0.9,
        0.16,
        24,
        trim,
        true,
    );
    hall.cylinder_axis(
        Vec3::new(0.0, 9.6, HALL_FRONT_Z + 0.1),
        Vec3::Z,
        0.72,
        0.72,
        0.1,
        24,
        p3(pal.glass, K_GLASS, 0, hf),
        true,
    );
    for k in 0..4 {
        hall.cuboid(
            Vec3::new(0.0, 9.6, HALL_FRONT_Z + 0.22),
            Vec3::new(0.72, 0.025, 0.03),
            Quat::from_rotation_z(k as f32 * PI / 4.0),
            trim,
        );
    }
    // Lifebuoys either side of the doors.
    let red = p3(hex(0xEF2D2D), K_PLASTER, LM_BOATHOUSE, hf);
    let white = p3(pal.trim, K_PLASTER, LM_BOATHOUSE, hf);
    for s in [-1.0f32, 1.0] {
        ring(
            &mut hall,
            fw.p(s * 5.1, 2.7, 0.24),
            Vec3::Z,
            0.42,
            0.11,
            16,
            &[red, white, red, white],
        );
    }
    // A pennant on the gable's peak.
    hall.cylinder(
        Vec3::new(0.0, wh + rise - 0.2, HALL_FRONT_Z - 0.2),
        0.04,
        1.8,
        5,
        p3(pal.metal, K_METAL, LM_BOATHOUSE, -1),
    );
    sheet(
        &mut hall,
        &[
            Vec3::new(0.0, wh + rise + 1.55, HALL_FRONT_Z - 0.2),
            Vec3::new(0.0, wh + rise + 1.05, HALL_FRONT_Z - 0.2),
            Vec3::new(1.1, wh + rise + 1.3, HALL_FRONT_Z - 0.2),
        ],
        p3(pal.flowers[0], K_PLASTER, LM_BOATHOUSE, -1),
    );
    landmarks.push(Landmark {
        id: LM_BOATHOUSE,
        regions: vec![hf as u32],
        threshold: 0.42,
        msg: "The boathouse is open!",
    });

    // ---- the net loft (left) and the ice-cream hut (right)
    let mut shops = Builder::default();
    let (lw, lsurf) = gable_shed(
        &mut shops,
        &mut surfaces,
        "loft",
        Vec3::new(-12.4, 0.0, -2.2),
        0.93,
        7.0,
        6.0,
        7.0,
        3.2,
        pal.bakery,
        K_WOOD,
        pal,
        LM_LOFT,
    );
    door(&mut shops, &lw, -1.6, 1.2, 2.4, pal, LM_LOFT, lsurf, false);
    for x in [1.2f32, 2.4] {
        let st = WinStyle {
            shutters: false,
            louvres: false,
            pediment: false,
            flowers: false,
        };
        window(
            &mut shops,
            &lw,
            x,
            4.6,
            0.7,
            0.9,
            pal,
            pal.shutter[1],
            LM_LOFT,
            lsurf,
            st,
            &mut flowers,
        );
    }
    // The loading door up in the gable, its hoist beam, rope and a crate.
    blk(
        &mut shops,
        &lw,
        0.0,
        8.0,
        0.75,
        0.9,
        0.06,
        0.0,
        0.0,
        p3(pal.door * 0.35, K_WOOD, LM_LOFT, lsurf),
    );
    blk(
        &mut shops,
        &lw,
        0.0,
        8.0,
        0.6,
        0.8,
        0.1,
        0.0,
        0.0,
        p3(pal.trim, K_WOOD, LM_LOFT, lsurf),
    );
    let beam = lw.p(0.0, 9.35, 0.0);
    let out = lw.rot * Vec3::Z;
    shops.cylinder_axis(
        beam,
        out,
        0.1,
        0.1,
        1.3,
        6,
        p3(pal.trunk, K_WOOD, LM_LOFT, -1),
        true,
    );
    shops.cylinder_axis(
        beam + out * 1.15 - Vec3::Y * 2.6,
        Vec3::Y,
        0.02,
        0.02,
        2.5,
        4,
        p3(pal.trunk * 1.4, K_WOOD, LM_LOFT, -1),
        false,
    );
    crate_box(
        &mut shops,
        beam + out * 1.15 - Vec3::Y * 3.2,
        0.7,
        0.3,
        p3(pal.trunk * 1.5, K_WOOD, LM_LOFT, -1),
    );
    // A fishing net hung out to dry, and two crossed oars.
    let net = p3(hex(0x2B6E5E), K_LEAF, LM_LOFT, lsurf);
    for k in 0..6 {
        let x = 0.6 + k as f32 * 0.3;
        shops.cuboid(
            lw.p(x, 1.9, 0.14),
            Vec3::new(0.015, 1.1, 0.015),
            lw.rot * Quat::from_rotation_z(0.18),
            net,
        );
        shops.cuboid(
            lw.p(1.35, 1.0 + k as f32 * 0.32, 0.15),
            Vec3::new(0.95, 0.015, 0.015),
            lw.rot,
            net,
        );
    }
    for s in [-1.0f32, 1.0] {
        shops.cuboid(
            lw.p(-1.6, 4.4, 0.16),
            Vec3::new(1.4, 0.05, 0.04),
            lw.rot * Quat::from_rotation_z(s * 0.6),
            p3(pal.trunk * 1.4, K_WOOD, LM_LOFT, lsurf),
        );
    }
    landmarks.push(Landmark {
        id: LM_LOFT,
        regions: vec![lsurf as u32],
        threshold: 0.55,
        msg: "The net loft is open!",
    });

    let (hw, hsurf) = gable_shed(
        &mut shops,
        &mut surfaces,
        "hut",
        Vec3::new(12.4, 0.0, -2.2),
        -0.93,
        7.5,
        5.5,
        5.0,
        2.6,
        pal.cafe,
        K_PLASTER,
        pal,
        LM_HUT,
    );
    // The serving hatch, its counter and a striped awning.
    blk(
        &mut shops,
        &hw,
        -0.6,
        2.1,
        2.2,
        0.75,
        0.04,
        0.0,
        0.0,
        p3(pal.door * 0.3, K_WOOD, LM_HUT, hsurf),
    );
    blk(
        &mut shops,
        &hw,
        -0.6,
        1.3,
        2.4,
        0.08,
        0.4,
        0.0,
        0.02,
        p3(pal.trim, K_WOOD, LM_HUT, hsurf),
    );
    awning(
        &mut shops, &hw, -2.9, 1.7, 3.15, 1.1, 0.45, pal, LM_HUT, hsurf,
    );
    door(&mut shops, &hw, 2.7, 1.0, 2.3, pal, LM_HUT, hsurf, false);
    // A sign in the gable: three scoops.
    for (k, c) in [hex(0xFF8FC2), hex(0x9BF0C8), hex(0x8B5A2B)]
        .iter()
        .enumerate()
    {
        shops.sphere(
            hw.p(-0.7 + k as f32 * 0.7, 5.9, 0.12),
            Vec3::new(0.32, 0.32, 0.1),
            4,
            10,
            p3(*c, K_PLASTER, LM_HUT, hsurf),
        );
    }
    // The giant cone on the roof's front end.
    let cone = hw.p(0.0, 5.0 + 2.6 - 0.2, -0.3);
    let waffle = p3(hex(0xE9A34C), K_WOOD, LM_HUT, -1);
    shops.ink = true;
    shops.lathe(cone, &[(0.0, 0.0), (0.6, 1.7), (0.0, 1.72)], 14, waffle);
    shops.sphere(
        cone + Vec3::Y * 1.95,
        Vec3::new(0.62, 0.5, 0.62),
        6,
        12,
        p3(hex(0xFF8FC2), K_PLASTER, LM_HUT, -1),
    );
    shops.sphere(
        cone + Vec3::Y * 2.5,
        Vec3::new(0.48, 0.42, 0.48),
        6,
        12,
        p3(hex(0x9BF0C8), K_PLASTER, LM_HUT, -1),
    );
    shops.ink = false;
    shops.sphere(
        cone + Vec3::Y * 2.95,
        Vec3::splat(0.13),
        3,
        6,
        p3(hex(0xE11D48), K_PLASTER, LM_HUT, -1),
    );
    landmarks.push(Landmark {
        id: LM_HUT,
        regions: vec![hsurf as u32],
        threshold: 0.55,
        msg: "Ice creams for everyone!",
    });

    // ---- cottages along the far quay, hills behind
    let mut houses = Builder::default();
    let mut houses_lod = Builder::default();
    let spots = [
        (Vec3::new(-24.0, 0.0, -29.0), 0.15, 7.0, 6.0, 8.0),
        (Vec3::new(-15.0, 0.0, -30.0), 0.0, 6.5, 6.0, 9.5),
        (Vec3::new(-7.0, 0.0, -31.0), 0.0, 7.0, 6.0, 7.5),
        (Vec3::new(1.5, 0.0, -31.0), 0.0, 7.0, 6.0, 10.0),
        (Vec3::new(9.5, 0.0, -30.5), 0.0, 6.5, 6.0, 8.5),
        (Vec3::new(-21.0, 0.0, -9.0), 0.8, 6.0, 6.0, 7.0),
        (Vec3::new(21.0, 0.0, -9.0), -0.8, 6.0, 6.0, 8.0),
    ];
    for (k, (c, yaw, w, d, h)) in spots.iter().enumerate() {
        house(&mut houses, *c, *yaw, *w, *d, *h, pal.houses[k % 5], pal, k);
        house_lod(
            &mut houses_lod,
            *c,
            *yaw,
            *w,
            *d,
            *h,
            pal.houses[k % 5],
            pal,
            k,
        );
    }
    for (x, z, r) in [
        (-45.0, -75.0, 24.0),
        (-5.0, -88.0, 30.0),
        (40.0, -78.0, 22.0),
    ] {
        houses.blob(
            Vec3::new(x, -r * 0.55, z),
            Vec3::new(r * 1.6, r, r),
            8,
            16,
            0.08,
            2.0,
            p3(pal.leaf * 0.8, K_LEAF, LM_TOWN, -1),
        );
        houses_lod.blob(
            Vec3::new(x, -r * 0.55, z),
            Vec3::new(r * 1.6, r, r),
            6,
            12,
            0.08,
            2.0,
            p3(pal.leaf * 0.8, K_LEAF, LM_TOWN, -1),
        );
    }

    // ---- the quay's props: bollards, crates and barrels, lamps, tables
    let mut plaza = Builder::default();
    let iron = p3(pal.metal, K_METAL, LM_TOWN, -1);
    for x in [-12.5f32, -9.5, -7.0, 7.0, 9.5, 12.5] {
        plaza.lathe(
            Vec3::new(x, 0.0, -11.4),
            &[
                (0.0, 0.0),
                (0.2, 0.0),
                (0.16, 0.4),
                (0.13, 0.55),
                (0.22, 0.62),
                (0.22, 0.7),
                (0.0, 0.72),
            ],
            10,
            iron,
        );
    }
    let wood = p3(pal.trunk * 1.5, K_WOOD, LM_LOFT, -1);
    for (k, (x, z, s, yaw)) in [
        (-8.6f32, -5.6f32, 1.0f32, 0.2f32),
        (-9.4, -4.8, 0.9, 0.7),
        (-8.9, -5.2, 0.8, 0.4),
    ]
    .iter()
    .enumerate()
    {
        let y = if k == 2 { 0.8 } else { 0.0 };
        crate_box(&mut plaza, Vec3::new(*x, y, *z), *s, *yaw, wood);
    }
    for (x, z) in [(-7.4f32, -6.4f32), (-6.8, -5.6)] {
        barrel(
            &mut plaza,
            Vec3::new(x, 0.0, z),
            1.0,
            p3(pal.trunk * 1.2, K_WOOD, LM_LOFT, -1),
            iron,
        );
        flowers.push((Vec3::new(x, 0.8, z), LM_LOFT, 0.9));
    }
    // Lobster pots by the loft.
    for (k, x) in [-10.6f32, -10.0].iter().enumerate() {
        plaza.lathe(
            Vec3::new(*x, 0.0, 0.8 + k as f32 * 0.5),
            &[
                (0.0, 0.0),
                (0.35, 0.0),
                (0.35, 0.3),
                (0.2, 0.45),
                (0.0, 0.46),
            ],
            8,
            p3(hex(0x2B6E5E), K_WOOD, LM_LOFT, -1),
        );
    }
    for x in [-3.4f32, 3.4] {
        lamp(&mut plaza, Vec3::new(x, 0.0, -5.2), pal, LM_BOATHOUSE);
    }
    for (c, z) in [(8.4f32, -4.6f32), (9.8, -2.0)] {
        umbrella(
            &mut plaza,
            Vec3::new(c, 0.0, z),
            p3(pal.awning[0], K_PLASTER, LM_HUT, -1),
            p3(pal.metal, K_METAL, LM_HUT, -1),
            p3(pal.trim, K_WOOD, LM_HUT, -1),
        );
    }
    for (x, z) in [(7.6f32, 0.6f32), (8.8, 1.6)] {
        plaza.lathe(
            Vec3::new(x, 0.0, z),
            &[(0.0, 0.0), (0.3, 0.0), (0.38, 0.45), (0.0, 0.45)],
            10,
            p3(hex(0x60A5FA), K_PLASTER, LM_HUT, -1),
        );
        flowers.push((Vec3::new(x, 0.45, z), LM_HUT, 0.9));
    }
    bench(
        &mut plaza,
        Vec3::new(-4.8, 0.0, -10.4),
        PI,
        pal,
        LM_BOATHOUSE,
    );
    // The lighthouse out on its rocks.
    for (k, (dx, dz, r)) in [(0.0f32, 0.0f32, 3.4f32), (2.2, 1.5, 2.2), (-2.0, 1.8, 2.0)]
        .iter()
        .enumerate()
    {
        plaza.blob(
            LIGHT + Vec3::new(*dx, -0.6, *dz),
            Vec3::new(*r, 1.4, *r),
            4,
            10,
            0.25,
            1.5 + k as f32,
            p3(hex(0xA8A29E), K_STONE, LM_TOWN, -1),
        );
    }
    let (red, white) = (
        p3(hex(0xE11D48), K_PLASTER, LM_LIGHTHOUSE, -1),
        p3(pal.trim, K_PLASTER, LM_LIGHTHOUSE, -1),
    );
    plaza.ink = true;
    for k in 0..5 {
        let (y0, y1) = (
            0.6 + k as f32 * (LIGHT_H - 0.6) / 5.0,
            0.6 + (k + 1) as f32 * (LIGHT_H - 0.6) / 5.0,
        );
        let r = |y: f32| 1.6 - 0.5 * y / LIGHT_H;
        plaza.lathe(
            LIGHT,
            &[(r(y0), y0), (r(y1), y1)],
            16,
            if k % 2 == 0 { red } else { white },
        );
    }
    plaza.ink = false;
    plaza.lathe(
        LIGHT + Vec3::Y * LIGHT_H,
        &[(0.0, 0.0), (1.6, 0.0), (1.6, 0.15), (0.0, 0.15)],
        16,
        p3(pal.metal, K_METAL, LM_LIGHTHOUSE, -1),
    );
    plaza.cylinder(
        LIGHT + Vec3::Y * (LIGHT_H + 0.15),
        0.75,
        1.3,
        12,
        p3(hex(0xFFF3B0), K_GLASS, LM_LIGHTHOUSE, -1),
    );
    plaza.ink = true;
    plaza.lathe(
        LIGHT + Vec3::Y * (LIGHT_H + 1.45),
        &[(0.95, 0.0), (0.95, 0.1), (0.2, 0.9), (0.0, 1.1)],
        12,
        red,
    );
    plaza.ink = false;
    // Its beams (they turn once it wakes).
    let mut beams = Builder::default();
    let lc = LIGHT + Vec3::Y * (LIGHT_H + 0.8);
    let beam_m = p3(hex(0xFFE873), K_GLASS, LM_LIGHTHOUSE, -1);
    for s in [-1.0f32, 1.0] {
        sheet(
            &mut beams,
            &[
                lc + Vec3::new(s * 0.5, -0.12, 0.0),
                lc + Vec3::new(s * 7.0, -0.9, 0.0),
                lc + Vec3::new(s * 7.0, 0.9, 0.0),
                lc + Vec3::new(s * 0.5, 0.12, 0.0),
            ],
            beam_m,
        );
    }
    movers.push(Mover {
        lm: LM_LIGHTHOUSE,
        b: beams,
        pivot: lc,
        motion: Motion::Spin {
            axis: Vec3::Y,
            speed: 1.4,
        },
        appear: true,
    });
    landmarks.push(Landmark {
        id: LM_LIGHTHOUSE,
        regions: vec![],
        threshold: 0.5,
        msg: "The lighthouse is shining!",
    });

    // ---- the boats in the basin
    let mut hulls = Vec::new();
    for (k, (x, col)) in [(-9.4f32, hex(0x16A34A)), (9.6, hex(0xF97316))]
        .iter()
        .enumerate()
    {
        let name = if k == 0 { "boat_l" } else { "boat_r" };
        movers.push(boat(
            &mut surfaces,
            name,
            Vec3::new(*x, -0.45, -14.8),
            5.6,
            2.1,
            *col,
            pal,
            LM_BOATS,
            k as f32 * 1.7,
        ));
        hulls.push(surfaces.len() as u32 - 1);
        // Mooring ropes to the bollards.
        plaza.cylinder_axis(
            Vec3::new(*x - 2.0, 0.6, -11.4),
            Vec3::new(0.0, -0.2, -1.0),
            0.025,
            0.025,
            2.4,
            4,
            p3(pal.trunk * 1.6, K_WOOD, LM_BOATS, -1),
            false,
        );
    }
    landmarks.push(Landmark {
        id: LM_BOATS,
        regions: hulls,
        threshold: 0.3,
        msg: "The boats are bobbing!",
    });

    // ---- flags from the boathouse to the loft and the hut, and across
    let mut bunting = Builder::default();
    let lines = [
        (Vec3::new(-5.9, wh, -7.7), Vec3::new(-9.9, 9.6, -0.4)),
        (Vec3::new(5.9, wh, -7.7), Vec3::new(10.1, 7.2, -0.6)),
        (
            Vec3::new(0.0, wh + rise - 0.3, -7.7),
            Vec3::new(-8.4, 6.0, 2.4),
        ),
        (
            Vec3::new(0.0, wh + rise - 0.3, -7.7),
            Vec3::new(8.4, 6.0, 2.4),
        ),
    ];
    flags(
        &mut bunting,
        &lines,
        &[hex(0x2F80ED), pal.trim, hex(0xE11D48), hex(0xFFD23F)],
        0.9,
        LM_FLAGS,
    );
    landmarks.push(Landmark {
        id: LM_FLAGS,
        regions: vec![],
        threshold: 0.3,
        msg: "Flags are flying!",
    });

    let _ = REGION_PATCH;
    regions.push(Town::plaza_part(&surfaces[0], PLAZA_HALF, PLAZA_FRONT));
    let chunks = vec![
        ("ground", ground),
        ("hall", hall),
        ("shops", shops),
        ("houses", houses),
        ("plaza", plaza),
        ("bunting", bunting),
    ];
    Town {
        pal: palette(),
        surfaces,
        chunks,
        houses_lod,
        flowers,
        landmarks,
        regions,
        fountain: None,
        movers,
    }
}
