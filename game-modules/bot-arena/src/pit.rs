//! The steel pit (Pit Lights), built once: the floor, kerb,
//! polycarbonate walls, the drivers' platforms, the lighting truss with its
//! haze shafts, the crowd as dark silhouettes in the haze, and the lights.
//! `World::apply_tier` switches the costly parts.

use crate::geo::*;
use crate::set::{Set, beam, crowd, lamp, truss, walls};
use crate::shaders;
use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{
    Alpha, Fog, Grade, Light, MaterialId, Mesh3, Quat, ShaderMat, ShaderSrc, Tf3, Vec3,
};
use dadtainment_sdk::{Color, Ctx, Node};

const V: fn(f32, f32, f32) -> Vec3 = Vec3::new;

/// The pit's half size (m): the kerb's inner face.
pub const PIT_HALF: f32 = 5.5;
/// The truss height.
pub const RIG_Y: f32 = 7.5;

/// What the tiers switch.
pub struct Pit {
    pub metal: MaterialId,
    pub floor: MaterialId,
    pub crowd_full: Node,
    pub crowd_lite: Node,
    /// Haze shafts: the four signature ones first (always shown).
    pub beams: Vec<Node>,
    /// Each shaft's material and its Pit Lights colour (recoloured by the
    /// look, faded for the finish).
    pub beam_mats: Vec<(MaterialId, [f32; 4])>,
    pub spots: Vec<Node>,
    pub sun: Node,
    pub tris_static: usize,
    pub tris_crowd: [usize; 2],
}

/// The arena's lighting look: a light-rig and floor-tint swap on the same
/// pit (no new geometry, no new phone cost). Pit Lights for the opening
/// bouts; Foundry (warm sodium light, a scorched floor, sparks raining
/// from the rig) for the final bout, as the style study recommended.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    pub ambient: [f32; 3],
    pub fog: [f32; 3],
    pub gain: [f32; 3],
    pub saturation: f32,
    pub sun: [f32; 3],
    /// The corner spots (and the floor's light pools).
    pub spot: [f32; 3],
    /// The centre spot.
    pub top: [f32; 3],
    /// Floor params 1 (plate tone, scuffs), 2 (dust rgb, dust), 9 (skids,
    /// scorch, oil, puddles).
    pub floor1: [f32; 4],
    pub floor2: [f32; 4],
    pub floor9: [f32; 4],
    /// The haze shafts' tint (times each shaft's own colour).
    pub beam: [f32; 3],
    /// Sparks raining from the rig.
    pub rain: bool,
}

pub const PIT_LIGHTS: Look = Look {
    ambient: [0.55, 0.6, 0.7],
    fog: [0.05, 0.055, 0.065],
    gain: [1.02, 1.0, 0.97],
    saturation: 0.85,
    sun: [1.0, 0.96, 0.9],
    spot: [1.0, 0.95, 0.88],
    top: [0.85, 0.9, 1.0],
    floor1: [0.17, 0.17, 0.18, 0.28],
    floor2: [0.3, 0.28, 0.26, 0.08],
    floor9: [0.7, 0.5, 0.35, 0.0],
    beam: [1.0, 1.0, 1.0],
    rain: false,
};

pub const FOUNDRY: Look = Look {
    ambient: [0.6, 0.55, 0.52],
    fog: [0.062, 0.048, 0.038],
    gain: [1.04, 0.99, 0.93],
    saturation: 0.9,
    sun: [1.0, 0.88, 0.74],
    spot: [1.0, 0.7, 0.4],
    top: [1.0, 0.8, 0.58],
    floor1: [0.165, 0.16, 0.155, 0.32],
    floor2: [0.28, 0.24, 0.2, 0.1],
    floor9: [0.75, 0.85, 0.3, 0.0],
    beam: [1.0, 0.7, 0.42],
    rain: true,
};

/// The rig's real spot lights in a look's colours (the best tier only).
pub fn spots(ctx: &mut Ctx, look: &Look) -> Vec<Node> {
    let h = PIT_HALF;
    let ry = RIG_Y;
    let [r, g, b] = look.spot;
    let mut spots = Vec::new();
    for (x, z) in [(-h, -h), (h, -h), (-h, h), (h, h)] {
        let l = Light::spot(c(r, g, b), 850_000.0, 40.0, 24.0 * 0.6, 24.0);
        spots.push(ctx.light3d(
            &l,
            None,
            Tf3::at(x, ry - 0.45, z).looking_at(V(x * 0.25, 0.0, z * 0.25)),
        ));
    }
    let [r, g, b] = look.top;
    let l = Light::spot(c(r, g, b), 600_000.0, 40.0, 34.0 * 0.6, 34.0);
    spots.push(ctx.light3d(&l, None, Tf3::at(0.0, ry, 0.0).looking_at(V(0.0, 0.0, 0.0))));
    spots
}

