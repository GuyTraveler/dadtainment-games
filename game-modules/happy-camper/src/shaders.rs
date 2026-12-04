//! Happy Camper's WGSL (the engine's material contract, docs/SDK3D.md in
//! DadTainment). Every effect is a function of position, uv and time,
//! with nothing simulated per frame but a few params, and nothing needs a
//! second pass, so the phone pays only for the pixels.
//!
//! - **Sky**: the day's dome. One shader for dawn, morning, afternoon, dusk
//!   and night (lib.rs moves the params with the activity's hour).
//! - **Water**: the river and the lake. It's the reference's river shader
//!   without its mirror pass: travelling
//!   sine waves for the normal (smooth, no value-noise cells), soft streaks
//!   along the flow, foam where the vertex colour's alpha says (rapids,
//!   the falls' pool), the sky by Fresnel, and sun glints. The banks'
//!   reflections are faked by a dark tint baked near the banks.
//! - **Falls**: the reference's soft waterfall sheet.
//! - **Foam**: a ring and a wake round each rock, one instanced draw.
//! - **Flames**: camera-facing cards whose flame shape is noise, rising.
//! - **Marshmallow**: its toast drawn on it, side by side (8 sectors).
//! - **Halo** and **Puff**: soft glows and small particles.

/// The sky dome (unlit, no fog).
/// params[0]: zenith (rgb), stars (w)
/// params[1]: horizon (rgb), haze height (w)
/// params[2]: sun colour (rgb), sun disc strength (w)
/// params[3]: towards the sun (xyz, unit), glow strength (w)
/// params[4]: below the horizon (rgb), unused
pub const SKY: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let d = normalize(f.world_position - dad_camera_position());
    let z = dad_param(0u);
    let h = dad_param(1u);
    let sc = dad_param(2u);
    let sd = dad_param(3u);
    let up = clamp(d.y, -0.2, 1.0);
    var c = mix(h.rgb, z.rgb, pow(clamp(up / max(h.w, 0.05), 0.0, 1.0), 0.6));
    // The sun's glow round it, warmer and wider low in the sky.
    let toward = max(dot(d, normalize(sd.xyz)), 0.0);
    c += sc.rgb * (pow(toward, 8.0) * 0.25 + pow(toward, 64.0) * 0.6) * sd.w;
    // The disc itself (about a degree across).
    c += sc.rgb * smoothstep(0.99975, 0.99988, toward) * sc.w;
    // Stars at night, fading towards the horizon.
    let cells = floor(d * 240.0);
    let s = dad_hash13(cells);
    let star = step(0.9968, s) * smoothstep(0.08, 0.45, d.y) * (0.65 + 0.35 * sin(dad_time() * 1.1 + s * 60.0));
    c += vec3<f32>(0.85, 0.88, 1.0) * star * z.w;
    // Soft clouds high up in the day: a slow drift.
    let q = d.xz / max(d.y, 0.08);
    let cl = smoothstep(0.55, 0.85, dad_noise3(vec3<f32>(q * 0.35 + vec2<f32>(dad_time() * 0.004, 0.0), 0.5)) * 0.7 + dad_noise3(vec3<f32>(q * 1.1, 1.7)) * 0.3);
    c = mix(c, mix(h.rgb, vec3<f32>(1.0, 1.0, 1.0), 0.6) * (0.75 + 0.25 * sc.rgb), cl * smoothstep(0.05, 0.3, d.y) * (1.0 - z.w) * 0.55);
    c = mix(c, dad_param(4u).rgb, smoothstep(0.0, -0.1, d.y));
    return vec4<f32>(c, 1.0);
}
"#;

