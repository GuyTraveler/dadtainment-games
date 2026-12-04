#![allow(dead_code)]
//! The game's WGSL. One material ("METAL") draws every opaque surface by
//! the material id in uv1.x; the floor, glass, beams, sparks, smoke, sky
//! and rain have their own.

/// Params: 0 (wear, rust, dirt, wet); 1 (dust rgb, emissive gain);
/// 2 (scratches, frost, paint gloss, grime darkening); 3 (rust rgb, -).
pub const METAL: &str = r#"
fn fbm(p: vec3<f32>) -> f32 {
    return dad_noise3(p) * 0.5 + dad_noise3(p * 2.03 + 1.7) * 0.3 + dad_noise3(p * 4.11 + 3.1) * 0.2;
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    var s = dad_surface(f);
    let mat = floor(f.uv1.x + 0.5);
    let edge = f.uv1.y;
    let base = f.color.rgb;
    let seed = f.color.a * 37.0;
    let uv = f.uv;
    let P0 = dad_param(0u);
    let P1 = dad_param(1u);
    let P2 = dad_param(2u);
    let rustc = dad_param(3u).rgb;
    let q = vec3<f32>(uv * 5.0, seed);
    let nA = fbm(q);
    let nB = fbm(q * 2.7 + vec3<f32>(5.2, 1.3, 0.0));
    let nF = dad_noise3(vec3<f32>(uv * 38.0, seed + 2.0));
    var col = base;
    var rough = 0.5;
    var metal = 0.0;
    var emit = vec3<f32>(0.0);
    let steel = vec3<f32>(0.56, 0.56, 0.57);
    let up = f.world_normal.y;
    // Scratches: thin directional streaks in face space.
    let sc = smoothstep(0.78, 0.9, dad_noise3(vec3<f32>(uv.x * 1.5 + nA * 2.0, uv.y * 70.0, seed))) * P2.x;
    if (mat < 0.5 || mat == 5.0) {
        // Painted steel: chips to bare metal at edges and in noise, scuffs, dirt.
        col = base * (0.88 + 0.22 * nA);
        rough = mix(0.62, 0.32, P2.z) + 0.12 * nB;
        let nC = fbm(vec3<f32>(uv * 16.0, seed + 3.0));
        let chipm = nC * 0.75 + nB * 0.25 + edge * 0.55 * P0.x + nF * 0.1;
        let chip = smoothstep(0.86 - 0.18 * P0.x, 0.9 - 0.18 * P0.x, chipm) * step(0.01, P0.x);
        let primer = vec3<f32>(0.3, 0.27, 0.24);
        let under = mix(primer, steel, smoothstep(0.92, 0.97, chipm));
        col = mix(col, under, chip);
        metal = chip * smoothstep(0.92, 0.97, chipm);
        rough = mix(rough, 0.38, chip);
        col = mix(col, steel * 1.15, sc * (1.0 - chip));
        // Rust weeping out of chips.
        let rw = smoothstep(0.55, 0.85, nA) * chip * P0.y;
        col = mix(col, rustc, clamp(rw * 1.5, 0.0, 1.0));
    } else if (mat == 1.0 || mat == 12.0) {
        // Brushed steel; tread plate adds a diamond pattern.
        let br = dad_noise3(vec3<f32>(uv.x * 0.8, uv.y * 90.0, seed)) * 0.6 + nA * 0.4;
        col = base * (0.8 + 0.35 * br);
        metal = 1.0;
        rough = 0.28 + 0.22 * br + 0.15 * nB - 0.12 * edge;
        if (mat == 12.0) {
            let g = uv * 9.0;
            let cell = fract(g) - 0.5;
            let alt = (floor(g.x) + floor(g.y)) % 2.0;
            let d = select(cell.x + cell.y, cell.x - cell.y, alt > 0.5);
            let ridge = (1.0 - smoothstep(0.06, 0.12, abs(d))) * (1.0 - smoothstep(0.25, 0.35, length(cell)));
            col = col * (1.0 + 0.5 * ridge);
            rough = mix(rough, 0.2, ridge);
        }
        col = mix(col, steel * 1.2, sc);
        let rs = smoothstep(0.62, 0.8, nB) * P0.y;
        col = mix(col, rustc, rs);
        metal = metal * (1.0 - rs);
        rough = mix(rough, 0.85, rs);
    } else if (mat == 2.0) {
        let k = nA * 0.7 + nF * 0.3;
        col = mix(rustc * 0.45, rustc * 1.25, k);
        col = mix(col, base, smoothstep(0.62, 0.7, nB) * 0.8);
        rough = 0.85;
        metal = 0.1;
    } else if (mat == 3.0) {
        // Carbon fibre twill under clear coat.
        let w = uv * 42.0;
        let cell = floor(w);
        let dir = (cell.x + cell.y) % 2.0;
        let fw = fract(w);
        let thread = select(fw.x, fw.y, dir > 0.5);
        let sheen = abs(dot(f.view_dir, select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), dir > 0.5)));
        col = vec3<f32>(0.03) + vec3<f32>(0.05) * sin(thread * 3.14159) * (0.4 + 0.6 * sheen);
        col = col * (base / max(max(base.r, max(base.g, base.b)), 0.01));
        rough = 0.22 + 0.15 * nA;
        metal = 0.3;
        col = mix(col, vec3<f32>(0.25), sc * 0.5);
    } else if (mat == 4.0) {
        let tread = step(0.5, fract(uv.x * 7.0));
        col = base * (0.7 + 0.3 * tread + 0.2 * nA);
        rough = 0.92;
    } else if (mat == 6.0) {
        col = base * 0.25;
        rough = 0.2;
        emit = base * P1.a * (0.8 + 0.2 * nA);
    } else if (mat == 7.0) {
        col = vec3<f32>(0.82, 0.83, 0.85);
        metal = 1.0;
        rough = 0.07 + 0.08 * nA;
    } else if (mat == 8.0) {
        let st = step(0.5, fract((uv.x + uv.y) * 2.2));
        col = mix(vec3<f32>(0.62, 0.45, 0.04), vec3<f32>(0.025, 0.025, 0.025), st);
        let chip = smoothstep(0.66, 0.72, nB + edge * 0.3);
        col = mix(col, steel * 0.7, chip * P0.x);
        rough = 0.6;
        metal = chip * P0.x;
    } else if (mat == 9.0 || mat == 19.0) {
        col = base * (0.72 + 0.45 * nA) * (0.9 + 0.2 * nF);
        let stain = smoothstep(0.55, 0.8, nB);
        col = mix(col, col * 0.55, stain * 0.6);
        rough = select(0.92, 0.7, mat == 19.0);
    } else if (mat == 11.0) {
        let rip = 0.5 + 0.5 * sin(uv.y * 900.0 + nA * 4.0);
        col = mix(vec3<f32>(0.16, 0.13, 0.1), vec3<f32>(0.22, 0.24, 0.32), nB) * (0.75 + 0.45 * rip);
        metal = 0.8;
        rough = 0.55;
    } else if (mat == 13.0) {
        let gr = sin(uv.x * 30.0 + nA * 12.0) * 0.5 + 0.5;
        col = base * (0.75 + 0.3 * gr) * (0.85 + 0.25 * nB);
        rough = 0.75;
    } else if (mat == 14.0 || mat == 20.0) {
        col = base * (0.65 + 0.55 * nA) * (0.9 + 0.2 * nF);
        rough = 0.97;
        if (mat == 20.0) {
            let strata = sin(f.world_position.y * 6.0 + nA * 5.0) * 0.5 + 0.5;
            col = col * (0.8 + 0.35 * strata);
        }
    } else if (mat == 15.0) {
        let t = dad_time();
        let flow = fbm(vec3<f32>(uv * 1.5 + vec2<f32>(t * 0.05, 0.0), seed));
        col = vec3<f32>(0.05);
        let crust = smoothstep(0.45, 0.65, flow);
        emit = base * P1.a * mix(1.6, 0.25, crust) * (0.7 + 0.6 * nF);
        rough = 0.8;
    } else if (mat == 16.0) {
        let wave = 0.5 + 0.5 * sin(uv.x * 41.9);
        col = base * (0.7 + 0.35 * wave) * (0.85 + 0.3 * nA);
        let streak = smoothstep(0.5, 0.85, dad_noise3(vec3<f32>(uv.x * 3.0, uv.y * 0.4, seed)));
        col = mix(col, rustc * 0.8, streak * P0.y);
        metal = 0.4;
        rough = 0.6;
    } else if (mat == 17.0) {
        let g = vec2<f32>(uv.x / 0.24 + floor(uv.y / 0.075) * 0.5, uv.y / 0.075);
        let m = fract(g);
        let mortar = 1.0 - step(0.06, m.x) * step(0.1, m.y);
        let h = dad_hash13(vec3<f32>(floor(g), seed));
        col = mix(base * (0.7 + 0.5 * h) * (0.85 + 0.3 * nA), vec3<f32>(0.18, 0.17, 0.16), mortar);
        rough = 0.9;
    } else if (mat == 18.0) {
        // A broadcast screen: muted graphic, scanlines.
        let sl = 0.8 + 0.2 * sin(uv.y * 600.0);
        let g = smoothstep(0.2, 0.9, nA) * 0.6 + 0.25;
        col = vec3<f32>(0.02);
        rough = 0.15;
        emit = base * P1.a * g * sl;
    }
    // Dust and grime settle on what faces up; frost too.
    let dust = clamp(smoothstep(0.35, 0.95, up) * (0.35 + nA) * P0.z, 0.0, 1.0);
    if (mat != 6.0 && mat != 15.0 && mat != 18.0) {
        col = mix(col, P1.rgb, dust * 0.8);
        rough = mix(rough, 0.95, dust);
        metal = metal * (1.0 - dust);
        col = col * (1.0 - P2.w * (1.0 - nA) * 0.5);
        let fr = clamp(smoothstep(0.0, 0.8, up + nB * 0.6 - 0.3) * P2.y, 0.0, 1.0);
        col = mix(col, vec3<f32>(0.8, 0.86, 0.92), fr * 0.85);
        rough = mix(rough, 0.55, fr);
        // Wet: darker and glossier (rain, coolant).
        let wet = P0.w * (0.5 + 0.5 * smoothstep(0.3, 0.7, nB));
        col = col * (1.0 - 0.35 * wet * (1.0 - metal));
        rough = mix(rough, 0.08, wet * 0.85);
    }
    s.base_color = vec4<f32>(col, 1.0);
    s.roughness = clamp(rough, 0.04, 1.0);
    s.metallic = clamp(metal, 0.0, 1.0);
    let c = dad_lit(s, f);
    return vec4<f32>(c.rgb + emit, 1.0);
}
"#;

