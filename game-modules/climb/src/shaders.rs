//! The proto's WGSL materials (docs/SDK3D.md contract).

/// Rock: vertex colour times grain, crystal speckle, water streaks, lichen,
/// strata, a top coat on ledges (snow, moss, dust) and a bump from noise.
/// Optional posterised (toon) lighting.
/// p0: grain scale, grain amount, lichen amount, bump
/// p1: lichen rgb, toon bands (0: PBR)
/// p2: streak rgb, streak amount
/// p3: roughness, speckle, strata frequency, strata amount
/// p4: top-coat rgb, amount
/// p5: rim rgb (painterly edge light), rim amount
pub const ROCK: &str = r#"
fn fbm3(p: vec3<f32>) -> f32 {
    return dad_noise3(p) * 0.5 + dad_noise3(p * 2.03) * 0.3 + dad_noise3(p * 4.11) * 0.2;
}
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p0 = dad_param(0u);
    let p1 = dad_param(1u);
    let p2 = dad_param(2u);
    let p3 = dad_param(3u);
    let p4 = dad_param(4u);
    let p5 = dad_param(5u);
    let wp = f.world_position;
    let q = wp * p0.x;
    let n = fbm3(q);
    var base = f.color.rgb * (1.0 - p0.y + p0.y * 2.0 * n);
    let sp = dad_hash13(floor(wp * 70.0));
    base = base * (1.0 - p3.y * 0.5 + p3.y * sp);
    let st = dad_noise3(vec3<f32>(wp.x * 1.9, wp.y * 0.07, wp.z * 1.9));
    base = mix(base, p2.rgb, smoothstep(0.55, 0.85, st) * p2.w);
    let li = dad_noise3(wp * 0.8 + vec3<f32>(17.0, 3.0, 5.0)) * 0.7 + dad_noise3(wp * 3.1) * 0.3;
    base = mix(base, p1.rgb, smoothstep(0.58, 0.72, li) * p0.z);
    let s = sin(wp.y * p3.z + n * 4.0);
    base = base * (1.0 - p3.w * smoothstep(0.55, 1.0, s));
    // Bump from a finer noise.
    let e = 0.03;
    let k = p0.x * 3.0;
    let h0 = dad_noise3(wp * k) + 0.5 * dad_noise3(wp * k * 2.7);
    let hx = dad_noise3((wp + vec3<f32>(e, 0.0, 0.0)) * k) + 0.5 * dad_noise3((wp + vec3<f32>(e, 0.0, 0.0)) * k * 2.7);
    let hy = dad_noise3((wp + vec3<f32>(0.0, e, 0.0)) * k) + 0.5 * dad_noise3((wp + vec3<f32>(0.0, e, 0.0)) * k * 2.7);
    let hz = dad_noise3((wp + vec3<f32>(0.0, 0.0, e)) * k) + 0.5 * dad_noise3((wp + vec3<f32>(0.0, 0.0, e)) * k * 2.7);
    let g = vec3<f32>(hx - h0, hy - h0, hz - h0) / e;
    let nrm = normalize(f.world_normal - (g - f.world_normal * dot(g, f.world_normal)) * p0.w * 0.05);
    // Top coat on ledges.
    let up = smoothstep(0.35, 0.75, nrm.y + (n - 0.5) * 0.4);
    base = mix(base, p4.rgb, up * p4.w);
    var surf = dad_surface(f);
    surf.base_color = vec4<f32>(base, 1.0);
    surf.normal = nrm;
    surf.roughness = p3.x;
    var lit = dad_lit(surf, f);
    if (p1.w > 0.5) {
        let lum = max(dot(lit.rgb, vec3<f32>(0.3, 0.59, 0.11)), 1e-4);
        let bands = p1.w;
        let ql = (floor(pow(lum, 0.5) * bands + 0.5) / bands);
        lit = vec4<f32>(lit.rgb * (ql * ql) / lum, 1.0);
    }
    let rim = pow(1.0 - max(dot(nrm, f.view_dir), 0.0), 3.0);
    return vec4<f32>(lit.rgb + p5.rgb * rim * p5.w, 1.0);
}
"#;