/// Water: the river (uv: x across in metres from the middle, y along in
/// metres, so the flow follows the bends) and the lake (flow speed 0).
/// The vertex colour's rgb tints it (dark near the banks: their
/// reflections), its alpha is foam (rapids, the falls' pool).
/// params[0]: deep colour (rgb), streak strength (w)
/// params[1]: sky colour for the reflection (rgb), reflection strength (w)
/// params[2]: foam colour (rgb), flow speed m/s (w)
/// params[3]: glint colour (rgb), choppiness (w)
pub const WATER: &str = r#"
fn waves(p: vec2<f32>, t: f32, spd: f32) -> vec2<f32> {
    var g = vec2<f32>(0.0);
    var ks = array<vec3<f32>, 6>(
        vec3<f32>(0.9, 0.15, 0.30), vec3<f32>(0.6, -0.35, 0.22), vec3<f32>(1.7, 0.55, 0.12),
        vec3<f32>(2.3, -0.8, 0.08), vec3<f32>(4.1, 0.3, 0.05), vec3<f32>(5.3, -0.45, 0.04));
    for (var i = 0u; i < 6u; i = i + 1u) {
        let k = ks[i];
        let d = normalize(vec2<f32>(k.y, 1.0));
        let ph = dot(p, d) * k.x - t * (spd * k.x + 0.6 + f32(i) * 0.37) + f32(i) * 1.7;
        g = g + d * k.x * k.z * cos(ph);
    }
    return g;
}

fn soft(p: vec2<f32>) -> f32 {
    let a = sin(p.x * 1.3 + sin(p.y * 0.7)) * sin(p.y * 1.1 + sin(p.x * 0.9));
    let b = sin(p.x * 2.9 - p.y * 1.7 + 1.3) * sin(p.y * 3.3 + p.x * 0.6 + 0.4);
    let c = sin(p.x * 6.1 + p.y * 4.7 + 2.1) * sin(p.y * 5.9 - p.x * 3.1);
    return 0.5 + 0.5 * (a * 0.55 + b * 0.3 + c * 0.15);
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let t = dad_time();
    let p0 = dad_param(0u);
    let p1 = dad_param(1u);
    let p2 = dad_param(2u);
    let p3 = dad_param(3u);
    let spd = p2.w;
    // Flow space: across, along (downstream is -along: the uv's y grows
    // upstream to downstream, so the pattern moves towards +y).
    let fp = vec2<f32>(f.uv.x, f.uv.y - t * spd);
    let g = waves(vec2<f32>(f.uv.x, f.uv.y), t, spd) * 0.09 * p3.w;
    // (The flow space's axes in the world: the surface's own tangent
    // frame is near enough the world's for a normal this gentle.)
    let n = normalize(vec3<f32>(-g.x, 1.0, -g.y));
    let vd = f.view_dir;
    let ndv = max(dot(n, vd), 0.0);
    let fres = 0.04 + 0.96 * pow(1.0 - ndv, 5.0);
    let streak = smoothstep(0.55, 0.95, soft(vec2<f32>(fp.x * 1.6, fp.y * 0.18))) * p0.w;
    var body = p0.rgb * f.color.rgb * (1.0 + streak * 0.45);
    var s = dad_surface(f);
    s.base_color = vec4<f32>(body, 1.0);
    s.roughness = 0.35;
    s.reflectance = 0.2;
    s.normal = n;
    var c = dad_lit(s, f).rgb;
    // The sky in it (stronger at grazing angles), darker where the banks'
    // trees would be reflected (the vertex colour).
    c = mix(c, p1.rgb * mix(vec3<f32>(1.0), f.color.rgb, 0.7), clamp(fres * p1.w + 0.18 * p1.w, 0.0, 1.0));
    // The banks' pines reflected: dark green wedges along the water's edge
    // (the vertex colour says how near the bank), broken up by the ripples.
    let edge = clamp((1.0 - f.color.r) / 0.53, 0.0, 1.0);
    let trees = smoothstep(0.35, 0.75, soft(vec2<f32>(f.uv.y * 0.35 + g.x * 2.0, 2.7)));
    c = mix(c, c * vec3<f32>(0.42, 0.55, 0.42), edge * (0.35 + 0.5 * trees) * (1.0 - fres * 0.5));
    // Foam: white water where the vertex says, broken up by moving noise.
    let br = soft(vec2<f32>(fp.x * 3.0, fp.y * 1.4)) * 0.6 + soft(vec2<f32>(fp.x * 7.0, fp.y * 7.0)) * 0.4;
    let foam = smoothstep(0.25, 0.75, f.color.a * (0.45 + 0.9 * br));
    var sf = dad_surface(f);
    sf.base_color = vec4<f32>(p2.rgb, 1.0);
    sf.roughness = 0.95;
    sf.normal = vec3<f32>(0.0, 1.0, 0.0);
    c = mix(c, dad_lit(sf, f).rgb, foam);
    // Sun glints off the wave normals.
    let rd = reflect(-vd, n);
    let gl = pow(max(dot(rd, dad_sun_direction()), 0.0), 380.0);
    c += p3.rgb * gl * (1.0 - foam);
    return vec4<f32>(c, 1.0);
}
"#;