/// The arena floor, in world space. Params:
/// 0 (kind, plate size, hsz size, wet); 1 (base rgb, wear);
/// 2 (dust rgb, dust); 3 (pool rgb, pool strength);
/// 4..7 pools (x, z, radius, intensity);
/// 8 (hazard band width, pit size, pit x, pit z);
/// 9 (skids, scorch, oil, puddles); 10 (glow rgb, strength); 11 (line rgb, line strength).
pub const FLOOR: &str = r#"
fn fbm(p: vec3<f32>) -> f32 {
    return dad_noise3(p) * 0.5 + dad_noise3(p * 2.03 + 1.7) * 0.3 + dad_noise3(p * 4.11 + 3.1) * 0.2;
}
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    var s = dad_surface(f);
    let p = f.world_position.xz;
    let P0 = dad_param(0u);
    let P1 = dad_param(1u);
    let P2 = dad_param(2u);
    let P8 = dad_param(8u);
    let P9 = dad_param(9u);
    let kind = floor(P0.x + 0.5);
    let hsz = P0.z;
    let nA = fbm(vec3<f32>(p * 0.9, 0.0));
    let nB = fbm(vec3<f32>(p * 3.3, 4.0));
    let nF = dad_noise3(vec3<f32>(p * 22.0, 7.0));
    var col = P1.rgb;
    var rough = 0.5;
    var metal = 0.0;
    var nrm = f.world_normal;
    let steel = vec3<f32>(0.5, 0.5, 0.52);
    if (kind == 0.0 || kind == 4.0) {
        // Steel plates: seams, bolt heads, per-plate tone, scuffs.
        let ps = P0.y;
        let cell = floor(p / ps);
        let fp = fract(p / ps);
        let h = dad_hash13(vec3<f32>(cell, 1.0));
        col = P1.rgb * (0.8 + 0.35 * h) * (0.8 + 0.4 * nA);
        let ed = min(min(fp.x, 1.0 - fp.x), min(fp.y, 1.0 - fp.y)) * ps;
        let seam = 1.0 - smoothstep(0.008, 0.02, ed);
        let bp = abs(fp - 0.5) * ps;
        let corner = vec2<f32>(ps * 0.5 - 0.07);
        let bolt = 1.0 - smoothstep(0.018, 0.026, length(abs(bp) - corner));
        metal = 0.85;
        rough = 0.38 + 0.35 * nB + 0.15 * fract(h * 5.3);
        // Each plate sits a touch out of true, and is hammered: its
        // highlight differs from its neighbours'.
        let h2 = fract(h * 7.31);
        let bump = vec3<f32>(dad_noise3(vec3<f32>(p * 7.0, 3.0)) - 0.5, 0.0, dad_noise3(vec3<f32>(p * 7.0, 8.0)) - 0.5);
        nrm = normalize(f.world_normal + vec3<f32>((h - 0.5) * 0.05, 0.0, (h2 - 0.5) * 0.05) + bump * 0.025);
        // Grime gathers toward the walls; the middle is worn bright.
        let edge_d = max(abs(p.x), abs(p.y)) / P0.z;
        col = col * mix(1.1, 0.6, smoothstep(0.45, 1.0, edge_d));
        if (kind == 4.0) {
            let g = p * 9.0;
            let c2 = fract(g) - 0.5;
            let alt = (floor(g.x) + floor(g.y)) % 2.0;
            let d = select(c2.x + c2.y, c2.x - c2.y, alt > 0.5);
            let ridge = (1.0 - smoothstep(0.06, 0.12, abs(d))) * (1.0 - smoothstep(0.25, 0.35, length(c2)));
            col = col * (1.0 + 0.45 * ridge);
            rough = mix(rough, 0.25, ridge);
        }
        // Scuffs: swirls of brighter bare metal where bots turned.
        let sw = smoothstep(0.55, 0.75, dad_noise3(vec3<f32>(length(p - vec2<f32>(0.6, -0.4)) * 6.0, atan2(p.y, p.x) * 0.5, 2.0)) * nA * 1.6);
        col = mix(col, steel * 1.1, sw * P1.a * 0.35);
        rough = mix(rough, 0.25, sw * P1.a * 0.5);
        col = mix(col, vec3<f32>(0.03), seam * 0.8);
        col = mix(col, steel * 0.9, bolt);
    } else if (kind == 1.0) {
        // Concrete: slab joints, patching.
        let cell = floor(p / P0.y);
        let fp = fract(p / P0.y);
        let ed = min(min(fp.x, 1.0 - fp.x), min(fp.y, 1.0 - fp.y)) * P0.y;
        let joint = 1.0 - smoothstep(0.006, 0.016, ed);
        let h = dad_hash13(vec3<f32>(cell, 2.0));
        col = P1.rgb * (0.85 + 0.2 * h) * (0.7 + 0.5 * nA) * (0.92 + 0.15 * nF);
        col = mix(col, col * 0.4, joint);
        rough = 0.88;
    } else if (kind == 2.0) {
        // Packed sand / desert hardpan with cracks.
        col = P1.rgb * (0.75 + 0.45 * nA) * (0.9 + 0.2 * nF);
        let cr = dad_noise3(vec3<f32>(p * 1.8, 9.0));
        let crack = 1.0 - smoothstep(0.0, 0.025, abs(cr - 0.5));
        col = mix(col, col * 0.6, crack * 0.7);
        rough = 0.98;
    } else if (kind == 3.0) {
        // Asphalt / dock deck.
        col = P1.rgb * (0.7 + 0.5 * nA) * (0.8 + 0.4 * nF);
        rough = 0.85;
        let line = (1.0 - smoothstep(0.06, 0.08, abs(p.x - 0.0))) * step(0.5, fract(p.y * 0.25));
        col = mix(col, vec3<f32>(0.55, 0.45, 0.12), line * 0.35);
    } else if (kind == 5.0) {
        // Ice-cold concrete with frost.
        col = P1.rgb * (0.75 + 0.4 * nA);
        let fr = smoothstep(0.4, 0.8, nB + nA * 0.3);
        col = mix(col, vec3<f32>(0.78, 0.85, 0.92), fr * 0.7);
        rough = mix(0.8, 0.35, fr);
    }
    // Skid marks: dark rubber arcs.
    let sk = abs(fract(length(p - vec2<f32>(-1.3, 0.8)) * 0.9 + nA * 0.4) - 0.5);
    let skid = (1.0 - smoothstep(0.0, 0.03, abs(sk - 0.12))) * smoothstep(0.5, 0.7, nA) * P9.x;
    col = mix(col, vec3<f32>(0.02), skid * 0.7);
    // Scorch and oil.
    let sco = smoothstep(0.55, 0.9, fbm(vec3<f32>(p * 0.5, 11.0))) * P9.y;
    col = mix(col, vec3<f32>(0.015, 0.012, 0.01), sco * 0.8);
    let oil = smoothstep(0.62, 0.75, fbm(vec3<f32>(p * 0.7, 21.0))) * P9.z;
    let film = 0.5 + 0.5 * cos(vec3<f32>(0.0, 2.1, 4.2) + nB * 9.0 + dot(f.view_dir, vec3<f32>(0.0, 1.0, 0.0)) * 6.0);
    col = mix(col, vec3<f32>(0.01) + film * 0.03, oil);
    rough = mix(rough, 0.05, oil);
    metal = metal * (1.0 - oil);
    // Puddles and wetness.
    let pud = smoothstep(0.5, 0.6, fbm(vec3<f32>(p * 0.35, 31.0))) * P9.w;
    let wet = clamp(P0.w + pud, 0.0, 1.0);
    col = col * (1.0 - 0.4 * wet * (1.0 - metal * 0.5));
    rough = mix(rough, 0.03, wet * 0.9);
    // Dust.
    let dust = clamp((0.3 + nA) * P2.a, 0.0, 1.0) * (1.0 - wet);
    col = mix(col, P2.rgb, dust * 0.75);
    rough = mix(rough, 0.95, dust);
    metal = metal * (1.0 - dust);
    // The hazard band round the edge and the pit.
    let ax = max(abs(p.x), abs(p.y));
    let band = step(hsz - P8.x, ax) * step(ax, hsz);
    let st = step(0.5, fract((p.x + p.y) * 1.4));
    let hz = mix(vec3<f32>(0.6, 0.44, 0.04), vec3<f32>(0.02), st) * (0.7 + 0.4 * nA);
    let worn = smoothstep(0.5, 0.7, nB);
    col = mix(col, mix(hz, col, worn * 0.6), band * step(0.01, P8.x));
    var pitc = 0.0;
    if (P8.y > 0.0) {
        let d = abs(p - P8.zw);
        let a = max(d.x, d.y);
        let ring = step(P8.y, a) * step(a, P8.y + 0.22);
        let st2 = step(0.5, fract((p.x - p.y) * 2.5));
        col = mix(col, mix(vec3<f32>(0.62, 0.45, 0.04), vec3<f32>(0.02), st2), ring * (1.0 - worn * 0.4));
        pitc = step(a, P8.y);
        col = mix(col, vec3<f32>(0.0), pitc);
    }
    // Painted lines (start squares, centre mark).
    let L = dad_param(11u);
    let lm = (1.0 - smoothstep(0.03, 0.045, abs(length(p) - 1.2))) + (1.0 - smoothstep(0.03, 0.045, abs(abs(p.y) - (hsz - 1.6)))) * step(abs(p.x), 1.2);
    col = mix(col, L.rgb, clamp(lm, 0.0, 1.0) * L.a * (0.5 + 0.5 * smoothstep(0.3, 0.6, nB)));
    s.base_color = vec4<f32>(col, 1.0);
    s.roughness = clamp(rough, 0.03, 1.0);
    s.metallic = metal;
    s.normal = nrm;
    var c = dad_lit(s, f).rgb;
    // Fake light pools (cheap stand-ins for spot lights on the phone).
    let P3 = dad_param(3u);
    var pool = 0.0;
    for (var i = 0u; i < 4u; i = i + 1u) {
        let L4 = dad_param(4u + i);
        let d = length(p - L4.xy) / max(L4.z, 0.01);
        pool = pool + L4.w * exp(-d * d * 2.2);
    }
    let spec = mix(1.0, 3.0, wet);
    c = c + col * P3.rgb * pool * P3.a * spec + P3.rgb * pool * P3.a * wet * 0.15;
    // Molten / glowing channels.
    let G = dad_param(10u);
    if (G.a > 0.0) {
        let ch = 1.0 - smoothstep(0.08, 0.16, abs(abs(p.x) - (hsz + 0.6)));
        let ch2 = 1.0 - smoothstep(0.08, 0.16, abs(abs(p.y) - (hsz + 0.6)));
        let crust = smoothstep(0.4, 0.7, fbm(vec3<f32>(p * 1.3 + vec2<f32>(dad_time() * 0.1, 0.0), 41.0)));
        c = c + G.rgb * G.a * max(ch, ch2) * mix(1.5, 0.3, crust);
        // Glow spill onto the floor near the channels.
        let dd = min(abs(abs(p.x) - (hsz + 0.6)), abs(abs(p.y) - (hsz + 0.6)));
        c = c + col * G.rgb * G.a * 0.6 * exp(-dd * 1.2);
    }
    return vec4<f32>(c, 1.0);
}
"#;

