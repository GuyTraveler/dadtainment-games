//! The village's WGSL (the engine's material contract, docs/SDK3D.md in
//! DadTainment): snow that sparkles, a dusk sky, warm windows, fairy
//! lights that twinkle, soft halos and falling snow. Every effect is a
//! function of position and time (nothing simulated or uploaded per frame
//! but a few params), and nothing needs a second pass, so the phone pays
//! only for the pixels.
//!
//! Techniques (all cheap on a mobile GPU, none needs a render target):
//! - **Snow glints**: a stochastic sparkle per small world cell, a tiny
//!   crystal facet with its own random normal that flashes when its mirror
//!   direction lines up with the light and the eye (after Zirr and
//!   Kaplanyan, "Real-time rendering of procedural multiscale materials",
//!   I3D 2016, reduced to one discrete scale). Faded with distance so a
//!   glint is never smaller than a couple of pixels (no shimmer), and they
//!   twinkle slowly, never strobing.
//! - **Subsurface snow**: wrap lighting and a blue scatter term in the
//!   shade (snow is translucent: its shadows are blue, not grey).
//! - **Windows**: an emissive, procedurally drawn interior (curtains, a
//!   warm lamp gradient and the mullions) that blooms, instead of real
//!   lights; one material for every window in the village.
//! - **Fairy lights**: one instanced draw; each bulb picks its colour and
//!   twinkle from its instance's position.

/// Snow: ground, roofs' snow, drifts, snowmen, forts, snowballs.
/// params[0]: base colour (rgb, linear), scatter strength (w)
/// params[1]: glint cells per metre (x), glint threshold (y), fade start (z), fade end (w)
/// params[2]: glint colour (rgb), glint strength (w)
/// params[3]: shadow blue (rgb), detail strength (w)
pub const SNOW: &str = r#"
fn glint_cell(p: vec3<f32>, cells: f32) -> vec4<f32> {
    let q = p * cells;
    let cell = floor(q);
    let h = dad_hash13(cell);
    let r = vec3<f32>(dad_hash13(cell + vec3<f32>(1.7, 3.1, 5.3)), dad_hash13(cell + vec3<f32>(7.1, 2.9, 4.4)), dad_hash13(cell + vec3<f32>(3.3, 8.2, 1.9)));
    let off = fract(q) - (0.25 + r * 0.5);
    return vec4<f32>(r * 2.0 - 1.0, length(off) + (1.0 - h) * 4.0);
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p0 = dad_param(0u);
    let p1 = dad_param(1u);
    let p2 = dad_param(2u);
    let p3 = dad_param(3u);
    let p = f.world_position;
    let n1 = dad_noise3(p * 0.6);
    let n2 = dad_noise3(p * 4.3);
    var s = dad_surface(f);
    // Gentle wind ripples in the normal (cheap: two noises).
    let dn = vec3<f32>(dad_noise3(p * 1.7 + vec3<f32>(3.0, 0.0, 0.0)) - 0.5, 0.0, dad_noise3(p * 1.7 + vec3<f32>(0.0, 0.0, 7.0)) - 0.5);
    s.normal = normalize(f.world_normal + dn * 0.18 * p3.w);
    let base = p0.rgb * f.color.rgb * (0.94 + 0.06 * n2) * (0.97 + 0.06 * n1);
    s.base_color = vec4<f32>(base, 1.0);
    s.roughness = 0.82;
    s.reflectance = 0.3;
    var c = dad_lit(s, f);
    // Subsurface: light wrapping round into the shade, tinted blue.
    let l = dad_sun_direction();
    let wrap = clamp((dot(s.normal, l) + 0.5) / 1.5, 0.0, 1.0);
    let shade = 1.0 - clamp(dot(s.normal, l), 0.0, 1.0);
    c = vec4<f32>(c.rgb + p3.rgb * dad_ambient() * shade * p0.w + dad_sun_color() * base * wrap * 0.06, c.a);
    // Glints.
    let d = distance(p, dad_camera_position());
    let fade = 1.0 - smoothstep(p1.z, p1.w, d);
    if (fade > 0.0) {
        let g = glint_cell(p, p1.x);
        if (g.w < 0.18 && dad_hash13(floor(p * p1.x) + vec3<f32>(9.0, 9.0, 9.0)) > p1.y) {
            let nn = normalize(s.normal + g.xyz * 0.7);
            let hv = normalize(l + f.view_dir);
            let sun_g = pow(max(dot(nn, hv), 0.0), 48.0);
            let eye_g = pow(max(dot(nn, f.view_dir), 0.0), 90.0);
            let dot_shape = 1.0 - smoothstep(0.04, 0.18, g.w);
            let tw = 0.55 + 0.45 * sin(dad_time() * 1.7 + dad_hash13(floor(p * p1.x)) * 40.0);
            c = vec4<f32>(c.rgb + p2.rgb * (sun_g + eye_g * 0.6) * p2.w * dot_shape * fade * tw, c.a);
        }
    }
    return c;
}
"#;

