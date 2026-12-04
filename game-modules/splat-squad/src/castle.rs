//! Castle Courtyard: a cobbled courtyard inside the walls. The keep faces
//! the players between two round towers, its gate behind a portcullis, the
//! stables on the left, the feast hall on the right with its shields, a
//! fountain, archery targets, the curtain wall round it all.
//!
//! What wakes: the keep (its portcullis rises), the fountain (it flows),
//! the stables, the feast hall, the towers' flags (they climb their
//! poles) and the pennants.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use dadtainment_sdk::scene3d::{Quat, Vec3};

use crate::build::*;
use crate::paint::{REGION_FOUNTAIN, Surface};
use crate::props::*;
use crate::town::*;

pub const LM_KEEP: u32 = 1;
pub const LM_FOUNTAIN: u32 = 2;
pub const LM_STABLES: u32 = 3;
pub const LM_FEAST: u32 = 4;
pub const LM_FLAGS: u32 = 5;
pub const LM_PENNANTS: u32 = 6;

pub const FOUNTAIN: Vec3 = Vec3::new(6.8, 0.0, -2.2);

pub fn palette() -> Pal {
    Pal {
        hall: hex(0xF1D9A6),
        roof: hex(0x2563EB),
        bakery: hex(0xFFF1C9),
        cafe: hex(0xFDBA74),
        houses: [
            hex(0xE7D3AE),
            hex(0xD9C49A),
            hex(0xEBDDBE),
            hex(0xDCC8A0),
            hex(0xE3CFA6),
        ],
        ground: hex(0xD9CDB8),
        stone: hex(0xEDE3CF),
        door: hex(0x7C2D12),
        sky_top: hex(0x4F9DF5),
        sky_horizon: hex(0xDCEBFF),
        ..crate::town::palette()
    }
}