/// Polycarbonate wall panels: scratched, hazy, dirt at the foot.
/// Param 0 (tint rgb, opacity); 1 (dirt rgb, dirt).
pub const GLASS: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    var s = dad_surface(f);
    let P0 = dad_param(0u);
    let P1 = dad_param(1u);
    let ndv = clamp(abs(dot(f.world_normal, f.view_dir)), 0.0, 1.0);
    let fres = pow(1.0 - ndv, 4.0);
    let sc = smoothstep(0.8, 0.95, dad_noise3(vec3<f32>(f.uv.x * 2.0, f.uv.y * 40.0, 3.0))) + smoothstep(0.85, 0.97, dad_noise3(vec3<f32>(f.uv.x * 50.0, f.uv.y * 1.5, 9.0)));
    let dirt = smoothstep(0.9, 0.0, f.uv.y) * (0.5 + dad_noise3(vec3<f32>(f.uv * 4.0, 1.0))) * P1.a;
    s.base_color = vec4<f32>(P0.rgb * 0.2, 1.0);
    s.roughness = 0.06;
    s.metallic = 0.0;
    s.reflectance = 0.6;
    let lit = dad_lit(s, f).rgb;
    let a = clamp(P0.a + fres * 0.5 + sc * 0.12 + dirt * 0.5, 0.0, 0.9);
    let col = mix(lit + P0.rgb * 0.02 + vec3<f32>(sc * 0.06), P1.rgb * 0.15, clamp(dirt, 0.0, 1.0));
    return vec4<f32>(col, a);
}
"#;