/// The dusk sky dome (unlit, no fog): an indigo zenith, a rose-amber glow
/// low on the horizon on the sunset side, faint stars and a moon.
/// params[0]: zenith (rgb), stars (w)
/// params[1]: horizon (rgb), glow width (w)
/// params[2]: glow colour (rgb), strength (w)
/// params[3]: glow direction (xyz, unit), moon size (w)
/// params[4]: moon direction (xyz, unit), moon strength (w)
pub const SKY: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let d = normalize(f.world_position - dad_camera_position());
    let z = dad_param(0u);
    let h = dad_param(1u);
    let g = dad_param(2u);
    let gd = dad_param(3u);
    let md = dad_param(4u);
    let up = clamp(d.y, -0.2, 1.0);
    var c = mix(h.rgb, z.rgb, pow(clamp(up * 1.6 + 0.05, 0.0, 1.0), 0.65));
    // The afterglow: a warm band low on one side.
    let toward = max(dot(normalize(vec3<f32>(d.x, 0.0, d.z)), normalize(vec3<f32>(gd.x, 0.0, gd.z))), 0.0);
    let band = exp(-max(d.y, 0.0) / max(h.w, 0.01)) * (0.35 + 0.65 * pow(toward, 2.0));
    c += g.rgb * g.w * band;
    // Stars, fading out towards the horizon's glow.
    let cells = floor(d * 220.0);
    let s = dad_hash13(cells);
    let star = step(0.9965, s) * smoothstep(0.12, 0.5, d.y) * (0.6 + 0.4 * sin(dad_time() * 1.3 + s * 60.0));
    c += vec3<f32>(0.8, 0.85, 1.0) * star * z.w;
    // The moon and its halo.
    let m = max(dot(d, md.xyz), 0.0);
    // (About a degree and a half across: a moon, not a lamp.)
    let disc = smoothstep(0.99978, 0.99986, m);
    let halo = pow(m, 2000.0) * 0.5 + pow(m, 120.0) * 0.08;
    let crater = 0.86 + 0.14 * dad_noise3(d * 900.0);
    c += vec3<f32>(1.0, 0.97, 0.9) * (disc * crater * 6.0 + halo) * md.w;
    // Below the horizon: the snow plain's haze.
    c = mix(c, h.rgb * 0.9, smoothstep(0.0, -0.08, d.y));
    return vec4<f32>(c, 1.0);
}
"#;

/// Warm windows: an emissive cottage interior seen through the glass.
/// The uv spans one window (0..1); the vertex colour's rgb tints it and
/// its alpha is the window's own seed.
/// params[0]: warm colour (rgb), brightness (w)
/// params[1]: curtain colour (rgb), share lit (w)
pub const WINDOW: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let w = dad_param(0u);
    let cur = dad_param(1u);
    let uv = f.uv;
    let seed = f.color.a;
    let lit = step(seed, cur.w);
    // A lamp low in the room: brighter at the bottom middle.
    let lamp = 1.0 - smoothstep(0.0, 0.9, length((uv - vec2<f32>(0.5, 0.78)) * vec2<f32>(1.2, 1.0)));
    var c = w.rgb * f.color.rgb * (0.35 + 0.9 * lamp);
    // A gentle flicker, as a fire or a candle (slow; never a strobe).
    c *= 0.93 + 0.07 * sin(dad_time() * (1.3 + seed * 1.7) + seed * 30.0);
    // Curtains drawn back at both sides, with soft folds.
    let side = min(uv.x, 1.0 - uv.x);
    let curtain = 1.0 - smoothstep(0.12, 0.2, side + (1.0 - uv.y) * 0.08);
    let fold = 0.75 + 0.25 * sin(uv.x * 70.0);
    c = mix(c, cur.rgb * w.rgb * 0.35 * fold, curtain);
    // Mullions: a cross of wood.
    let bar = max(1.0 - smoothstep(0.015, 0.035, abs(uv.x - 0.5)), 1.0 - smoothstep(0.015, 0.035, abs(uv.y - 0.45)));
    c = mix(c, vec3<f32>(0.05, 0.03, 0.02), bar);
    // Frost in the corners.
    let corner = smoothstep(0.32, 0.5, length(uv - vec2<f32>(0.5, 0.5)));
    c = mix(c, vec3<f32>(0.6, 0.7, 0.9) * 0.4, corner * 0.6);
    let dark = vec3<f32>(0.02, 0.03, 0.06) + vec3<f32>(0.1, 0.12, 0.2) * corner;
    return vec4<f32>(mix(dark, c * w.w, lit), 1.0);
}
"#;