/// The soft waterfall sheet (uv.y: 0 at the lip, 1 at the foot).
/// params[0]: glassy colour (rgb), opacity at the lip (w)
/// params[1]: foam colour (rgb)
/// params[2]: x speed
pub const FALLS: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let t = dad_time();
    let uv = f.uv;
    let sp = dad_param(2u).x;
    let s1 = sin(uv.x * 61.0 + sin(uv.x * 13.0) * 2.0) * 0.5 + 0.5;
    let s2 = sin(uv.x * 23.0 + 1.7) * 0.5 + 0.5;
    let fall = fract(uv.y * 2.2 - t * sp + s2 * 0.4);
    let streak = smoothstep(0.35, 1.0, s1) * (0.6 + 0.4 * smoothstep(0.2, 0.8, fall));
    let white = clamp(smoothstep(0.35, 1.0, uv.y) * 0.65 + streak * 0.45 * smoothstep(0.08, 0.6, uv.y), 0.0, 1.0);
    var s = dad_surface(f);
    s.base_color = vec4<f32>(mix(dad_param(0u).rgb, dad_param(1u).rgb, white), 1.0);
    s.roughness = mix(0.15, 0.9, white);
    let lit = dad_lit(s, f).rgb;
    let edge = smoothstep(0.0, 0.06, uv.x) * smoothstep(1.0, 0.94, uv.x);
    let a = mix(dad_param(0u).w, 0.95, white) * edge;
    return vec4<f32>(lit + dad_param(1u).rgb * white * 0.15, a);
}
"#;

/// Foam round a rock: a flat quad on the water (uv 0..1; the rock at
/// (0.5, 0.3); the wake trails towards uv.y 1, downstream), instanced and
/// scaled per rock, alpha-blended.
/// params[0]: foam colour (rgb), strength (w)
pub const FOAM: &str = r#"
fn soft2(p: vec2<f32>) -> f32 {
    return 0.5 + 0.5 * sin(p.x * 1.7 + sin(p.y * 1.3)) * sin(p.y * 1.9 + sin(p.x * 1.1));
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let k = dad_param(0u);
    let t = dad_time();
    let q = (f.uv - vec2<f32>(0.5, 0.3)) * vec2<f32>(2.0, 3.0);
    let r = length(q);
    let seed = f.color.r * 40.0;
    // The ring: bright at the rock's edge (r ~ 0.36), fading out.
    let ring = smoothstep(0.28, 0.36, r) * (1.0 - smoothstep(0.36, 0.62, r));
    // The wake: a V of foam trailing downstream.
    let along = max(q.y, 0.0);
    let across = abs(q.x);
    let wake = exp(-pow(across - along * 0.32, 2.0) * 26.0) * smoothstep(0.1, 0.4, along) * (1.0 - smoothstep(0.9, 1.9, along));
    let br = soft2(vec2<f32>(q.x * 9.0 + seed, q.y * 6.0 - t * 2.5)) * 0.6 + soft2(vec2<f32>(q.x * 17.0, q.y * 15.0 - t * 4.0 + seed)) * 0.4;
    let a = clamp((ring * 1.1 + wake * 0.75) * (0.35 + 0.95 * br), 0.0, 1.0);
    let a2 = smoothstep(0.18, 0.7, a) * k.w;
    var s = dad_surface(f);
    s.base_color = vec4<f32>(k.rgb, 1.0);
    s.roughness = 0.95;
    s.normal = vec3<f32>(0.0, 1.0, 0.0);
    return vec4<f32>(dad_lit(s, f).rgb, a2);
}
"#;