/// Additive light shafts (cones and slabs): fade along v and at grazing.
/// Param 0 (rgb, strength).
pub const BEAM: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p = dad_param(0u);
    let along = clamp(f.uv.y, 0.0, 1.0);
    let side = abs(dot(f.world_normal, f.view_dir));
    let n = 0.75 + 0.5 * dad_noise3(f.world_position * 0.9 + vec3<f32>(0.0, dad_time() * 0.1, 0.0));
    let a = pow(1.0 - along, 1.6) * side * side * p.a * n;
    return vec4<f32>(p.rgb * a, 0.0);
}
"#;

/// Sparks: stretched streaks (uv.x along, uv.y across), hot to cool.
pub const SPARK: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let across = 1.0 - abs(f.uv.y * 2.0 - 1.0);
    let head = f.uv.x;
    let a = across * across * head * f.color.a;
    let hot = mix(vec3<f32>(1.0, 0.35, 0.05), vec3<f32>(1.0, 0.85, 0.55), head * head);
    return vec4<f32>(hot * f.color.rgb * a * 9.0, 0.0);
}
"#;

/// A soft flash: radial glow and a four-point star.
pub const FLASH: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p = abs(f.uv * 2.0 - 1.0);
    let star = max(0.0, 1.0 - (p.x * 9.0 + p.y)) + max(0.0, 1.0 - (p.y * 9.0 + p.x));
    let core = exp(-dot(p, p) * 9.0) * 1.2 + exp(-dot(p, p) * 2.0) * 0.25;
    let a = clamp(star * 0.6 + core, 0.0, 2.0);
    return vec4<f32>(dad_param(0u).rgb * a * dad_param(0u).a, 0.0);
}
"#;