/// The scene-wide part of a look: ambient, fog and grade.
pub fn atmosphere(ctx: &mut Ctx, look: &Look) {
    let [r, g, b] = look.ambient;
    ctx.ambient3d(c(r, g, b), 50.0);
    let [r, g, b] = look.fog;
    ctx.fog3d(
        &Fog::Linear {
            color: c(r, g, b),
            start: 7.0,
            end: 24.0,
        },
        None,
    );
    let [r, g, b] = look.gain;
    ctx.grade3d(&Grade {
        lift: V(0.0, 0.005, 0.012),
        gamma: Vec3::ONE,
        gain: V(r, g, b),
        contrast: 1.12,
        saturation: look.saturation,
        vignette: 0.4,
        vignette_softness: 0.55,
        tint: Vec3::ONE,
    });
}

/// The ground slab of `geometry` (60 m square, 0.1 m thick, its top 1 cm
/// under the floor) less the square under the floor, out to `inner` from
/// the middle: four boxes.
pub fn ground_ring(inner: f32) -> G {
    let (outer, y, t) = (30.0, -0.06, 0.1);
    let mid = (inner + outer) * 0.5;
    let wide = outer - inner;
    let concrete = m(CONCRETE, srgb(0.12, 0.12, 0.12));
    let mut g = G::new();
    for s in [-1.0f32, 1.0] {
        g.cbox(V(0.0, y, s * mid), V(2.0 * outer, t, wide), 0.0, concrete);
        g.cbox(V(s * mid, y, 0.0), V(wide, t, 2.0 * inner), 0.0, concrete);
    }
    g
}

fn c(r: f32, g: f32, b: f32) -> Color {
    Color::srgb(r, g, b)
}

/// The floor's parameters; `pools` is how strong the baked light pools
/// are (they stand in for the spot lights on the phone tiers).
pub fn floor_params(pools: f32) -> [[f32; 4]; 12] {
    let h = PIT_HALF;
    let mut p = [[0.0; 4]; 12];
    p[0] = [0.0, 1.22, h, 0.0];
    p[1] = [0.17, 0.17, 0.18, 0.28];
    p[2] = [0.3, 0.28, 0.26, 0.08];
    p[3] = [1.0, 0.95, 0.88, pools];
    p[4] = [-2.5, -2.5, 2.4, 1.0];
    p[5] = [2.5, -2.5, 2.4, 1.0];
    p[6] = [-2.5, 2.5, 2.4, 1.0];
    p[7] = [2.5, 2.5, 2.4, 1.0];
    p[8] = [0.35, 0.0, 0.0, 0.0];
    p[9] = [0.7, 0.5, 0.35, 0.0];
    p[11] = [0.75, 0.73, 0.68, 0.5];
    p
}