/// Ice: blue depth, inner glow, cracks, fresnel.
/// p0: deep rgb; p1: light rgb; p2: glow rgb, glow strength; p3: top coat (snow) rgb, amount
pub const ICE: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let wp = f.world_position;
    let n1 = dad_noise3(wp * vec3<f32>(1.6, 0.3, 1.6));
    let n2 = dad_noise3(wp * vec3<f32>(6.0, 1.2, 6.0) + vec3<f32>(3.0, 1.0, 7.0));
    let e = 0.03;
    let h0 = dad_noise3(wp * 6.0);
    let g = vec3<f32>(dad_noise3((wp + vec3<f32>(e, 0.0, 0.0)) * 6.0) - h0, dad_noise3((wp + vec3<f32>(0.0, e, 0.0)) * 6.0) - h0, dad_noise3((wp + vec3<f32>(0.0, 0.0, e)) * 6.0) - h0) / e;
    let nrm = normalize(f.world_normal - g * 0.03);
    var base = mix(dad_param(0u).rgb, dad_param(1u).rgb, smoothstep(0.3, 0.8, n1 * 0.7 + n2 * 0.3));
    let snow = smoothstep(0.4, 0.7, nrm.y + (n2 - 0.5) * 0.5) * dad_param(3u).w;
    base = mix(base, dad_param(3u).rgb, snow);
    var s = dad_surface(f);
    s.base_color = vec4<f32>(base, 1.0);
    s.normal = nrm;
    s.roughness = mix(0.12, 0.6, snow + n2 * 0.3);
    s.reflectance = 0.6;
    let lit = dad_lit(s, f);
    let crack = smoothstep(0.012, 0.0, abs(dad_noise3(wp * vec3<f32>(2.0, 0.6, 2.0)) - 0.5)) * (1.0 - snow);
    let glow = dad_param(2u).rgb * dad_param(2u).w * ((1.0 - n1) * 0.6 + crack * 0.4) * (1.0 - snow);
    let fres = pow(1.0 - max(dot(nrm, f.view_dir), 0.0), 4.0);
    return vec4<f32>(lit.rgb + glow + dad_param(1u).rgb * fres * 0.4, 1.0);
}
"#;

/// Sea: waves from noise, fresnel to the sky, sun glints, foam by the cliff.
/// p0: deep rgb; p1: sky rgb, fresnel; p2: foam z (cliff line), foam width, foam amount, wave scale
pub const WATER: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p = f.world_position;
    let t = dad_time();
    let sc = dad_param(2u).w;
    let w = vec2<f32>(p.x, p.z) * sc;
    let e = 0.04;
    let a0 = dad_noise3(vec3<f32>(w, t * 0.25)) + 0.5 * dad_noise3(vec3<f32>(w * 3.1, t * 0.5));
    let ax = dad_noise3(vec3<f32>(w + vec2<f32>(e, 0.0), t * 0.25)) + 0.5 * dad_noise3(vec3<f32>((w + vec2<f32>(e, 0.0)) * 3.1, t * 0.5));
    let az = dad_noise3(vec3<f32>(w + vec2<f32>(0.0, e), t * 0.25)) + 0.5 * dad_noise3(vec3<f32>((w + vec2<f32>(0.0, e)) * 3.1, t * 0.5));
    let n = normalize(vec3<f32>(-(ax - a0) / e * 0.06, 1.0, -(az - a0) / e * 0.06));
    var s = dad_surface(f);
    s.base_color = vec4<f32>(dad_param(0u).rgb, 1.0);
    s.normal = n;
    s.roughness = 0.07;
    s.reflectance = 0.5;
    let lit = dad_lit(s, f);
    let fres = pow(1.0 - max(dot(n, f.view_dir), 0.0), 5.0);
    var c = lit.rgb + dad_param(1u).rgb * fres * dad_param(1u).w;
    let fp = dad_param(2u);
    let d = p.z - fp.x;
    let fn1 = dad_noise3(vec3<f32>(p.x * 0.7, p.z * 0.7, t * 0.4));
    let foam = smoothstep(fp.y, 0.0, d + (fn1 - 0.5) * fp.y) * fp.z;
    c = mix(c, vec3<f32>(0.95, 0.97, 1.0) * (0.4 + 0.6 * max(dad_sun_direction().y, 0.2)), clamp(foam, 0.0, 1.0));
    return vec4<f32>(c, 1.0);
}
"#;