/// Smoke and dust puffs on low-poly spheres: soft at the silhouette,
/// lit from the sun side. Param 0 (rgb, opacity).
pub const SMOKE: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p = dad_param(0u);
    let ndv = clamp(dot(f.world_normal, f.view_dir), 0.0, 1.0);
    let n = dad_noise3(f.world_position * 3.0 + vec3<f32>(f.color.a * 10.0));
    let a = clamp(pow(ndv, 1.8) * (0.55 + 0.7 * n) - 0.1, 0.0, 1.0) * p.a * (0.55 + 0.45 * f.color.a);
    let sunw = 0.55 + 0.45 * clamp(dot(f.world_normal, dad_sun_direction()), 0.0, 1.0);
    let lit = p.rgb * (dad_ambient() * 0.6 + dad_sun_color() * 0.25 * sunw);
    return vec4<f32>(lit, a);
}
"#;

/// The sky dome: gradient, sun glow, soft cloud bands.
/// Params: 0 zenith rgb; 1 horizon rgb; 2 sun glow rgb, size; 3 (cloud amount, cloud rgb scale, ground rgb dark, -).
pub const SKY: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let d = normalize(f.world_position - dad_camera_position());
    let z = dad_param(0u).rgb;
    let h = dad_param(1u).rgb;
    let sg = dad_param(2u);
    let cl = dad_param(3u);
    let t = clamp(d.y, 0.0, 1.0);
    var c = mix(h, z, pow(t, 0.55));
    let sd = max(dot(d, dad_sun_direction()), 0.0);
    c = c + sg.rgb * (pow(sd, 6.0) * 0.4 + pow(sd, 200.0 / max(sg.a, 0.05)) * 3.0);
    let n = dad_noise3(vec3<f32>(d.x / max(d.y + 0.15, 0.05) * 1.5, d.z / max(d.y + 0.15, 0.05) * 3.0, 1.0)) * 0.6 + dad_noise3(vec3<f32>(d.xz * 9.0 / max(d.y + 0.2, 0.05), 4.0)) * 0.4;
    let cloud = smoothstep(0.5 - cl.x * 0.3, 0.85, n) * cl.x * smoothstep(0.0, 0.15, d.y);
    c = mix(c, mix(h, z, 0.5) * cl.y + sg.rgb * pow(sd, 3.0) * 0.6, cloud);
    c = mix(c, h * cl.z, smoothstep(0.0, -0.08, d.y));
    return vec4<f32>(c, 1.0);
}
"#;