pub fn build() -> Town {
    let pal = palette();
    let pal = &pal;
    let mut surfaces = vec![ground_surface()];
    let mut flowers = Vec::new();
    let mut landmarks = Vec::new();
    let mut movers = Vec::new();

    // ---- the cobbled courtyard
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
    let outer = p3(hex(0x9BCB6B), K_LEAF, LM_TOWN, -1);
    for (x0, x1, z0, z1) in [
        (-80.0, 80.0, 10.0, 40.0),
        (-80.0, 80.0, -90.0, -12.0),
        (-80.0, -14.0, -12.0, 10.0),
        (14.0, 80.0, -12.0, 10.0),
    ] {
        ground_rect(&mut ground, x0, x1, z0, z1, -0.005, outer);
    }

    // ---- the keep
    let mut hall = Builder::default();
    let (kh, kw) = (10.5f32, 11.0f32);
    surfaces.push(Surface::new(
        "keep",
        Vec3::new(-kw * 0.5, kh, HALL_FRONT_Z),
        Vec3::X,
        -Vec3::Y,
        Vec3::Z,
        kw,
        kh,
        52.0,
        true,
    ));
    let kf = surfaces.len() as i32 - 1;
    let stone = p3(pal.hall, K_STONE, LM_KEEP, -1);
    hall.ink = true;
    hall.cuboid_faces(
        Vec3::new(0.0, kh * 0.5, -12.5),
        Vec3::new(kw * 0.5, kh * 0.5, 4.5),
        Quat::IDENTITY,
        [stone, stone, stone, stone, stone.on(kf), stone],
    );
    hall.ink = false;
    let fw = Wall {
        o: Vec3::new(0.0, 0.0, HALL_FRONT_Z),
        rot: Quat::IDENTITY,
    };
    let trim = p3(pal.stone, K_STONE, LM_KEEP, kf);
    merlons(
        &mut hall,
        &fw,
        -kw * 0.5,
        kw * 0.5,
        kh,
        0.9,
        0.6,
        0.9,
        0.6,
        stone.on(kf),
    );
    moulding(
        &mut hall,
        &fw,
        -kw * 0.5 - 0.1,
        kw * 0.5 + 0.1,
        kh - 0.45,
        &[(0.14, 0.15), (0.3, 0.3)],
        trim,
    );
    moulding(
        &mut hall,
        &fw,
        -kw * 0.5 - 0.1,
        kw * 0.5 + 0.1,
        0.0,
        &[(0.25, 0.6), (0.32, 0.12)],
        trim,
    );
    quoins(&mut hall, &fw, -kw * 0.5, kh - 0.5, -1.0, trim);
    quoins(&mut hall, &fw, kw * 0.5, kh - 0.5, 1.0, trim);
    // The gate: a round-topped arch, the dark passage, the voussoirs.
    let dark = p3(pal.metal * 0.4, K_STONE, LM_KEEP, kf);
    blk(&mut hall, &fw, 0.0, 1.6, 1.6, 1.6, 0.04, 0.0, 0.0, dark);
    hall.cylinder_axis(fw.p(0.0, 3.2, 0.0), Vec3::Z, 1.6, 1.6, 0.04, 18, dark, true);
    for k in 0..9 {
        let a = PI * k as f32 / 8.0;
        hall.bevel(
            fw.p(a.cos() * 1.95, 3.2 + a.sin() * 1.95, 0.12),
            Vec3::new(0.32, 0.22, 0.12),
            Quat::from_rotation_z(a + FRAC_PI_2),
            0.03,
            trim,
        );
    }
    // The portcullis: an iron grid that rises once the keep wakes.
    let mut grille = Builder::default();
    let iron = p3(pal.metal, K_METAL, LM_KEEP, -1);
    for k in 0..7 {
        let x = -1.35 + k as f32 * 0.45;
        grille.cuboid(
            fw.p(x, 2.3, 0.2),
            Vec3::new(0.045, 2.3, 0.045),
            Quat::IDENTITY,
            iron,
        );
        grille.cylinder_axis(
            fw.p(x, -0.05, 0.2),
            -Vec3::Y,
            0.06,
            0.0,
            0.2,
            4,
            iron,
            false,
        );
    }
    for k in 0..5 {
        grille.cuboid(
            fw.p(0.0, 0.5 + k as f32 * 0.9, 0.2),
            Vec3::new(1.55, 0.04, 0.04),
            Quat::IDENTITY,
            iron,
        );
    }
    movers.push(Mover {
        lm: LM_KEEP,
        b: grille,
        pivot: fw.p(0.0, 0.0, 0.2),
        motion: Motion::Rise {
            lift: Vec3::Y * 3.3,
        },
        appear: false,
    });
    // Arrow slits, a rose window, and two long banners.
    for x in [-3.9f32, 3.9] {
        for y in [2.4f32, 6.2] {
            blk(&mut hall, &fw, x, y, 0.1, 0.65, 0.04, 0.0, 0.0, dark);
            blk(&mut hall, &fw, x, y, 0.3, 0.1, 0.04, 0.0, 0.0, dark);
        }
    }
    hall.cylinder_axis(
        fw.p(0.0, 7.6, 0.0),
        Vec3::Z,
        1.2,
        1.15,
        0.18,
        24,
        trim,
        true,
    );
    let glass = [hex(0xE11D48), hex(0x2563EB), hex(0xFACC15), hex(0x16A34A)];
    for k in 0..8 {
        let a = k as f32 / 8.0 * TAU;
        let (c0, c1) = (
            fw.p(0.0, 7.6, 0.2),
            fw.p(a.cos() * 0.95, 7.6 + a.sin() * 0.95, 0.2),
        );
        let c2 = fw.p(
            (a + TAU / 8.0).cos() * 0.95,
            7.6 + (a + TAU / 8.0).sin() * 0.95,
            0.2,
        );
        hall.poly(&[c0, c1, c2], p3(glass[k % 4], K_GLASS, LM_KEEP, kf));
    }
    for (s, col) in [(-1.0f32, hex(0xDC2626)), (1.0, hex(0x2563EB))] {
        let x = s * 2.45;
        let cloth = p3(col, K_PLASTER, LM_KEEP, kf);
        hall.cylinder_axis(
            fw.p(x - 0.75, 9.0, 0.25),
            Vec3::X,
            0.05,
            0.05,
            1.5,
            5,
            p3(pal.door, K_WOOD, LM_KEEP, kf),
            true,
        );
        hall.poly(
            &[
                fw.p(x - 0.65, 4.6, 0.2),
                fw.p(x, 4.0, 0.2),
                fw.p(x + 0.65, 4.6, 0.2),
                fw.p(x + 0.65, 8.95, 0.2),
                fw.p(x - 0.65, 8.95, 0.2),
            ],
            cloth,
        );
        hall.cylinder_axis(
            fw.p(x, 7.2, 0.22),
            Vec3::Z,
            0.38,
            0.38,
            0.04,
            12,
            p3(hex(0xFACC15), K_PLASTER, LM_KEEP, kf),
            true,
        );
    }
    // The round towers either side, their flags climbing as they wake.
    let roof = p3(pal.roof, K_ROOF, LM_KEEP, -1);
    for s in [-1.0f32, 1.0] {
        let c = Vec3::new(s * (kw * 0.5 + 1.4), 0.0, -8.9);
        round_tower(&mut hall, c, 1.9, 13.0, stone, Some(roof));
        for y in [4.0f32, 8.5] {
            hall.cuboid(
                c + Vec3::new(-s * 0.4, y, 1.88),
                Vec3::new(0.1, 0.55, 0.05),
                Quat::IDENTITY,
                p3(pal.metal * 0.4, K_STONE, LM_KEEP, -1),
            );
        }
        let col = if s < 0.0 {
            hex(0xDC2626)
        } else {
            hex(0x2563EB)
        };
        movers.push(flag_up(
            &mut hall,
            c + Vec3::Y * 17.9,
            2.8,
            p3(col, K_PLASTER, LM_FLAGS, -1),
            p3(pal.metal, K_METAL, LM_FLAGS, -1),
            0.0,
        ));
    }
    landmarks.push(Landmark {
        id: LM_KEEP,
        regions: vec![kf as u32],
        threshold: 0.42,
        msg: "The castle gate is open!",
    });
    landmarks.push(Landmark {
        id: LM_FLAGS,
        regions: vec![],
        threshold: 0.45,
        msg: "The castle flags are flying!",
    });

    // ---- the stables (left) and the feast hall (right)
    let mut shops = Builder::default();
    {
        let (c, yaw, w, d, h) = (Vec3::new(-12.5, 0.0, -2.2), 0.93f32, 8.0f32, 6.0f32, 6.0f32);
        let rot = Quat::from_rotation_y(yaw);
        surfaces.push(Surface::new(
            "stables",
            c + rot * Vec3::new(-w * 0.5, h, d * 0.5),
            rot * Vec3::X,
            -Vec3::Y,
            rot * Vec3::Z,
            w,
            h,
            36.0,
            true,
        ));
        let ss = surfaces.len() as i32 - 1;
        let plaster = p3(pal.bakery, K_PLASTER, LM_STABLES, -1);
        shops.ink = true;
        shops.cuboid_faces(
            c + Vec3::Y * h * 0.5,
            Vec3::new(w * 0.5, h * 0.5, d * 0.5),
            rot,
            [plaster, plaster, plaster, plaster, plaster.on(ss), plaster],
        );
        shops.ink = false;
        let sw = Wall {
            o: c + rot * Vec3::new(0.0, 0.0, d * 0.5),
            rot,
        };
        let timber = p3(hex(0x6B3B1F), K_WOOD, LM_STABLES, ss);
        // Half-timbering: posts, rails and braces.
        for k in 0..5 {
            let x = -w * 0.5 + 0.15 + k as f32 * (w - 0.3) / 4.0;
            blk(
                &mut shops,
                &sw,
                x,
                h * 0.5,
                0.13,
                h * 0.5,
                0.1,
                0.0,
                0.0,
                timber,
            );
        }
        for y in [0.2f32, 3.1, h - 0.15] {
            blk(
                &mut shops,
                &sw,
                0.0,
                y,
                w * 0.5,
                0.13,
                0.1,
                0.0,
                0.0,
                timber,
            );
        }
        for k in 0..4 {
            let x = -w * 0.5 + 0.15 + (k as f32 + 0.5) * (w - 0.3) / 4.0;
            let s = if k % 2 == 0 { 1.0 } else { -1.0 };
            shops.cuboid(
                sw.p(x, 4.55, 0.06),
                Vec3::new(1.05, 0.08, 0.05),
                rot * Quat::from_rotation_z(s * 0.8),
                timber,
            );
        }
        // Three stable half-doors and a hay loft door.
        for k in 0..3 {
            let x = -2.7 + k as f32 * 2.7;
            blk(
                &mut shops,
                &sw,
                x,
                1.3,
                0.8,
                1.15,
                0.04,
                0.0,
                0.0,
                p3(pal.door * 0.4, K_WOOD, LM_STABLES, ss),
            );
            blk(
                &mut shops,
                &sw,
                x,
                0.75,
                0.75,
                0.6,
                0.1,
                0.0,
                0.02,
                p3(hex(0x16A34A), K_WOOD, LM_STABLES, ss),
            );
            shops.cuboid(
                sw.p(x, 0.75, 0.12),
                Vec3::new(0.85, 0.06, 0.03),
                rot * Quat::from_rotation_z(0.6),
                p3(pal.trim, K_WOOD, LM_STABLES, ss),
            );
            // A horseshoe over each door.
            shops.cylinder_axis(
                sw.p(x, 2.75, 0.06),
                rot * Vec3::Z,
                0.18,
                0.18,
                0.04,
                10,
                p3(pal.metal, K_METAL, LM_STABLES, ss),
                true,
            );
        }
        blk(
            &mut shops,
            &sw,
            0.0,
            4.6,
            0.7,
            0.7,
            0.05,
            0.0,
            0.0,
            p3(pal.door * 0.4, K_WOOD, LM_STABLES, ss),
        );
        shops.bevel(
            sw.p(0.0, 4.2, 0.35),
            Vec3::new(0.55, 0.3, 0.3),
            rot,
            0.06,
            p3(hex(0xFACC15), K_LEAF, LM_STABLES, -1),
        );
        tiled_roof(
            &mut shops,
            c + Vec3::Y * h,
            w * 0.5 + 0.35,
            d * 0.5 + 0.5,
            2.4,
            rot,
            p3(hex(0xB45309), K_ROOF, LM_STABLES, -1),
            plaster,
            0.4,
            timber.on(-1),
            [-1, -1],
        );
        // Hay bales and a trough by the doors.
        for (k, x) in [-3.5f32, -2.4].iter().enumerate() {
            let at = sw.p(*x, 0.0, 1.0 + k as f32 * 0.4);
            shops.bevel(
                at + Vec3::Y * 0.35,
                Vec3::new(0.55, 0.35, 0.4),
                rot,
                0.08,
                p3(hex(0xFACC15), K_LEAF, LM_STABLES, -1),
            );
        }
        shops.bevel(
            sw.p(2.2, 0.3, 0.9),
            Vec3::new(1.0, 0.3, 0.35),
            rot,
            0.05,
            p3(hex(0x8B5A2B), K_WOOD, LM_STABLES, -1),
        );
        landmarks.push(Landmark {
            id: LM_STABLES,
            regions: vec![ss as u32],
            threshold: 0.55,
            msg: "The stables are cosy!",
        });
    }
    {
        let (c, yaw, w, d, h) = (Vec3::new(12.5, 0.0, -2.2), -0.93f32, 8.0f32, 6.0f32, 7.0f32);
        let rot = Quat::from_rotation_y(yaw);
        surfaces.push(Surface::new(
            "feast",
            c + rot * Vec3::new(-w * 0.5, h, d * 0.5),
            rot * Vec3::X,
            -Vec3::Y,
            rot * Vec3::Z,
            w,
            h,
            36.0,
            true,
        ));
        let fs = surfaces.len() as i32 - 1;
        let wallp = p3(pal.cafe, K_STONE, LM_FEAST, -1);
        shops.ink = true;
        shops.cuboid_faces(
            c + Vec3::Y * h * 0.5,
            Vec3::new(w * 0.5, h * 0.5, d * 0.5),
            rot,
            [wallp, wallp, wallp, wallp, wallp.on(fs), wallp],
        );
        shops.ink = false;
        let hw = Wall {
            o: c + rot * Vec3::new(0.0, 0.0, d * 0.5),
            rot,
        };
        let trim = p3(pal.stone, K_STONE, LM_FEAST, fs);
        merlons(
            &mut shops,
            &hw,
            -w * 0.5,
            w * 0.5,
            h,
            0.8,
            0.5,
            0.7,
            0.5,
            wallp.on(fs),
        );
        moulding(
            &mut shops,
            &hw,
            -w * 0.5,
            w * 0.5,
            h - 0.35,
            &[(0.12, 0.12), (0.25, 0.22)],
            trim,
        );
        quoins(&mut shops, &hw, -w * 0.5, h - 0.5, -1.0, trim);
        quoins(&mut shops, &hw, w * 0.5, h - 0.5, 1.0, trim);
        // Tall arched windows of coloured glass, a big door.
        for (k, x) in [-2.6f32, 2.6].iter().enumerate() {
            blk(
                &mut shops,
                &hw,
                *x,
                3.8,
                0.55,
                1.2,
                0.03,
                0.0,
                0.0,
                p3(glass[k * 2], K_GLASS, LM_FEAST, fs),
            );
            shops.cylinder_axis(
                hw.p(*x, 5.0, 0.0),
                rot * Vec3::Z,
                0.55,
                0.55,
                0.03,
                12,
                p3(glass[k * 2 + 1], K_GLASS, LM_FEAST, fs),
                true,
            );
            blk(&mut shops, &hw, *x, 2.55, 0.75, 0.08, 0.22, 0.0, 0.02, trim);
            flowers.push((hw.p(*x, 2.62, 0.2), LM_FEAST, 0.8));
        }
        door(&mut shops, &hw, 0.0, 1.6, 2.8, pal, LM_FEAST, fs, true);
        // Round shields along the wall.
        let shield = [hex(0xDC2626), hex(0x2563EB), hex(0xFACC15), hex(0x16A34A)];
        for k in 0..4 {
            let x = -3.0 + k as f32 * 2.0;
            let at = hw.p(x, 5.9, 0.05);
            shops.cylinder_axis(
                at,
                rot * Vec3::Z,
                0.48,
                0.44,
                0.08,
                14,
                p3(shield[k], K_PLASTER, LM_FEAST, fs),
                true,
            );
            shops.sphere(
                at + rot * Vec3::Z * 0.1,
                Vec3::new(0.14, 0.14, 0.08),
                3,
                8,
                p3(pal.metal, K_METAL, LM_FEAST, fs),
            );
        }
        landmarks.push(Landmark {
            id: LM_FEAST,
            regions: vec![fs as u32],
            threshold: 0.55,
            msg: "The feast hall is ready!",
        });
    }

    // ---- the curtain wall and its towers round the courtyard, hills
    let mut houses = Builder::default();
    let mut houses_lod = Builder::default();
    let wallc = p3(pal.houses[0], K_STONE, LM_TOWN, -1);
    let runs = [
        (Vec3::new(-28.0, 0.0, -20.0), Vec3::new(-7.0, 0.0, -20.0)),
        (Vec3::new(7.0, 0.0, -20.0), Vec3::new(28.0, 0.0, -20.0)),
        (Vec3::new(-20.0, 0.0, -20.0), Vec3::new(-20.0, 0.0, 6.0)),
        (Vec3::new(20.0, 0.0, -20.0), Vec3::new(20.0, 0.0, 6.0)),
    ];
    for (a, e) in runs {
        let mid = (a + e) * 0.5;
        let len = a.distance(e);
        let yaw = if (e - a).x.abs() > 0.1 {
            0.0
        } else {
            FRAC_PI_2
        };
        let rot = Quat::from_rotation_y(yaw);
        for b in [&mut houses, &mut houses_lod] {
            b.ink = true;
            b.cuboid(
                mid + Vec3::Y * 4.0,
                Vec3::new(len * 0.5, 4.0, 1.2),
                rot,
                wallc,
            );
            b.ink = false;
        }
        let w = Wall {
            o: mid + rot * Vec3::new(0.0, 0.0, 1.2),
            rot,
        };
        merlons(
            &mut houses,
            &w,
            -len * 0.5,
            len * 0.5,
            8.0,
            0.9,
            0.7,
            0.9,
            0.5,
            wallc,
        );
        let wb = Wall {
            o: mid - rot * Vec3::new(0.0, 0.0, 1.2),
            rot,
        };
        merlons(
            &mut houses,
            &wb,
            -len * 0.5,
            len * 0.5,
            8.0,
            0.9,
            0.7,
            0.9,
            0.5,
            wallc,
        );
    }
    for (k, c) in [
        Vec3::new(-20.0, 0.0, -20.0),
        Vec3::new(20.0, 0.0, -20.0),
        Vec3::new(-7.0, 0.0, -21.0),
        Vec3::new(7.0, 0.0, -21.0),
    ]
    .iter()
    .enumerate()
    {
        let r = if k < 2 { 2.6 } else { 2.2 };
        round_tower(
            &mut houses,
            *c,
            r,
            11.0 + k as f32,
            wallc,
            Some(p3(pal.roof * 0.9, K_ROOF, LM_TOWN, -1)),
        );
        houses_lod.cylinder(*c, r, 11.0 + k as f32, 10, wallc);
        houses_lod.lathe(
            *c + Vec3::Y * (11.0 + k as f32),
            &[(r * 1.2, 0.0), (0.0, r * 2.5)],
            10,
            p3(pal.roof * 0.9, K_ROOF, LM_TOWN, -1),
        );
    }
    // The village roofs peeking over the wall, and hills.
    for (k, x) in [-14.0f32, -9.5, 10.0, 14.5].iter().enumerate() {
        let c = Vec3::new(*x, 0.0, -26.0);
        house(
            &mut houses,
            c,
            0.0,
            4.5,
            5.0,
            8.0 + k as f32 * 0.8,
            hex([0xFDBA74, 0xF9A8D4, 0x93C5FD, 0xFDE68A][k]),
            pal,
            k,
        );
        house_lod(
            &mut houses_lod,
            c,
            0.0,
            4.5,
            5.0,
            8.0 + k as f32 * 0.8,
            hex([0xFDBA74, 0xF9A8D4, 0x93C5FD, 0xFDE68A][k]),
            pal,
            k,
        );
    }
    for (x, z, r) in [
        (-44.0, -74.0, 26.0),
        (0.0, -88.0, 32.0),
        (46.0, -76.0, 26.0),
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

    // ---- the courtyard: the fountain, archery targets, torches, barrels
    let mut plaza = Builder::default();
    fountain(&mut plaza, FOUNTAIN, pal.stone, pal.trim, LM_FOUNTAIN);
    for i in 0..10 {
        let a = i as f32 / 10.0 * TAU + 0.3;
        flowers.push((
            FOUNTAIN + Vec3::new(a.cos() * 3.05, 0.05, a.sin() * 3.05),
            LM_FOUNTAIN,
            1.0,
        ));
    }
    landmarks.push(Landmark {
        id: LM_FOUNTAIN,
        regions: vec![REGION_FOUNTAIN],
        threshold: 0.4,
        msg: "The fountain is flowing!",
    });
    let bands = [hex(0xFACC15), hex(0xDC2626), hex(0x2563EB), hex(0xFFFFFF)];
    for (k, (x, z)) in [(-6.6f32, -3.4f32), (-8.6, -1.4)].iter().enumerate() {
        let c = Vec3::new(*x, 0.0, *z);
        let rot = Quat::from_rotation_y(0.5);
        let n = rot * Vec3::Z;
        for s in [-1.0f32, 1.0] {
            plaza.cylinder_axis(
                c + rot * Vec3::new(s * 0.5, 0.0, -0.3),
                Vec3::new(0.0, 1.0, 0.2).normalize(),
                0.05,
                0.05,
                1.7,
                5,
                p3(pal.trunk, K_WOOD, LM_PENNANTS, -1),
                false,
            );
        }
        plaza.ink = true;
        plaza.cylinder_axis(
            c + Vec3::Y * 1.4,
            n,
            0.62,
            0.62,
            0.14,
            18,
            p3(hex(0xF5E6C8), K_PLASTER, LM_PENNANTS, -1),
            true,
        );
        plaza.ink = false;
        for (j, r) in [0.5f32, 0.36, 0.2].iter().enumerate() {
            plaza.cylinder_axis(
                c + Vec3::Y * 1.4 + n * (0.15 + j as f32 * 0.005),
                n,
                *r,
                *r,
                0.005,
                16,
                p3(bands[(j + k) % 4], K_PLASTER, LM_PENNANTS, -1),
                true,
            );
        }
    }
    for (x, z) in [(-3.3f32, -6.8f32), (3.3, -6.8), (-9.4, -6.6), (9.6, -6.4)] {
        let c = Vec3::new(x, 0.0, z);
        plaza.lathe(
            c,
            &[
                (0.0, 0.0),
                (0.3, 0.0),
                (0.12, 0.2),
                (0.07, 2.2),
                (0.3, 2.45),
                (0.34, 2.6),
                (0.0, 2.6),
            ],
            8,
            p3(pal.metal, K_METAL, LM_KEEP, -1),
        );
        plaza.sphere(
            c + Vec3::Y * 2.75,
            Vec3::new(0.24, 0.32, 0.24),
            4,
            8,
            p3(hex(0xFF8A1F), K_PLASTER, LM_KEEP, -1),
        );
    }
    let iron = p3(pal.metal, K_METAL, LM_TOWN, -1);
    for (k, (x, z)) in [(10.2f32, -5.6f32), (10.8, -4.9), (9.6, -4.6)]
        .iter()
        .enumerate()
    {
        barrel(
            &mut plaza,
            Vec3::new(*x, 0.0, *z),
            1.0 - k as f32 * 0.08,
            p3(pal.trunk * 1.2, K_WOOD, LM_FEAST, -1),
            iron,
        );
    }
    flowers.push((Vec3::new(10.2, 0.8, -5.6), LM_FEAST, 0.9));
    bench(&mut plaza, Vec3::new(4.0, 0.0, -9.6), PI, pal, LM_KEEP);

    // ---- pennants from the towers to the stables and the feast hall
    let mut bunting = Builder::default();
    let lines = [
        (Vec3::new(-7.0, 9.5, -7.4), Vec3::new(-10.4, 6.0, -0.4)),
        (Vec3::new(7.0, 9.5, -7.4), Vec3::new(10.4, 6.8, -0.4)),
        (Vec3::new(-7.0, 8.0, -7.0), Vec3::new(7.0, 8.0, -7.0)),
    ];
    flags(
        &mut bunting,
        &lines,
        &[hex(0xDC2626), hex(0xFACC15), hex(0x2563EB), pal.trim],
        0.8,
        LM_PENNANTS,
    );
    landmarks.push(Landmark {
        id: LM_PENNANTS,
        regions: vec![],
        threshold: 0.3,
        msg: "Pennants are flying!",
    });

    let g = surfaces[0].clone();
    let regions = vec![
        Town::plaza_part(&g, PLAZA_HALF, PLAZA_FRONT),
        Town::patch(&g, REGION_FOUNTAIN, FOUNTAIN, 4.5),
    ];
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
        fountain: Some((FOUNTAIN, LM_FOUNTAIN)),
        movers,
    }
}