/// Lava: crust with glowing veins (unlit; blooms).
/// p0: crust rgb; p1: hot rgb, intensity; p2: scale
pub const LAVA: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p = f.world_position * dad_param(2u).x;
    let t = dad_time();
    let n = dad_noise3(p * 0.35 + vec3<f32>(0.0, t * 0.04, t * 0.02)) * 0.65 + dad_noise3(p * 1.1 - vec3<f32>(t * 0.05, 0.0, 0.0)) * 0.35;
    let v = 1.0 - abs(n * 2.0 - 1.0);
    let hot = pow(smoothstep(0.6, 1.0, v), 2.0) + 0.15 * smoothstep(0.4, 0.9, dad_noise3(p * 3.0 + t * 0.1));
    let c = mix(dad_param(0u).rgb, dad_param(1u).rgb * dad_param(1u).w, clamp(hot, 0.0, 1.0));
    return vec4<f32>(c, 1.0);
}
"#;

/// Soft cloud puffs on billboards (alpha blended).
/// p0: lit rgb, opacity; p1: shade rgb; p2: noise scale
pub const CLOUD: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let uv = f.uv * 2.0 - vec2<f32>(1.0, 1.0);
    let p = f.world_position * dad_param(2u).x;
    let n = dad_noise3(p) * 0.55 + dad_noise3(p * 2.3) * 0.3 + dad_noise3(p * 5.1) * 0.15;
    let r = length(uv * vec2<f32>(1.0, 1.5));
    let a = smoothstep(1.0, 0.35, r + (0.5 - n) * 0.9) * dad_param(0u).w;
    let c = mix(dad_param(1u).rgb, dad_param(0u).rgb, clamp(0.5 - uv.y * 0.6 + (n - 0.5), 0.0, 1.0));
    return vec4<f32>(c, a);
}
"#;

/// A band of mist: dense at the bottom, ragged top (alpha blended).
/// p0: rgb, opacity; p1: noise scale, drift
pub const MIST: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p = f.world_position * dad_param(1u).x + vec3<f32>(dad_time() * dad_param(1u).y, 0.0, 0.0);
    let n = dad_noise3(p) * 0.6 + dad_noise3(p * 2.7) * 0.4;
    let v = 1.0 - f.uv.y;
    let a = smoothstep(0.0, 0.25, f.uv.y) * smoothstep(1.0, 0.2, v + (n - 0.5) * 0.7) * smoothstep(0.0, 0.15, f.uv.x) * smoothstep(1.0, 0.85, f.uv.x);
    return vec4<f32>(dad_param(0u).rgb, a * dad_param(0u).w);
}
"#;

/// A light shaft or beam (additive): bright core, soft sides, dust.
/// p0: rgb * intensity
pub const BEAM: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let x = abs(f.uv.x * 2.0 - 1.0);
    let dust = 0.75 + 0.25 * dad_noise3(f.world_position * 3.0 + vec3<f32>(0.0, dad_time() * 0.2, 0.0));
    let a = pow(1.0 - x, 2.0) * smoothstep(1.0, 0.6, f.uv.y) * smoothstep(0.0, 0.5, f.uv.y) * dust;
    return vec4<f32>(dad_param(0u).rgb * a, a);
}
"#;

/// Falling water on a strip (alpha blended).
/// p0: rgb, opacity
pub const FALLS: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let t = dad_time();
    let n = dad_noise3(vec3<f32>(f.uv.x * 9.0, f.uv.y * 1.5 - t * 2.0, 0.5)) * 0.6 + dad_noise3(vec3<f32>(f.uv.x * 23.0, f.uv.y * 4.0 - t * 3.0, 2.0)) * 0.4;
    let edge = smoothstep(0.0, 0.25, f.uv.x) * smoothstep(1.0, 0.75, f.uv.x);
    let a = clamp(smoothstep(0.3, 0.7, n) * edge * dad_param(0u).w + edge * 0.25, 0.0, 1.0);
    return vec4<f32>(dad_param(0u).rgb * (0.8 + 0.4 * n), a);
}
"#;