/// Fairy lights: one instanced draw of small bulbs. Each bulb's colour and
/// twinkle come from its instance's position. `dad_vertex` passes them on.
/// params[0]: lit below this height (x; the tree lighting up in stages),
///            on (y, 0..1), pulse (z, the finale), twinkle amount (w)
/// params[1]: brightness (x), palette (y: 0 multicolour, 1 warm white, 2 gold)
pub const BULBS: &str = r#"
fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let h = dad_hash13(floor(v.instance_origin * 37.0));
    o.color = vec4<f32>(h, dad_hash13(floor(v.instance_origin * 53.0) + vec3<f32>(1.0, 2.0, 3.0)), v.instance_origin.y, 1.0);
    return o;
}

fn pal(k: f32, mode: f32) -> vec3<f32> {
    if (mode > 1.5) {
        return vec3<f32>(1.0, 0.72, 0.28);
    }
    if (mode > 0.5) {
        return vec3<f32>(1.0, 0.78, 0.5);
    }
    if (k < 0.2) { return vec3<f32>(1.0, 0.12, 0.08); }
    if (k < 0.4) { return vec3<f32>(0.1, 0.9, 0.25); }
    if (k < 0.6) { return vec3<f32>(1.0, 0.7, 0.15); }
    if (k < 0.8) { return vec3<f32>(0.2, 0.4, 1.0); }
    return vec3<f32>(1.0, 0.85, 0.65);
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p = dad_param(0u);
    let q = dad_param(1u);
    let k = f.color.r;
    let on = p.y * (1.0 - smoothstep(p.x - 0.3, p.x + 0.3, f.color.b));
    let tw = 1.0 - p.w * (0.5 + 0.5 * sin(dad_time() * (0.8 + f.color.g * 1.6) + k * 50.0));
    let rim = 0.55 + 0.45 * max(dot(f.world_normal, f.view_dir), 0.0);
    let glow = pal(k, q.y) * q.x * (on * tw * (1.0 + p.z) + 0.04) * rim;
    return vec4<f32>(glow + vec3<f32>(0.02, 0.02, 0.03), 1.0);
}
"#;

/// A soft round halo on a camera-facing quad (additive): lamp glows, the
/// star's glory, the window light spilling onto the snow. Instanced: the
/// quad (uv 0..1) faces the camera in `dad_vertex`; its size is the
/// instance's scale.
/// params[0]: colour (rgb), strength (w)
/// params[1]: size (x), flicker (y)
pub const HALO: &str = r#"
fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let centre = v.instance_origin;
    let to_cam = normalize(dad_camera_position() - centre);
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_cam));
    let up = cross(to_cam, right);
    let k = dad_param(1u).x;
    let c = (v.uv - vec2<f32>(0.5, 0.5)) * 2.0 * k;
    // Brought towards the camera by its own size, so a wall just behind a
    // lamp never clips it into a hard-edged square.
    o.world_position = centre + right * c.x + up * c.y + to_cam * (0.2 + k);
    o.world_normal = to_cam;
    o.color = vec4<f32>(dad_hash13(floor(centre * 13.0)), 0.0, 0.0, 1.0);
    return o;
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let c = dad_param(0u);
    let fl = dad_param(1u).y;
    let r = length(f.uv - vec2<f32>(0.5, 0.5)) * 2.0;
    let a = pow(clamp(1.0 - r, 0.0, 1.0), 2.2);
    let flick = 1.0 - fl * (0.5 + 0.5 * sin(dad_time() * 2.3 + f.color.r * 40.0));
    return vec4<f32>(c.rgb * a * c.w * flick, 0.0);
}
"#;