/// Rain streaks (uv.y along the drop). Param 0 (rgb, strength).
pub const RAIN: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p = dad_param(0u);
    let across = 1.0 - abs(f.uv.x * 2.0 - 1.0);
    let a = across * sin(f.uv.y * 3.14159) * p.a * f.color.a;
    return vec4<f32>(p.rgb * a, 0.0);
}
"#;

/// A soft contact shadow under a bot (blend). Param 0 (strength).
pub const CONTACT: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p = f.uv * 2.0 - 1.0;
    let d = max(abs(p.x), abs(p.y)) * 0.6 + length(p) * 0.4;
    let a = (1.0 - smoothstep(0.35, 1.0, d)) * dad_param(0u).x;
    return vec4<f32>(0.0, 0.0, 0.0, a);
}
"#;

/// Motion blur disc for a spinning weapon (additive, faint streaks).
pub const BLUR: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p = f.uv * 2.0 - 1.0;
    let r = length(p);
    let ring = smoothstep(0.55, 0.95, r) * (1.0 - smoothstep(0.95, 1.0, r));
    let a = ring * dad_param(0u).a * (0.6 + 0.4 * sin(r * 60.0));
    return vec4<f32>(dad_param(0u).rgb * a, 0.0);
}
"#;

/// Animated spark burst (MATF_VERTEX): each quad is one spark with seeds
/// in uv1. Params: 0 (age s, strength, gravity scale, speed scale);
/// 1 (origin xyz, -); 2 (direction xyz, spread).
pub const SPARKS_V: &str = r#"
fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let p0 = dad_param(0u);
    let org = dad_param(1u).xyz;
    let d = dad_param(2u);
    let sx = v.uv1.x;
    let sy = v.uv1.y;
    let s3 = fract(sx * 7.13 + sy * 3.71);
    let rnd = vec3<f32>(sx * 2.0 - 1.0, sy * 1.2 - 0.2, s3 * 2.0 - 1.0);
    let dir = normalize(d.xyz + rnd * d.w);
    let speed = (1.5 + 5.0 * fract(sy * 13.1) * fract(sx * 5.3 + 0.2)) * p0.w;
    let age = max(p0.x - fract(sx * 31.7) * 0.05, 0.0);
    let life = 0.25 + 0.55 * fract(sx * 17.3 + sy * 2.1);
    let g = 9.8 * p0.z;
    var pos = org + dir * speed * age + vec3<f32>(0.0, -0.5 * g * age * age, 0.0);
    var vel = dir * speed + vec3<f32>(0.0, -g * age, 0.0);
    if (pos.y < 0.01) {
        pos.y = 0.01 + (0.01 - pos.y) * 0.3;
        vel = vec3<f32>(vel.x, abs(vel.y) * 0.3, vel.z);
    }
    let to_cam = normalize(dad_camera_position() - pos);
    let vd = normalize(vel + vec3<f32>(0.0001, 0.0, 0.0));
    let side = normalize(cross(vd, to_cam));
    let len = clamp(length(vel) * 0.03, 0.015, 0.22);
    let w = 0.0045 * (0.6 + fract(sy * 9.7));
    o.world_position = pos + vd * (v.uv.x - 1.0) * len + side * (v.uv.y - 0.5) * w * 2.0;
    let k = clamp(age / life, 0.0, 1.0);
    let alive = step(0.0005, p0.x) * step(age, life);
    o.color = vec4<f32>(v.color.rgb, (1.0 - k * k) * alive * p0.y);
    return o;
}
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let across = 1.0 - abs(f.uv.y * 2.0 - 1.0);
    let head = f.uv.x;
    let a = across * across * (0.25 + 0.75 * head) * f.color.a;
    let hot = mix(vec3<f32>(1.0, 0.32, 0.04), vec3<f32>(1.0, 0.85, 0.55), head * f.color.a);
    return vec4<f32>(hot * a * 10.0, 0.0);
}
"#;

/// A camera-facing flash (MATF_VERTEX) on a unit quad (uv 0..1).
/// Params: 0 (origin xyz, size); 1 (rgb, strength).
pub const FLASH_V: &str = r#"
fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let p = dad_param(0u);
    let to_cam = normalize(dad_camera_position() - p.xyz);
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_cam));
    let up = cross(to_cam, right);
    o.world_position = p.xyz + to_cam * 0.25 + (right * (v.uv.x - 0.5) + up * (v.uv.y - 0.5)) * p.w * 2.0;
    return o;
}
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let q = abs(f.uv * 2.0 - 1.0);
    let star = max(0.0, 1.0 - (q.x * 10.0 + q.y)) + max(0.0, 1.0 - (q.y * 10.0 + q.x));
    let core = exp(-dot(q, q) * 10.0) * 1.3 + exp(-dot(q, q) * 2.5) * 0.25;
    let c = dad_param(1u);
    return vec4<f32>(c.rgb * clamp(star * 0.5 + core, 0.0, 2.0) * c.a, 0.0);
}
"#;
