//! Playground Park: a lawn with sandy paths. A wooden play fort with two
//! towers and a slide faces the players, a climbing wall and an ice-cream
//! kiosk flank it, a merry-go-round and a swing set stand on the grass,
//! trees and hedges round it, town houses beyond.
//!
//! What wakes: the fort (its flags climb the towers), the merry-go-round
//! (it spins), the climbing wall (its holds light up), the kiosk, the
//! swings (they swing) and the party flags.

use std::f32::consts::{FRAC_PI_2, TAU};

use dadtainment_sdk::scene3d::{Quat, Vec3};

use crate::build::*;
use crate::paint::{REGION_PATCH, Surface};
use crate::props::*;
use crate::town::*;

pub const LM_FORT: u32 = 1;
pub const LM_ROUNDABOUT: u32 = 2;
pub const LM_CLIMB: u32 = 3;
pub const LM_KIOSK: u32 = 4;
pub const LM_SWINGS: u32 = 5;
pub const LM_FLAGS: u32 = 6;

const ROUNDABOUT: Vec3 = Vec3::new(-5.6, 0.0, -1.6);
const SWINGS: Vec3 = Vec3::new(6.2, 0.0, -2.4);

pub fn palette() -> Pal {
    Pal {
        hall: hex(0xF59E0B),
        roof: hex(0xE0403A),
        bakery: hex(0x8B5CF6),
        cafe: hex(0xEC4899),
        houses: [
            hex(0xFDBA74),
            hex(0x93C5FD),
            hex(0xFDE68A),
            hex(0xF9A8D4),
            hex(0xA7F3D0),
        ],
        ground: hex(0x5FD068),
        leaf: hex(0x22C55E),
        awning: [hex(0xEC4899), hex(0xFFFFFF)],
        sky_top: hex(0x3DB2FA),
        sky_horizon: hex(0xD2F1FF),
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

    // ---- the lawn and its sandy paths (both take paint)
    let mut ground = Builder::default();
    ground_rect(
        &mut ground,
        -14.0,
        14.0,
        -12.0,
        10.0,
        0.0,
        p3(pal.ground, K_LEAF, 0, 0),
    );
    let sand = p3(hex(0xF2D6A2), K_STONE, 0, 0);
    ground_rect(&mut ground, -1.6, 1.6, -8.0, 10.0, 0.006, sand);
    ground_rect(&mut ground, -14.0, 14.0, 1.0, 3.4, 0.004, sand);
    let outer = p3(pal.ground * 0.85, K_LEAF, LM_TOWN, -1);
    for (x0, x1, z0, z1) in [
        (-80.0, 80.0, 10.0, 40.0),
        (-80.0, 80.0, -90.0, -12.0),
        (-80.0, -14.0, -12.0, 10.0),
        (14.0, 80.0, -12.0, 10.0),
    ] {
        ground_rect(&mut ground, x0, x1, z0, z1, -0.005, outer);
    }

    // ---- the play fort: a log wall with battlements, two towers, a gate
    let mut hall = Builder::default();
    let (fh, th, tw) = (7.0, 10.0, 3.4);
    surfaces.push(Surface::new(
        "fort",
        Vec3::new(-4.8, fh, HALL_FRONT_Z),
        Vec3::X,
        -Vec3::Y,
        Vec3::Z,
        9.6,
        fh,
        52.0,
        true,
    ));
    let ff = surfaces.len() as i32 - 1;
    let wood = p3(pal.hall, K_WOOD, LM_FORT, -1);
    hall.ink = true;
    hall.cuboid_faces(
        Vec3::new(0.0, fh * 0.5, -11.0),
        Vec3::new(4.8, fh * 0.5, 3.0),
        Quat::IDENTITY,
        [wood, wood, wood, wood, wood.on(ff), wood],
    );
    hall.ink = false;
    let fw = Wall {
        o: Vec3::new(0.0, 0.0, HALL_FRONT_Z),
        rot: Quat::IDENTITY,
    };
    let dark = p3(pal.trunk, K_WOOD, LM_FORT, ff);
    let beam = p3(pal.hall * 0.7, K_WOOD, LM_FORT, ff);
    merlons(
        &mut hall,
        &fw,
        -4.8,
        4.8,
        fh,
        0.8,
        0.55,
        0.7,
        0.4,
        wood.on(ff),
    );
    moulding(&mut hall, &fw, -4.9, 4.9, fh - 0.3, &[(0.16, 0.3)], beam);
    // The gate: a dark arch with a plank door, a little drawbridge-chain look.
    blk(
        &mut hall,
        &fw,
        0.0,
        1.5,
        1.3,
        1.5,
        0.04,
        0.0,
        0.0,
        p3(pal.door * 0.3, K_WOOD, LM_FORT, ff),
    );
    hall.cylinder_axis(
        fw.p(0.0, 3.0, 0.02),
        Vec3::Z,
        1.3,
        1.3,
        0.04,
        16,
        p3(pal.door * 0.3, K_WOOD, LM_FORT, ff),
        true,
    );
    for x in [-0.65f32, 0.65] {
        blk(
            &mut hall,
            &fw,
            x,
            1.4,
            0.6,
            1.4,
            0.1,
            0.0,
            0.0,
            p3(hex(0xC2410C), K_WOOD, LM_FORT, ff),
        );
    }
    hall.cylinder_axis(
        fw.p(0.0, 3.0, 0.0),
        Vec3::Z,
        1.55,
        1.55,
        0.14,
        16,
        beam,
        false,
    );
    // Lookout windows (crosses) and a painted sun over the gate.
    for x in [-3.2f32, 3.2] {
        blk(&mut hall, &fw, x, 3.4, 0.12, 0.6, 0.05, 0.0, 0.0, dark);
        blk(&mut hall, &fw, x, 3.5, 0.4, 0.12, 0.05, 0.0, 0.0, dark);
        blk(&mut hall, &fw, x, 2.85, 0.75, 0.1, 0.25, 0.0, 0.02, beam);
        flowers.push((fw.p(x, 2.95, 0.15), LM_FORT, 0.9));
    }
    hall.cylinder_axis(
        fw.p(0.0, 4.5, 0.05),
        Vec3::Z,
        0.45,
        0.45,
        0.06,
        14,
        p3(hex(0xFFD21F), K_PLASTER, LM_FORT, ff),
        true,
    );
    for k in 0..8 {
        let a = k as f32 / 8.0 * TAU;
        hall.cuboid(
            fw.p(a.cos() * 0.75, 4.5 + a.sin() * 0.75, 0.08),
            Vec3::new(0.16, 0.05, 0.03),
            Quat::from_rotation_z(a),
            p3(hex(0xFFD21F), K_PLASTER, LM_FORT, ff),
        );
    }
    // The towers, each with a pointed roof and a flag that climbs its pole.
    let mut tower_surfs = Vec::new();
    for s in [-1.0f32, 1.0] {
        let x = s * (4.8 + tw * 0.5);
        let name = if s < 0.0 { "tower_l" } else { "tower_r" };
        surfaces.push(Surface::new(
            name,
            Vec3::new(x - tw * 0.5, th, HALL_FRONT_Z + 0.4),
            Vec3::X,
            -Vec3::Y,
            Vec3::Z,
            tw,
            th,
            40.0,
            true,
        ));
        let ts = surfaces.len() as i32 - 1;
        tower_surfs.push(ts as u32);
        hall.ink = true;
        hall.cuboid_faces(
            Vec3::new(x, th * 0.5, -10.0),
            Vec3::new(tw * 0.5, th * 0.5, 2.4),
            Quat::IDENTITY,
            [wood, wood, wood, wood, wood.on(ts), wood],
        );
        hall.pyramid(
            Vec3::new(x, th + 0.6, -10.0),
            tw * 0.5 + 0.35,
            2.75,
            2.8,
            p3(pal.roof, K_ROOF, LM_FORT, -1),
        );
        hall.ink = false;
        let tf = Wall {
            o: Vec3::new(x, 0.0, HALL_FRONT_Z + 0.4),
            rot: Quat::IDENTITY,
        };
        // A lookout platform's rail.
        hall.bevel(
            Vec3::new(x, th + 0.3, -10.0),
            Vec3::new(tw * 0.5 + 0.3, 0.3, 2.7),
            Quat::IDENTITY,
            0.05,
            beam.on(-1),
        );
        blk(
            &mut hall,
            &tf,
            0.0,
            6.2,
            0.5,
            0.65,
            0.05,
            0.0,
            0.0,
            p3(pal.door * 0.3, K_WOOD, LM_FORT, ts),
        );
        blk(
            &mut hall,
            &tf,
            0.0,
            5.45,
            0.7,
            0.1,
            0.25,
            0.0,
            0.02,
            beam.on(ts),
        );
        for y in [1.5f32, 3.8] {
            blk(
                &mut hall,
                &tf,
                0.0,
                y,
                tw * 0.5,
                0.12,
                0.12,
                0.0,
                0.02,
                beam.on(ts),
            );
        }
        movers.push(flag_up(
            &mut hall,
            Vec3::new(x, th + 3.4, -10.0),
            2.6,
            p3(
                pal.flowers[if s < 0.0 { 0 } else { 3 }],
                K_PLASTER,
                LM_FORT,
                -1,
            ),
            p3(pal.metal, K_METAL, LM_FORT, -1),
            0.0,
        ));
    }
    // The slide, from the right tower's door down onto the lawn.
    let x0 = 4.8 + tw * 0.5;
    let path: Vec<Vec3> = (0..=8)
        .map(|k| {
            let t = k as f32 / 8.0;
            let y = 5.5 * (1.0 - t).powf(1.35) + 0.35;
            Vec3::new(x0 + 0.9 * t, y, -7.4 + 5.2 * t)
        })
        .collect();
    hall.ink = true;
    chute(
        &mut hall,
        &path,
        1.0,
        p3(hex(0x3B82F6), K_PLASTER, LM_FORT, -1),
    );
    hall.ink = false;
    for k in [2usize, 5] {
        let p = path[k];
        hall.cylinder(Vec3::new(p.x, 0.0, p.z), 0.08, p.y, 6, beam.on(-1));
    }
    // A rope ladder up the left tower.
    let lx = -(4.8 + tw * 0.5);
    for s in [-0.45f32, 0.45] {
        hall.cylinder_axis(
            Vec3::new(lx + s, 0.0, -7.0),
            Vec3::new(0.0, 1.0, -0.17),
            0.035,
            0.035,
            5.2,
            4,
            p3(pal.trunk * 1.5, K_WOOD, LM_FORT, -1),
            false,
        );
    }
    for k in 0..9 {
        let y = 0.4 + k as f32 * 0.55;
        hall.cuboid(
            Vec3::new(lx, y, -7.0 - y * 0.17),
            Vec3::new(0.48, 0.03, 0.05),
            Quat::IDENTITY,
            p3(pal.trunk * 1.2, K_WOOD, LM_FORT, -1),
        );
    }
    let mut fort_regions = vec![ff as u32];
    fort_regions.extend(tower_surfs);
    landmarks.push(Landmark {
        id: LM_FORT,
        regions: fort_regions,
        threshold: 0.42,
        msg: "The play fort is open!",
    });

    // ---- the climbing wall (left) and the ice-cream kiosk (right)
    let mut shops = Builder::default();
    {
        let (c, yaw, w, h) = (Vec3::new(-12.0, 0.0, -2.4), 0.93f32, 8.0f32, 7.0f32);
        let rot = Quat::from_rotation_y(yaw);
        surfaces.push(Surface::new(
            "climb",
            c + rot * Vec3::new(-w * 0.5, h, 0.25),
            rot * Vec3::X,
            -Vec3::Y,
            rot * Vec3::Z,
            w,
            h,
            36.0,
            true,
        ));
        let cs = surfaces.len() as i32 - 1;
        let panel = p3(pal.bakery, K_PLASTER, LM_CLIMB, -1);
        shops.ink = true;
        shops.cuboid_faces(
            c + Vec3::Y * h * 0.5,
            Vec3::new(w * 0.5, h * 0.5, 0.25),
            rot,
            [panel, panel, panel, panel, panel.on(cs), panel],
        );
        shops.ink = false;
        let cw = Wall {
            o: c + rot * Vec3::new(0.0, 0.0, 0.25),
            rot,
        };
        // The frame behind and a platform with a rail on top.
        for s in [-1.0f32, 1.0] {
            shops.cylinder_axis(
                c + rot * Vec3::new(s * (w * 0.5 - 0.3), 0.0, -2.2),
                rot * Vec3::new(0.0, 1.0, 0.37).normalize(),
                0.12,
                0.12,
                h + 0.2,
                6,
                p3(pal.trunk * 1.3, K_WOOD, LM_CLIMB, -1),
                true,
            );
        }
        shops.bevel(
            c + rot * Vec3::new(0.0, h + 0.1, -0.9),
            Vec3::new(w * 0.5, 0.1, 1.2),
            rot,
            0.03,
            p3(pal.trunk * 1.3, K_WOOD, LM_CLIMB, -1),
        );
        for k in 0..6 {
            let x = -w * 0.5 + 0.4 + k as f32 * (w - 0.8) / 5.0;
            shops.cylinder(
                c + rot * Vec3::new(x, h + 0.2, -1.95),
                0.04,
                0.9,
                5,
                p3(pal.metal, K_METAL, LM_CLIMB, -1),
            );
        }
        shops.cuboid(
            c + rot * Vec3::new(0.0, h + 1.1, -1.95),
            Vec3::new(w * 0.5, 0.04, 0.04),
            rot,
            p3(pal.metal, K_METAL, LM_CLIMB, -1),
        );
        // The holds: bright knobs all over it.
        for k in 0..34u32 {
            let h1 = |j: u32| {
                (((k * 97 + j * 31) as f32 * 12.9898).sin() * 43758.545)
                    .fract()
                    .abs()
            };
            let (x, y) = (-w * 0.5 + 0.4 + h1(1) * (w - 0.8), 0.5 + h1(2) * (h - 1.0));
            let col = pal.flowers[(k % 4) as usize].max(Vec3::splat(0.05));
            shops.blob(
                cw.p(x, y, 0.05),
                Vec3::new(0.17, 0.14, 0.1),
                3,
                6,
                0.3,
                3.0,
                p3(col, K_PLASTER, LM_CLIMB, cs),
            );
        }
        landmarks.push(Landmark {
            id: LM_CLIMB,
            regions: vec![cs as u32],
            threshold: 0.55,
            msg: "The climbing wall is ready!",
        });
    }
    {
        let (c, yaw, w, d, h) = (Vec3::new(12.2, 0.0, -2.4), -0.93f32, 8.0f32, 4.5f32, 5.4f32);
        let rot = Quat::from_rotation_y(yaw);
        surfaces.push(Surface::new(
            "kiosk",
            c + rot * Vec3::new(-w * 0.5, h, d * 0.5),
            rot * Vec3::X,
            -Vec3::Y,
            rot * Vec3::Z,
            w,
            h,
            36.0,
            true,
        ));
        let ks = surfaces.len() as i32 - 1;
        let wallp = p3(pal.cafe, K_PLASTER, LM_KIOSK, -1);
        shops.ink = true;
        shops.cuboid_faces(
            c + Vec3::Y * h * 0.5,
            Vec3::new(w * 0.5, h * 0.5, d * 0.5),
            rot,
            [wallp, wallp, wallp, wallp, wallp.on(ks), wallp],
        );
        shops.ink = false;
        let kw = Wall {
            o: c + rot * Vec3::new(0.0, 0.0, d * 0.5),
            rot,
        };
        let trim = p3(pal.trim, K_WOOD, LM_KIOSK, ks);
        blk(
            &mut shops,
            &kw,
            -0.8,
            2.1,
            2.2,
            0.75,
            0.04,
            0.0,
            0.0,
            p3(pal.door * 0.3, K_WOOD, LM_KIOSK, ks),
        );
        blk(&mut shops, &kw, -0.8, 1.3, 2.4, 0.08, 0.4, 0.0, 0.02, trim);
        awning(
            &mut shops, &kw, -3.1, 1.5, 3.15, 1.1, 0.45, pal, LM_KIOSK, ks,
        );
        door(&mut shops, &kw, 2.6, 1.0, 2.3, pal, LM_KIOSK, ks, false);
        moulding(
            &mut shops,
            &kw,
            -w * 0.5,
            w * 0.5,
            h - 0.3,
            &[(0.12, 0.12), (0.24, 0.18)],
            trim,
        );
        // A flat roof with a big cone on it.
        shops.bevel(
            c + Vec3::Y * (h + 0.1),
            Vec3::new(w * 0.5 + 0.2, 0.12, d * 0.5 + 0.2),
            rot,
            0.05,
            p3(pal.trim, K_PLASTER, LM_KIOSK, -1),
        );
        let cone = c + Vec3::Y * (h + 0.2);
        shops.ink = true;
        shops.lathe(
            cone,
            &[(0.0, 0.0), (0.75, 2.1), (0.0, 2.12)],
            14,
            p3(hex(0xE9A34C), K_WOOD, LM_KIOSK, -1),
        );
        shops.sphere(
            cone + Vec3::Y * 2.4,
            Vec3::new(0.8, 0.62, 0.8),
            6,
            12,
            p3(hex(0xFFF1C9), K_PLASTER, LM_KIOSK, -1),
        );
        shops.sphere(
            cone + Vec3::Y * 3.05,
            Vec3::new(0.6, 0.5, 0.6),
            6,
            12,
            p3(hex(0x8B5A2B), K_PLASTER, LM_KIOSK, -1),
        );
        shops.ink = false;
        shops.sphere(
            cone + Vec3::Y * 3.6,
            Vec3::splat(0.15),
            3,
            6,
            p3(hex(0xE11D48), K_PLASTER, LM_KIOSK, -1),
        );
        landmarks.push(Landmark {
            id: LM_KIOSK,
            regions: vec![ks as u32],
            threshold: 0.55,
            msg: "Ice creams for everyone!",
        });
    }

    // ---- town houses beyond the hedges, hills behind
    let mut houses = Builder::default();
    let mut houses_lod = Builder::default();
    let spots = [
        (Vec3::new(-20.0, 0.0, -24.0), 0.2, 7.0, 6.0, 10.0),
        (Vec3::new(-11.5, 0.0, -25.0), 0.0, 7.0, 6.0, 12.0),
        (Vec3::new(-3.0, 0.0, -27.0), 0.0, 7.0, 6.0, 9.0),
        (Vec3::new(6.0, 0.0, -26.0), 0.0, 8.0, 6.0, 11.5),
        (Vec3::new(15.0, 0.0, -24.5), -0.15, 7.0, 6.0, 9.5),
        (Vec3::new(22.5, 0.0, -14.0), -0.7, 6.0, 6.0, 8.0),
        (Vec3::new(-22.5, 0.0, -14.0), 0.7, 6.0, 6.0, 8.5),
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
        (-42.0, -72.0, 24.0),
        (2.0, -86.0, 32.0),
        (44.0, -74.0, 24.0),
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

    // ---- the playground: merry-go-round, swings, trees, hedges, benches
    let mut plaza = Builder::default();
    let iron = p3(pal.metal, K_METAL, LM_TOWN, -1);
    // The merry-go-round's base stays; its top turns.
    plaza.lathe(
        ROUNDABOUT,
        &[(0.0, 0.0), (0.5, 0.0), (0.5, 0.15), (0.0, 0.15)],
        12,
        iron,
    );
    let mut spin = Builder::default();
    let cols = [
        hex(0xEF4444),
        hex(0xFACC15),
        hex(0x3B82F6),
        hex(0x22C55E),
        hex(0xA855F7),
        hex(0xF97316),
    ];
    spin.ink = true;
    spin.lathe(
        ROUNDABOUT,
        &[
            (0.0, 0.18),
            (2.0, 0.18),
            (2.05, 0.28),
            (2.0, 0.38),
            (0.0, 0.38),
        ],
        24,
        p3(hex(0xFDE68A), K_PLASTER, LM_ROUNDABOUT, -1),
    );
    spin.ink = false;
    for k in 0..6 {
        let a = k as f32 / 6.0 * TAU;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        let col = p3(cols[k], K_PLASTER, LM_ROUNDABOUT, -1);
        // A coloured wedge of the deck, a hand rail post and its bar.
        let d2 = Vec3::new((a + TAU / 6.0).cos(), 0.0, (a + TAU / 6.0).sin());
        spin.poly(
            &[
                ROUNDABOUT + Vec3::Y * 0.39,
                ROUNDABOUT + d2 * 1.95 + Vec3::Y * 0.39,
                ROUNDABOUT + d * 1.95 + Vec3::Y * 0.39,
            ],
            col,
        );
        spin.cylinder(ROUNDABOUT + d * 1.7 + Vec3::Y * 0.38, 0.05, 0.9, 6, col);
        spin.cylinder_axis(
            ROUNDABOUT + d * 1.7 + Vec3::Y * 1.28,
            (ROUNDABOUT + Vec3::Y * 2.0 - (ROUNDABOUT + d * 1.7 + Vec3::Y * 1.28)).normalize(),
            0.04,
            0.04,
            1.9,
            5,
            col,
            false,
        );
    }
    spin.cylinder(
        ROUNDABOUT + Vec3::Y * 0.38,
        0.12,
        1.9,
        8,
        p3(pal.metal, K_METAL, LM_ROUNDABOUT, -1),
    );
    spin.ink = true;
    spin.lathe(
        ROUNDABOUT + Vec3::Y * 2.25,
        &[(0.0, 0.0), (1.2, 0.0), (1.2, 0.08), (0.0, 0.75)],
        12,
        p3(hex(0xEF4444), K_ROOF, LM_ROUNDABOUT, -1),
    );
    spin.ink = false;
    movers.push(Mover {
        lm: LM_ROUNDABOUT,
        b: spin,
        pivot: ROUNDABOUT,
        motion: Motion::Spin {
            axis: Vec3::Y,
            speed: 1.1,
        },
        appear: false,
    });
    for i in 0..8 {
        let a = i as f32 / 8.0 * TAU + 0.2;
        flowers.push((
            ROUNDABOUT + Vec3::new(a.cos() * 2.9, 0.02, a.sin() * 2.9),
            LM_ROUNDABOUT,
            1.0,
        ));
    }
    landmarks.push(Landmark {
        id: LM_ROUNDABOUT,
        regions: vec![REGION_PATCH],
        threshold: 0.4,
        msg: "The merry-go-round is spinning!",
    });
    // The swing set: an A-frame each end, a bar, two seats on chains.
    let frame = p3(hex(0x2563EB), K_METAL, LM_SWINGS, -1);
    let (half, top) = (2.1f32, 3.0f32);
    plaza.ink = true;
    for s in [-1.0f32, 1.0] {
        for f in [-1.0f32, 1.0] {
            let foot = SWINGS + Vec3::new(s * half, 0.0, f * 0.9);
            let head = SWINGS + Vec3::new(s * half, top, 0.0);
            plaza.cylinder_axis(
                foot,
                (head - foot).normalize(),
                0.08,
                0.08,
                foot.distance(head),
                6,
                frame,
                false,
            );
        }
    }
    plaza.cylinder_axis(
        SWINGS + Vec3::new(-half - 0.1, top, 0.0),
        Vec3::X,
        0.1,
        0.1,
        half * 2.0 + 0.2,
        8,
        frame,
        true,
    );
    plaza.ink = false;
    for (k, x) in [-0.9f32, 0.9].iter().enumerate() {
        let pivot = SWINGS + Vec3::new(*x, top, 0.0);
        let mut seat = Builder::default();
        let chain = p3(pal.metal, K_METAL, LM_SWINGS, -1);
        for dx in [-0.3f32, 0.3] {
            seat.cylinder_axis(
                pivot + Vec3::new(dx, -2.45, 0.0),
                Vec3::Y,
                0.025,
                0.025,
                2.45,
                4,
                chain,
                false,
            );
        }
        seat.bevel(
            pivot + Vec3::new(0.0, -2.5, 0.0),
            Vec3::new(0.38, 0.05, 0.2),
            Quat::IDENTITY,
            0.02,
            p3(cols[k * 3], K_PLASTER, LM_SWINGS, -1),
        );
        movers.push(Mover {
            lm: LM_SWINGS,
            b: seat,
            pivot,
            motion: Motion::Swing {
                axis: Vec3::X,
                amp: 0.5,
                freq: 0.45,
                phase: k as f32 * 1.6,
            },
            appear: false,
        });
    }
    for i in 0..6 {
        let a = i as f32 / 6.0 * TAU + 0.5;
        flowers.push((
            SWINGS + Vec3::new(a.cos() * 3.2, 0.02, a.sin() * 2.4),
            LM_SWINGS,
            1.0,
        ));
    }
    landmarks.push(Landmark {
        id: LM_SWINGS,
        regions: vec![REGION_PATCH + 1],
        threshold: 0.4,
        msg: "The swings are swinging!",
    });
    // Trees, hedges, benches, lamps.
    for (k, (x, z, sc)) in [
        (-8.6f32, -7.6f32, 1.1f32),
        (8.8, -8.0, 1.15),
        (-11.2, 5.0, 0.95),
        (11.0, 4.6, 1.0),
        (-2.6, -11.5, 0.9),
    ]
    .iter()
    .enumerate()
    {
        tree(
            &mut plaza,
            Vec3::new(*x, 0.0, *z),
            *sc,
            pal,
            k as f32 * 2.3 + 0.7,
            LM_TOWN,
        );
    }
    for (x0, x1, z) in [(-14.0f32, -6.4f32, -11.4f32), (6.4, 14.0, -11.4)] {
        let n = ((x1 - x0) / 1.6) as i32;
        for k in 0..n {
            let x = x0 + (k as f32 + 0.5) * (x1 - x0) / n as f32;
            plaza.blob(
                Vec3::new(x, 0.55, z),
                Vec3::new(1.0, 0.7, 0.65),
                4,
                9,
                0.25,
                2.5,
                p3(pal.leaf * 0.75, K_LEAF, LM_TOWN, -1),
            );
        }
    }
    for x in [-3.0f32, 3.0] {
        lamp(&mut plaza, Vec3::new(x, 0.0, -5.0), pal, LM_FORT);
    }
    bench(
        &mut plaza,
        Vec3::new(-2.6, 0.0, 4.4),
        FRAC_PI_2 * 0.0 + std::f32::consts::PI,
        pal,
        LM_FORT,
    );
    bench(&mut plaza, Vec3::new(10.2, 0.0, -6.4), -0.6, pal, LM_KIOSK);
    for (x, z) in [(-1.9f32, -6.6f32), (1.9, -6.6)] {
        plaza.lathe(
            Vec3::new(x, 0.0, z),
            &[(0.0, 0.0), (0.4, 0.0), (0.45, 0.5), (0.0, 0.5)],
            10,
            p3(pal.stone, K_STONE, LM_FORT, -1),
        );
        flowers.push((Vec3::new(x, 0.5, z), LM_FORT, 1.0));
    }

    // ---- party flags: from the towers out to the climbing wall and kiosk
    let mut bunting = Builder::default();
    let lines = [
        (Vec3::new(-6.4, th + 0.5, -7.7), Vec3::new(-10.0, 6.6, -0.6)),
        (Vec3::new(6.4, th + 0.5, -7.7), Vec3::new(10.2, 5.4, -0.6)),
        (
            Vec3::new(-6.4, th - 0.4, -7.6),
            Vec3::new(6.4, th - 0.4, -7.6),
        ),
    ];
    flags(&mut bunting, &lines, &pal.flowers, 1.0, LM_FLAGS);
    landmarks.push(Landmark {
        id: LM_FLAGS,
        regions: vec![],
        threshold: 0.3,
        msg: "Party flags are up!",
    });

    let g = surfaces[0].clone();
    let regions = vec![
        Town::plaza_part(&g, PLAZA_HALF, PLAZA_FRONT),
        Town::patch(&g, REGION_PATCH, ROUNDABOUT, 3.6),
        Town::patch(&g, REGION_PATCH + 1, SWINGS, 3.6),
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
        fountain: None,
        movers,
    }
}