/// The pit's meshes (no GPU work): the lit set, the background, the
/// glass, the haze shafts, and the full and light crowds.
pub fn geometry() -> (Set, G, G) {
    let h = PIT_HALF;
    let mut s = Set::new();
    let post = m(PAINT, srgb(0.13, 0.13, 0.14));
    walls(
        &mut s,
        h,
        2.6,
        post,
        m(HAZARD, srgb(1.0, 1.0, 1.0)),
        m(STEEL, srgb(0.35, 0.35, 0.37)),
    );
    s.bg.cbox(
        V(0.0, -0.06, 0.0),
        V(60.0, 0.1, 60.0),
        0.0,
        m(CONCRETE, srgb(0.12, 0.12, 0.12)),
    );
    // The drivers' platforms: a steel deck each side, behind the glass.
    for sx in [-1.0f32, 1.0] {
        s.world.cbox(
            V(sx * 2.4, 0.2, sx * (h + 1.0)),
            V(1.6, 0.4, 1.2),
            0.03,
            m(TREAD, srgb(0.4, 0.4, 0.42)),
        );
        s.world.cbox(
            V(sx * 2.4, 0.9, sx * (h + 1.55)),
            V(1.6, 0.06, 0.06),
            0.01,
            m(HAZARD, srgb(1.0, 1.0, 1.0)),
        );
    }
    let chord = m(PAINT, srgb(0.1, 0.1, 0.11));
    let ry = RIG_Y;
    for (a, b) in [
        (V(-h, ry, -h), V(h, ry, -h)),
        (V(-h, ry, h), V(h, ry, h)),
        (V(-h, ry, -h), V(-h, ry, h)),
        (V(h, ry, -h), V(h, ry, h)),
    ] {
        truss(&mut s.world, a, b, 0.4, chord);
    }
    let lens = m(LED, srgb(1.0, 0.95, 0.85));
    let can = m(PAINT, srgb(0.08, 0.08, 0.08));
    for (x, z) in [(-1.6f32, -1.6f32), (1.6, -1.6), (-1.6, 1.6), (1.6, 1.6)] {
        let at = V(x, ry + 0.6, z);
        s.world
            .rod(V(x, ry + 0.75, z), V(x, ry + 2.5, z), 0.03, 6, chord);
        lamp(&mut s.world, at, V(x * 1.1, 0.0, z * 1.1), can, lens, 0.3);
        beam(
            &mut s,
            at,
            V(x * 0.1, -1.0, z * 0.1),
            ry + 0.6,
            0.25,
            1.9,
            [0.9, 0.93, 1.0, 0.07],
        );
    }
    truss(
        &mut s.world,
        V(-1.6, ry + 0.75, -1.6),
        V(1.6, ry + 0.75, -1.6),
        0.3,
        chord,
    );
    truss(
        &mut s.world,
        V(-1.6, ry + 0.75, 1.6),
        V(1.6, ry + 0.75, 1.6),
        0.3,
        chord,
    );
    for (x, z) in [
        (-h, -h),
        (h, -h),
        (-h, h),
        (h, h),
        (0.0, -h),
        (0.0, h),
        (-h, 0.0),
        (h, 0.0),
    ] {
        let at = V(x, ry - 0.45, z);
        let tgt = V(x * 0.4, 0.0, z * 0.4);
        lamp(&mut s.world, at, tgt, can, lens, 0.16);
        beam(
            &mut s,
            at,
            tgt - at,
            (tgt - at).length(),
            0.12,
            1.6,
            [1.0, 0.95, 0.85, 0.09],
        );
    }
    for side in 0..4 {
        let rot = Quat::from_rotation_y(side as f32 * std::f32::consts::FRAC_PI_2);
        for x in [-3.6f32, -1.8, 1.8, 3.6] {
            let at = rot * V(x, ry - 0.45, h);
            let tgt = rot * V(x * 0.3, 0.0, 1.2);
            lamp(&mut s.world, at, tgt, can, lens, 0.13);
        }
    }
    // The crowd: a full house, and a lighter one for the phone tiers.
    let seat = m(PAINT, srgb(0.06, 0.06, 0.065));
    let clothes = [
        m(FLAT, srgb(0.06, 0.06, 0.07)),
        m(FLAT, srgb(0.1, 0.07, 0.06)),
        m(FLAT, srgb(0.05, 0.07, 0.1)),
        m(FLAT, srgb(0.11, 0.11, 0.1)),
        m(FLAT, srgb(0.14, 0.12, 0.09)),
        m(FLAT, srgb(0.08, 0.1, 0.08)),
        m(FLAT, srgb(0.17, 0.17, 0.16)),
    ];
    let skin = [
        m(FLAT, srgb(0.16, 0.13, 0.11)),
        m(FLAT, srgb(0.11, 0.09, 0.07)),
        m(FLAT, srgb(0.2, 0.16, 0.14)),
        m(FLAT, srgb(0.07, 0.06, 0.05)),
    ];
    let team = [
        m(PAINT, srgb(0.62, 0.13, 0.1)),
        m(PAINT, srgb(0.12, 0.26, 0.6)),
        m(PAINT, srgb(0.72, 0.46, 0.1)),
    ];
    let glow = m(LED, srgb(0.75, 0.82, 1.0));
    let mut full = G::new();
    let mut rng = Rng(0x2545_f491);
    crowd(
        &mut full,
        &mut rng,
        h,
        5,
        &[0, 1, 2, 3],
        seat,
        &clothes,
        &skin,
        glow,
        &team,
        false,
    );
    let mut lite = G::new();
    let mut rng = Rng(0x2545_f491);
    crowd(
        &mut lite,
        &mut rng,
        h,
        2,
        &[0, 1, 2, 3],
        seat,
        &clothes,
        &skin,
        glow,
        &team,
        true,
    );
    (s, full, lite)
}

