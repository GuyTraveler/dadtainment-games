//! The modelled props (the canoe, the paddle, the felling axe, the log
//! halves, the ferro rod and striker, the waterfall sheet), the same meshes
//! the game's look was designed with (made by this project's procedural
//! generators). They're read from small OBJ files compiled into the
//! module: positions, optional uvs, triangles.

use dadtainment_sdk::Color;
use dadtainment_sdk::scene3d::{Mesh3, Vec3};

use crate::mesh::fix;

pub const CANOE_HULL: &str = include_str!("../models/canoe_hull.obj");
pub const CANOE_WOOD: &str = include_str!("../models/canoe_wood.obj");
pub const PADDLE: &str = include_str!("../models/paddle.obj");
pub const AXE_HANDLE: &str = include_str!("../models/axe_handle.obj");
pub const AXE_HEAD: &str = include_str!("../models/axe_head.obj");
pub const AXE_EDGE: &str = include_str!("../models/axe_edge.obj");
pub const HALF_BARK: &str = include_str!("../models/half_bark.obj");
pub const HALF_FACE: &str = include_str!("../models/half_face.obj");
pub const HALF_ENDS: &str = include_str!("../models/half_ends.obj");
pub const FERRO_ROD: &str = include_str!("../models/ferro_rod.obj");
pub const STRIKER: &str = include_str!("../models/striker.obj");
pub const FALL_SHEET: &str = include_str!("../models/fall_sheet.obj");

/// Reads an OBJ (v, vt, f with 1-based indices, `a`, `a/b` or `a/b/c`),
/// flat-shaded (each triangle its own vertices) when `flat`, else smooth,
/// every vertex coloured `c`.
pub fn load(src: &str, c: Color, flat: bool) -> Mesh3 {
    let mut vs: Vec<Vec3> = Vec::new();
    let mut ts: Vec<[f32; 2]> = Vec::new();
    let mut faces: Vec<[(usize, Option<usize>); 3]> = Vec::new();
    for line in src.lines() {
        let mut it = line.split_whitespace();
        match it.next() {
            Some("v") => {
                let p: Vec<f32> = it.take(3).filter_map(|x| x.parse().ok()).collect();
                if p.len() == 3 {
                    vs.push(Vec3::new(p[0], p[1], p[2]));
                }
            }
            Some("vt") => {
                let p: Vec<f32> = it.take(2).filter_map(|x| x.parse().ok()).collect();
                if p.len() == 2 {
                    ts.push([p[0], 1.0 - p[1]]);
                }
            }
            Some("f") => {
                let idx: Vec<(usize, Option<usize>)> = it
                    .filter_map(|w| {
                        let mut parts = w.split('/');
                        let v = parts.next()?.parse::<usize>().ok()?;
                        let t = parts.next().and_then(|t| t.parse::<usize>().ok());
                        Some((v - 1, t.map(|t| t - 1)))
                    })
                    .collect();
                // (A polygon as a fan.)
                for k in 1..idx.len().saturating_sub(1) {
                    faces.push([idx[0], idx[k], idx[k + 1]]);
                }
            }
            _ => {}
        }
    }
    let mut m = Mesh3::new();
    if flat {
        for f in &faces {
            let p = f.map(|(v, _)| vs.get(v).copied().unwrap_or(Vec3::ZERO));
            let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(Vec3::Y);
            let b = m.pos.len() as u32;
            for (k, (_, t)) in f.iter().enumerate() {
                let uv = t
                    .and_then(|t| ts.get(t))
                    .map(|u| dadtainment_sdk::Vec2::new(u[0], u[1]));
                m.vertex(p[k], n, uv, Some(c));
            }
            m.tri(b, b + 1, b + 2);
        }
    } else {
        // Smooth: one vertex per (position, uv) pair.
        let mut seen: std::collections::HashMap<(usize, Option<usize>), u32> =
            std::collections::HashMap::new();
        for f in &faces {
            let mut ids = [0u32; 3];
            for (k, key) in f.iter().enumerate() {
                ids[k] = *seen.entry(*key).or_insert_with(|| {
                    let uv = key
                        .1
                        .and_then(|t| ts.get(t))
                        .map(|u| dadtainment_sdk::Vec2::new(u[0], u[1]));
                    m.vertex(
                        vs.get(key.0).copied().unwrap_or(Vec3::ZERO),
                        Vec3::Y,
                        uv,
                        Some(c),
                    )
                });
            }
            m.tri(ids[0], ids[1], ids[2]);
        }
        m.compute_normals();
    }
    fix(m, c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_model_reads_whole() {
        for (name, src) in [
            ("hull", CANOE_HULL),
            ("wood", CANOE_WOOD),
            ("paddle", PADDLE),
            ("handle", AXE_HANDLE),
            ("head", AXE_HEAD),
            ("edge", AXE_EDGE),
            ("bark", HALF_BARK),
            ("face", HALF_FACE),
            ("ends", HALF_ENDS),
            ("rod", FERRO_ROD),
            ("striker", STRIKER),
            ("fall", FALL_SHEET),
        ] {
            for flat in [true, false] {
                let m = load(src, Color::WHITE, flat);
                assert!(!m.idx.is_empty(), "{name}");
                assert!(m.idx.iter().all(|&i| (i as usize) < m.pos.len()), "{name}");
                assert!(
                    m.pos
                        .iter()
                        .chain(m.nrm.iter())
                        .all(|p| p.iter().all(|v| v.is_finite())),
                    "{name}"
                );
                assert_eq!(m.uv.len(), m.pos.len());
            }
        }
        // The canoe: 4.6 m long, bow towards -Z.
        let hull = load(CANOE_HULL, Color::WHITE, false);
        let (lo, hi) = hull
            .pos
            .iter()
            .fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[2]), b.max(p[2])));
        assert!((hi - lo - 4.6).abs() < 0.1, "{lo}..{hi}");
    }
}