/// Flames: a camera-facing card per instance (uv 0..1, bottom at v 1),
/// its shape and flicker from rising noise, additive.
/// params[0]: core colour (rgb), strength (w)
/// params[1]: edge colour (rgb), size (w: 0 hides)
pub const FLAMES: &str = r#"
fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let centre = v.instance_origin;
    let cam = dad_camera_position();
    var to_cam = cam - centre;
    to_cam.y = 0.0;
    to_cam = normalize(to_cam + vec3<f32>(0.0001, 0.0, 0.0));
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_cam));
    let size = dad_param(1u).w;
    let w = (v.uv.x - 0.5) * size * 0.9;
    let h = (1.0 - v.uv.y) * size * 1.6;
    o.world_position = centre + right * w + vec3<f32>(0.0, h, 0.0) + to_cam * 0.05;
    o.world_normal = to_cam;
    o.color = vec4<f32>(dad_hash13(floor(centre * 17.0)), 0.0, 0.0, 1.0);
    return o;
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p0 = dad_param(0u);
    let p1 = dad_param(1u);
    let t = dad_time();
    let seed = f.color.r * 30.0;
    let up = 1.0 - f.uv.y;
    let x = (f.uv.x - 0.5) * 2.0;
    let n = dad_noise3(vec3<f32>(f.uv.x * 3.0 + seed, up * 2.5 - t * 2.2, t * 0.4)) * 0.65 + dad_noise3(vec3<f32>(f.uv.x * 7.0, up * 6.0 - t * 4.0, seed)) * 0.35;
    // A teardrop that narrows as it rises, its edge torn by the noise.
    let width = (1.0 - up) * 0.9 + 0.1;
    let shape = 1.0 - smoothstep(width * 0.55, width, abs(x) + (n - 0.5) * 0.5);
    let fade = smoothstep(0.0, 0.08, up) * (1.0 - smoothstep(0.45, 1.0, up + (n - 0.5) * 0.4));
    let a = shape * fade;
    let core = smoothstep(0.35, 0.9, a) * (1.0 - smoothstep(0.2, 0.6, up));
    let c = mix(p1.rgb, p0.rgb, core) * a * p0.w;
    return vec4<f32>(c, 0.0);
}
"#;

/// A marshmallow, toasted side by side: uv.x goes round it (0..1), and
/// params[0..1] hold eight sectors' toast (0 white, 1 golden, 1.6 dark).
/// params[2]: the white (rgb), sparkle (w: the golden-brown moment)
pub const MARSH: &str = r#"
fn toast_at(u: f32) -> f32 {
    let a = dad_param(0u);
    let b = dad_param(1u);
    var s = array<f32, 8>(a.x, a.y, a.z, a.w, b.x, b.y, b.z, b.w);
    let x = fract(u) * 8.0;
    let i = u32(floor(x)) % 8u;
    let j = (i + 1u) % 8u;
    let k = fract(x);
    let kk = k * k * (3.0 - 2.0 * k);
    return mix(s[i], s[j], kk);
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p2 = dad_param(2u);
    let tst = toast_at(f.uv.x + 0.0625);
    let white = p2.rgb;
    let golden = vec3<f32>(0.86, 0.55, 0.22);
    let dark = vec3<f32>(0.33, 0.17, 0.07);
    var c = mix(white, golden, smoothstep(0.0, 1.0, tst));
    // A browner patch where it got too close, mottled.
    let mott = dad_noise3(f.world_position * 40.0);
    c = mix(c, dark, smoothstep(1.05, 1.6, tst + (mott - 0.5) * 0.25));
    // The ends stay paler (uv.y 0 and 1).
    let ends = smoothstep(0.0, 0.18, f.uv.y) * smoothstep(1.0, 0.82, f.uv.y);
    c = mix(white * 0.97, c, 0.35 + 0.65 * ends);
    var s = dad_surface(f);
    s.base_color = vec4<f32>(c, 1.0);
    s.roughness = 0.75;
    var o = dad_lit(s, f).rgb;
    // Soft and a little translucent: some light comes through.
    o += c * dad_ambient() * 0.25;
    o += vec3<f32>(1.0, 0.85, 0.5) * p2.w;
    return vec4<f32>(o, 1.0);
}
"#;