/// Builds the whole pit and its lights.
pub fn build(ctx: &mut Ctx) -> Pit {
    atmosphere(ctx, &PIT_LIGHTS);
    let mut sl = Light::sun(c(1.0, 0.96, 0.9), 1200.0, 1);
    sl.shadow_distance = 22.0;
    let sun = ctx.light3d(&sl, None, Tf3::looking_dir(V(-0.25, -1.0, -0.3)));
    let h = PIT_HALF;
    let (mut s, full, lite) = geometry();
    // Materials and nodes.
    let metal_p = [
        [0.7, 0.15, 0.25, 0.0],
        [0.32, 0.3, 0.28, 3.0],
        [0.6, 0.0, 0.45, 0.25],
        [0.42, 0.18, 0.07, 0.0],
    ];
    let metal = ctx.shader_material(&ShaderMat {
        params: &metal_p,
        ..ShaderMat::new(ShaderSrc::Inline(shaders::METAL))
    });
    let tris_static = s.world.tris() + s.bg.tris();
    let recv = op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW;
    let wm = ctx.mesh3d(&std::mem::take(&mut s.world).build());
    ctx.spawn3d(Some(wm), Some(metal), None, Tf3::IDENTITY);
    let bm = ctx.mesh3d(&std::mem::take(&mut s.bg).build());
    let phone = ctx.phone();
    let slab = ctx.spawn3d_with(Some(bm), Some(metal), None, Tf3::IDENTITY, recv, 1);
    if phone {
        // The ground slab runs under the whole floor, where the floor hides
        // it, yet the GPU shaded both there (the S10e: +4.9 fps without the
        // slab). The phone draws it as a ring round the floor instead; the
        // desktop keeps the one slab (its noise pattern stays as it was).
        ctx.set_visible(slab, false);
        let rm = ctx.mesh3d(&ground_ring(h + 0.2 - 0.1).build());
        ctx.spawn3d_with(Some(rm), Some(metal), None, Tf3::IDENTITY, recv, 1);
    }
    let tris_crowd = [full.tris(), lite.tris()];
    let fm = ctx.mesh3d(&full.build());
    let crowd_full = ctx.spawn3d_with(Some(fm), Some(metal), None, Tf3::IDENTITY, recv, 1);
    let lm = ctx.mesh3d(&lite.build());
    let crowd_lite = ctx.spawn3d_with(Some(lm), Some(metal), None, Tf3::IDENTITY, recv, 1);
    ctx.set_visible(crowd_lite, false);
    let floor_p = floor_params(0.2);
    let floor = ctx.shader_material(&ShaderMat {
        params: &floor_p,
        ..ShaderMat::new(ShaderSrc::Inline(shaders::FLOOR))
    });
    let fmesh = ctx.mesh3d(&Mesh3::plane(2.0 * h + 0.4, 2.0 * h + 0.4));
    ctx.spawn3d_with(Some(fmesh), Some(floor), None, Tf3::IDENTITY, recv, 1);
    let glass_p = [[0.6, 0.7, 0.75, 0.08], [0.4, 0.35, 0.3, 0.4]];
    let glass = ctx.shader_material(&ShaderMat {
        alpha: Alpha::Blend,
        double_sided: true,
        depth_write: false,
        params: &glass_p,
        ..ShaderMat::new(ShaderSrc::Inline(shaders::GLASS))
    });
    let gm = ctx.mesh3d(&std::mem::take(&mut s.glass).build());
    ctx.spawn3d_with(
        Some(gm),
        Some(glass),
        None,
        Tf3::IDENTITY,
        op::NODEF_VISIBLE,
        1,
    );
    let mut beams = Vec::new();
    let mut beam_mats = Vec::new();
    for (g, p) in std::mem::take(&mut s.beams) {
        let mat = ctx.shader_material(&ShaderMat {
            alpha: Alpha::Add,
            double_sided: true,
            depth_write: false,
            params: &[p],
            ..ShaderMat::new(ShaderSrc::Inline(shaders::BEAM))
        });
        let mm = ctx.mesh3d(&g.build());
        beams.push(ctx.spawn3d_with(
            Some(mm),
            Some(mat),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        ));
        beam_mats.push((mat, p));
    }
    // The rig's real spot lights (the best tier only; the floor's light
    // pools stand in for them on the phones).
    let spots = spots(ctx, &PIT_LIGHTS);
    Pit {
        metal,
        floor,
        crowd_full,
        crowd_lite,
        beams,
        beam_mats,
        spots,
        sun,
        tris_static,
        tris_crowd,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The phone budget: at Medium and below a view
    /// draws the light crowd; split at Medium draws two views, which must
    /// fit 100k triangles a frame with both machines.
    #[test]
    fn the_pit_fits_the_phone_budget() {
        let (s, full, lite) = geometry();
        let set = s.world.tris() + s.bg.tris();
        let beams: usize = s.beams.iter().map(|(g, _)| g.tris()).sum();
        println!(
            "pit {set}, glass {}, beams {beams}, crowd full {}, light {}",
            s.glass.tris(),
            full.tris(),
            lite.tris()
        );
        let machines = 2 * 6_000;
        let view = set + lite.tris() + s.glass.tris() + beams + machines;
        assert!(2 * view <= 100_000, "split at Medium: {} a frame", 2 * view);
        assert!(
            set + full.tris() + machines <= 130_000,
            "desktop High: {}",
            set + full.tris()
        );
    }
}