/// Falling snow: one static mesh of small quads (seed in uv1.x, corner in
/// uv); every flake's place is a function of its seed and the time, in a
/// box that travels with whichever camera draws it (so split screen gets
/// snow in both halves, from the one mesh).
/// params[0]: the box's half size (xyz), fall speed (w)
/// params[1]: flake size (x), wind (y), how many show (z, 0..1), brightness (w)
pub const FLAKES: &str = r#"
fn h1(seed: f32, k: f32) -> f32 {
    return dad_hash13(vec3<f32>(seed, k, seed * 0.37 + k * 1.7));
}

fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let seed = v.uv1.x;
    let b = dad_param(0u);
    let k = dad_param(1u);
    let t = dad_time();
    let r = vec3<f32>(h1(seed, 1.0), h1(seed, 2.0), h1(seed, 3.0));
    let cam = dad_camera_position();
    let size = b.xyz * 2.0;
    let fall = b.w * (0.6 + r.y * 0.7);
    let drift = vec3<f32>(k.y + sin(t * (0.7 + r.x) + seed * 6.0) * 0.35, -fall, cos(t * (0.5 + r.z) + seed * 3.0) * 0.3);
    let centre = cam + vec3<f32>(0.0, 0.0, 0.0);
    let q = r * size + drift * t;
    var p = centre + (fract((q - centre) / size + 0.5) - 0.5) * size;
    let to_cam = normalize(cam - p);
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_cam));
    let up = cross(to_cam, right);
    // Flakes beyond the share showing shrink to nothing.
    let show = step(h1(seed, 9.0), k.z);
    let s = k.x * (0.6 + r.x * 0.8) * show;
    let c = (v.uv - vec2<f32>(0.5, 0.5)) * 2.0 * s;
    o.world_position = p + right * c.x + up * c.y;
    o.world_normal = to_cam;
    o.color = vec4<f32>(r.z, distance(p, cam), 0.0, 1.0);
    return o;
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let k = dad_param(1u);
    let r = length(f.uv - vec2<f32>(0.5, 0.5)) * 2.0;
    let a = clamp(1.0 - r, 0.0, 1.0);
    // Near flakes are big and soft, far ones fade into the dusk.
    let near = smoothstep(0.4, 1.5, f.color.g) * (1.0 - smoothstep(14.0, 26.0, f.color.g));
    let lit = dad_ambient() * 0.6 + dad_sun_color() * 0.25 + vec3<f32>(0.08, 0.07, 0.06);
    let col = (vec3<f32>(0.85, 0.9, 1.0) * lit + vec3<f32>(0.05, 0.04, 0.03)) * k.w;
    return vec4<f32>(col * a * a * near, 0.0);
}
"#;

/// Puffs of snow and sparkles: plain instanced spheres, lit softly, fading
/// with their scale (the CPU moves them: a pool of small bursts).
/// params[0]: colour (rgb), emissive (w)
pub const PUFF: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let c = dad_param(0u);
    var s = dad_surface(f);
    s.base_color = vec4<f32>(c.rgb, 1.0);
    s.roughness = 0.9;
    let lit = dad_lit(s, f);
    let rim = pow(1.0 - max(dot(f.world_normal, f.view_dir), 0.0), 2.0);
    return vec4<f32>(lit.rgb + c.rgb * (c.w + rim * 0.25 * dad_ambient()), 1.0);
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    /// The engine validates WGSL against its stub before the GPU; here the
    /// cheap checks: the required entry points, balanced braces, the
    /// `dad_vertex` only where the material says so.
    #[test]
    fn every_shader_has_its_entry_points() {
        for (name, src, vertex) in [
            ("snow", SNOW, false),
            ("sky", SKY, false),
            ("window", WINDOW, false),
            ("bulbs", BULBS, true),
            ("halo", HALO, true),
            ("flakes", FLAKES, true),
            ("puff", PUFF, false),
        ] {
            assert!(
                src.contains("fn dad_fragment(f: DadFragment) -> vec4<f32>"),
                "{name}"
            );
            assert_eq!(src.contains("fn dad_vertex("), vertex, "{name}");
            assert_eq!(src.matches('{').count(), src.matches('}').count(), "{name}");
            assert_eq!(src.matches('(').count(), src.matches(')').count(), "{name}");
            assert!(
                !src.contains("dad_param(0)") && !src.contains("dad_param(1)"),
                "{name}: use 0u"
            );
        }
    }
}