/// Aurora curtains (additive): vertical rays, green at the foot, violet up.
/// p0: low rgb, intensity; p1: high rgb
pub const AURORA: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let t = dad_time();
    let x = f.world_position.x * 0.05 + f.world_position.z * 0.02;
    let rays = dad_noise3(vec3<f32>(x * 9.0, 0.3, t * 0.05)) * 0.7 + dad_noise3(vec3<f32>(x * 30.0, 1.7, t * 0.1)) * 0.3;
    let body = dad_noise3(vec3<f32>(x * 2.0, 2.0, t * 0.03));
    let v = f.uv.y;
    let a = smoothstep(0.0, 0.12, 1.0 - v) * smoothstep(1.0, 0.2, 1.0 - v) * smoothstep(0.3, 0.8, rays) * smoothstep(0.25, 0.6, body);
    let c = mix(dad_param(0u).rgb, dad_param(1u).rgb, smoothstep(0.55, 0.0, v));
    return vec4<f32>(c * a * dad_param(0u).w, a);
}
"#;

/// Competition wall panels: painted plywood, panel seams and a grid of
/// bolt holes. p0: panel rgb; p1: seam darkness, hole darkness, panel size, hole pitch
pub const PANEL: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p = f.world_position;
    let q = dad_param(1u);
    let pa = vec2<f32>(p.x + p.z * 0.7, p.y) / q.z;
    let g = abs(fract(pa) - vec2<f32>(0.5, 0.5));
    let seam = smoothstep(0.497, 0.5, max(g.x, g.y));
    let h = abs(fract(vec2<f32>(p.x + p.z * 0.7, p.y) / q.w) - vec2<f32>(0.5, 0.5));
    let hole = smoothstep(0.09, 0.06, length(h));
    var base = dad_param(0u).rgb * (0.94 + 0.06 * dad_noise3(p * 6.0));
    base = base * (1.0 - seam * q.x) * (1.0 - hole * q.y);
    var s = dad_surface(f);
    s.base_color = vec4<f32>(base, 1.0);
    s.roughness = 0.75;
    return dad_lit(s, f);
}
"#;

/// Confetti (stateless: the vertex shader throws it from param 0's point at
/// param 0's time).
pub const BURST: &str = r#"
fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let b = dad_param(0u);
    let s = v.uv1;
    // Each piece starts a little after the last (over 0.6 s), with a small
    // pop up, then flutters down for about 4 s, swaying, spread wide over
    // and round the climbers (a rain of confetti, not one block).
    let t = max(dad_time() - b.x - fract(s.x * 3.7) * 0.6, 0.0);
    let spread = vec3<f32>((s.x * 2.0 - 1.0) * 2.6, 0.6 + 1.6 * fract(s.y * 5.3), (fract(s.x * 7.31) * 2.0 - 1.0) * 1.2);
    let fall = (0.6 + 0.7 * fract(s.y * 13.1)) * t;
    let pop = 1.4 * min(t, 0.35) - 1.4 * max(min(t, 0.7) - 0.35, 0.0);
    let sway = vec3<f32>(sin(t * 2.3 + s.x * 30.0) * 0.22, 0.0, cos(t * 1.9 + s.y * 25.0) * 0.18);
    let c = b.yzw + spread + sway + vec3<f32>(0.0, pop - fall, 0.0);
    let to_cam = normalize(dad_camera_position() - c);
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_cam));
    let up = cross(to_cam, right);
    let life = (1.0 - smoothstep(3.4, 4.2, t)) * step(0.001, b.x) * step(0.0001, dad_time() - b.x - fract(s.x * 3.7) * 0.6);
    let spin = t * 6.0 + s.x * 20.0;
    let q = vec2<f32>(cos(spin), sin(spin)) * (v.uv.x - 0.5) + vec2<f32>(-sin(spin), cos(spin)) * (v.uv.y - 0.5) * 0.5;
    o.world_position = c + (right * q.x + up * q.y) * 0.08 * life;
    o.color = vec4<f32>(v.color.rgb, life);
    return o;
}
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    return vec4<f32>(f.color.rgb * 2.5, 1.0);
}
"#;