/// A soft round halo on a camera-facing quad (additive), instanced; its
/// size is the instance's scale times param 1.x.
/// params[0]: colour (rgb), strength (w)
/// params[1]: size (x), flicker (y)
pub const HALO: &str = r#"
fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let centre = v.instance_origin;
    let to_cam = normalize(dad_camera_position() - centre);
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_cam));
    let up = cross(to_cam, right);
    let k = dad_param(1u).x * length(o.world_position - centre) * 1.4142;
    let c = (v.uv - vec2<f32>(0.5, 0.5)) * 2.0 * k;
    o.world_position = centre + right * c.x + up * c.y + to_cam * (0.1 + k * 0.5);
    o.world_normal = to_cam;
    o.color = vec4<f32>(dad_hash13(floor(centre * 13.0)), 0.0, 0.0, 1.0);
    return o;
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let c = dad_param(0u);
    let fl = dad_param(1u).y;
    let r = length(f.uv - vec2<f32>(0.5, 0.5)) * 2.0;
    let a = pow(clamp(1.0 - r, 0.0, 1.0), 2.2);
    let flick = 1.0 - fl * (0.5 + 0.5 * sin(dad_time() * 7.3 + f.color.r * 40.0)) * (0.5 + 0.5 * sin(dad_time() * 3.1));
    return vec4<f32>(c.rgb * a * c.w * flick, 0.0);
}
"#;

/// Small particles (splashes, chips, smoke, sparks): instanced spheres,
/// lit softly, fading with their scale (the CPU moves them).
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

/// The rainbow over the falls' pool: an arc band (uv.y 0 inside .. 1
/// outside), additive and faint.
/// params[0]: x strength
pub const RAINBOW: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let k = dad_param(0u).x;
    let v = f.uv.y;
    let r = smoothstep(0.66, 1.0, v) * (1.0 - smoothstep(0.88, 1.0, v));
    let g = smoothstep(0.33, 0.6, v) * (1.0 - smoothstep(0.6, 0.8, v));
    let b = smoothstep(0.0, 0.2, v) * (1.0 - smoothstep(0.25, 0.45, v));
    let ends = smoothstep(0.0, 0.25, f.uv.x) * smoothstep(1.0, 0.75, f.uv.x);
    return vec4<f32>(vec3<f32>(r + g * 0.2, g + r * 0.15 + b * 0.1, b) * k * ends * 0.6, 0.0);
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    /// The engine validates WGSL with naga before the GPU; here the cheap
    /// checks: the entry points, balanced braces, `dad_vertex` only where
    /// the material says so.
    #[test]
    fn every_shader_has_its_entry_points() {
        for (name, src, vertex) in [
            ("sky", SKY, false),
            ("water", WATER, false),
            ("falls", FALLS, false),
            ("foam", FOAM, false),
            ("flames", FLAMES, true),
            ("marsh", MARSH, false),
            ("halo", HALO, true),
            ("puff", PUFF, false),
            ("rainbow", RAINBOW, false),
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
