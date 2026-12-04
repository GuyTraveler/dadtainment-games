//! The game's WGSL materials (docs/SDK3D.md's contract: the engine wraps
//! these functions with its bindings and entry points).
//!
//! The fireworks are stateless GPU particles: each shell is one static mesh
//! of camera-facing quads (the flash, the climb's sparks, the smoke puffs,
//! the stars), and `SHELL`'s vertex shader flies every one from the shell's
//! params and the clock alone (drag, gravity and wind in closed form). The
//! CPU sends a shell's params once, at its launch; nothing moves per frame.
//!
//! The bursts light the scene: the last four bursts (position, start
//! time, colour, strength) sit in params 8..15 of the sky, the water, the
//! ground, the trees and the town, and `flash_light` lights each of them
//! from there, bright for a moment and then fading, with a longer
//! afterglow on the clouds.

macro_rules! flash_wgsl {
    () => {
        r#"
// The bursts' light (params 8..15): four recent bursts, each its position
// and start time, then its colour and strength. Bright for a moment, then
// fading; `tail` (s) is how long its afterglow lingers.
fn flash_k(age: f32, tail: f32) -> f32 {
    let on = step(0.0, age);
    let a = max(age, 0.0);
    return on * smoothstep(0.0, 0.06, a) * (exp(-a / 0.4) * 0.7 + exp(-a / tail) * 0.3);
}

fn flash_light(p: vec3<f32>, n: vec3<f32>, wrap: f32, tail: f32) -> vec3<f32> {
    var c = vec3<f32>(0.0);
    let t = dad_time();
    for (var i = 0u; i < 4u; i = i + 1u) {
        let a = dad_param(8u + i * 2u);
        let b = dad_param(9u + i * 2u);
        let k = flash_k(t - a.w, tail);
        let d = a.xyz - p;
        let r2 = max(dot(d, d), 1.0);
        let l = d * inverseSqrt(r2);
        let ndl = clamp((dot(n, l) + wrap) / (1.0 + wrap), 0.0, 1.0);
        c = c + b.rgb * (b.w * k * ndl / (1.0 + r2 / 40000.0));
    }
    return c;
}
"#
    };
}

/// The night sky: a gradient from the horizon up, a warm glow of town
/// light low down, the moon and its halo, the Milky Way, twinkling stars,
/// and a thin cloud deck lit by the moon and by the bursts (an afterglow
/// that lingers on the clouds).
/// Params: 0 zenith, w stars; 1 horizon, w Milky Way; 2 town glow, w its
/// strength; 3 towards the moon, w its brightness; 4 x cloud cover, y
/// their moonlit brightness, z their height (m), w drift; 5 moonlight.
/// 8..15 the bursts. Texture 0: the engine's noise.
pub const SKY: &str = concat!(
    flash_wgsl!(),
    r#"
fn hash33(q: vec3<f32>) -> vec3<f32> {
    var x = fract(q * vec3<f32>(0.1031, 0.1030, 0.0973));
    x = x + dot(x, x.yxz + 33.33);
    return fract((x.xxy + x.yxx) * x.zyx);
}

fn stars(d: vec3<f32>) -> vec3<f32> {
    let q = d * 420.0;
    let h = hash33(floor(q));
    let f = fract(q) - 0.5 - (h - 0.5) * 0.6;
    let s = smoothstep(0.12, 0.0, length(f)) * step(0.968, h.x);
    let tw = 0.75 + 0.25 * sin(dad_time() * (0.8 + h.y * 2.0) + h.z * 40.0);
    let tint = mix(vec3<f32>(0.7, 0.8, 1.0), vec3<f32>(1.0, 0.86, 0.72), h.z);
    return tint * s * tw * (0.6 + 3.0 * h.y * h.y);
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let d = -f.view_dir;
    let p0 = dad_param(0u);
    let p1 = dad_param(1u);
    let p2 = dad_param(2u);
    let m = dad_param(3u);
    let cl = dad_param(4u);
    let moonc = dad_param(5u).rgb;
    let up = clamp(d.y, 0.0, 1.0);
    var c = mix(p1.rgb, p0.rgb, pow(up, 0.42));
    // The town's light, low in the sky.
    c = c + p2.rgb * p2.w * exp(-up * 16.0);
    // The moon's halo.
    let md = normalize(m.xyz);
    let mm = max(dot(d, md), 0.0);
    c = c + moonc * (pow(mm, 500.0) * 0.35 + pow(mm, 40.0) * 0.05 + pow(mm, 6.0) * 0.012) * m.w;
    // The Milky Way: a soft band of light with dark lanes.
    let axis = normalize(vec3<f32>(0.42, 0.55, 0.72));
    let band = 1.0 - abs(dot(d, axis));
    let mwn = dad_tex0_lod(vec2<f32>(atan2(d.x, -d.z) * 0.9, d.y * 1.6), 0.0);
    let lanes = smoothstep(0.35, 0.75, mwn.y);
    let mw = pow(band, 8.0) * (0.35 + 0.65 * mwn.x) * (1.0 - 0.6 * lanes) * p1.w;
    c = c + vec3<f32>(0.05, 0.055, 0.075) * mw * smoothstep(0.0, 0.2, d.y);
    // Stars (fainter in the town's glow), a little denser in the band.
    let starry = smoothstep(-0.01, 0.18, d.y) * (1.0 - 0.6 * p2.w * exp(-up * 8.0));
    c = c + stars(d) * p0.w * starry * (1.0 + 1.5 * pow(band, 10.0) * p1.w);
    // The moon's disc, with faint maria.
    let disc = smoothstep(0.99984, 0.99988, mm);
    let mq = (d - md * mm) * 5000.0;
    let maria = 0.82 + 0.18 * sin(mq.x * 0.9 + sin(mq.z * 1.3)) * sin(mq.y * 1.1);
    c = c + vec3<f32>(1.0, 0.97, 0.9) * disc * 6.0 * m.w * maria;
    // The cloud deck: where the view meets a plane cl.z above, the noise
    // makes thin clouds; the moon silvers them, the bursts light them.
    let cam = dad_camera_position();
    let dy = max(d.y, 0.015);
    let reach = cl.z / dy;
    let cp = cam + d * reach;
    let uv = cp.xz * 0.00045 + vec2<f32>(cl.w * dad_time(), 0.0);
    let n1 = dad_tex0_lod(uv, 0.0);
    let n2 = dad_tex0_lod(uv * 3.1 + vec2<f32>(0.37, 0.11), 0.0);
    let shape = n1.x * 0.65 + n2.y * 0.35;
    let dens = smoothstep(1.0 - cl.x * 0.75, 1.0 - cl.x * 0.75 + 0.3, shape) * smoothstep(0.015, 0.12, d.y) * exp(-reach / 14000.0);
    let lit = moonc * 0.028 * cl.y * (0.45 + 0.55 * pow(mm, 3.0) + 0.8 * pow(mm, 30.0));
    let glow = flash_light(cp, vec3<f32>(0.0, -1.0, 0.0), 1.0, 2.8) * 0.5;
    let cloud = lit * (0.7 + 0.5 * n2.z) + glow * (0.4 + 0.6 * n2.z);
    c = mix(c, cloud + c * 0.3, dens * 0.75);
    // Below the horizon (seen only at the edges): the far haze.
    c = mix(c, p1.rgb * 0.7, smoothstep(0.0, -0.05, d.y));
    return vec4<f32>(c, 1.0);
}
"#
);

/// The bay's water: the mirror view's reflection (or the sky's colours
/// when it's off), smeared into columns by the ripples the way lights on
/// water are, a Fresnel blend over a dark body, the moon's glitter path,
/// and every burst's own glitter on the ripples beneath it.
/// Params: 0 the deep colour, w reflection strength; 1 x mirror on, y
/// ripples, z the smear (uv), w the moon's glitter; 2 the sky low; 3 the
/// sky high; 4 towards the moon; 5 moonlight. 8..15 the bursts.
/// Textures: 0 the mirror view, 1 the engine's noise.
pub const WATER: &str = concat!(
    flash_wgsl!(),
    r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let t = dad_time();
    let p = f.world_position.xz;
    let cam = dad_camera_position();
    let dist = length(f.world_position - cam);
    let p1 = dad_param(1u);
    // Ripples: three scrolling layers of the engine's noise, calmer far
    // away (where they would only shimmer).
    let a = dad_tex1_lod(p * 0.018 + vec2<f32>(t * 0.004, t * 0.003), 0.0);
    let b = dad_tex1_lod(p * 0.061 + vec2<f32>(-t * 0.008, t * 0.006), 0.0);
    let c3 = dad_tex1_lod(p * 0.21 + vec2<f32>(t * 0.018, -t * 0.013), 0.0);
    let amp = p1.y / (1.0 + dist * 0.003);
    let g = ((a.xy - 0.5) * 0.5 + (b.zw - 0.5) * 0.35 + (c3.xy - 0.5) * 0.25) * amp;
    let n = normalize(vec3<f32>(-g.x, 1.0, -g.y));
    let v = f.view_dir;
    let ndv = max(dot(n, v), 0.0);
    let fres = 0.03 + 0.97 * pow(1.0 - ndv, 5.0);
    let rdir = reflect(-v, n);
    // The mirror, smeared up and down a little: lights on rippled water
    // stretch into columns.
    let ruv = vec2<f32>(f.screen_uv.x, 1.0 - f.screen_uv.y) + vec2<f32>(g.x * 0.08, g.y * 0.2);
    let s = p1.z;
    var mir = vec3<f32>(0.0);
    var wts = array<f32, 5>(0.12, 0.22, 0.32, 0.22, 0.12);
    for (var k = 0u; k < 5u; k = k + 1u) {
        let o = (f32(k) - 2.0) * s;
        mir = mir + dad_tex0_lod(clamp(ruv + vec2<f32>(0.0, o), vec2<f32>(0.001), vec2<f32>(0.999)), 0.0).rgb * wts[k];
    }
    let skyc = mix(dad_param(2u).rgb, dad_param(3u).rgb, pow(clamp(rdir.y, 0.0, 1.0), 0.45));
    let refl = mix(skyc, mir, p1.x);
    let body = dad_param(0u).rgb * (0.6 + 0.4 * ndv) + dad_param(0u).rgb * flash_light(f.world_position, n, 0.5, 1.0) * 6.0;
    var c = mix(body, refl, clamp(fres * dad_param(0u).w, 0.0, 1.0));
    // The moon's glitter path.
    let md = normalize(dad_param(4u).xyz);
    let moonc = dad_param(5u).rgb;
    // Glitter comes from the small waves' steeper slopes (which the
    // mirror's gentle wobble leaves out): a column of sparkles under the
    // moon, and under each burst. Calmer close to the jetty.
    let gs = ((b.zw - 0.5) * 0.7 + (c3.xy - 0.5) * 0.7) * 0.85 / (1.0 + dist * 0.0006);
    let rg = reflect(-v, normalize(vec3<f32>(-gs.x, 1.0, -gs.y)));
    let far = smoothstep(25.0, 160.0, dist);
    c = c + moonc * pow(max(dot(rg, md), 0.0), 220.0) * p1.w * 0.16 * (0.2 + 0.8 * far);
    // Each burst glitters on the ripples beneath it (the reflection that
    // stays even without the mirror view).
    for (var i = 0u; i < 4u; i = i + 1u) {
        let la = dad_param(8u + i * 2u);
        let lb = dad_param(9u + i * 2u);
        let k = flash_k(t - la.w, 1.2);
        let l = normalize(la.xyz - f.world_position);
        c = c + lb.rgb * lb.w * k * pow(max(dot(rg, l), 0.0), 160.0) * 1.2 * far;
    }
    return vec4<f32>(c, 1.0);
}
"#
);

/// The far shores: forest canopy, rock on the steep slopes, snow above the
/// snow line, wet dark earth at the water's edge; moonlit, and lit by the
/// bursts. Params: 0 forest, 1 rock, 2 x snow line (m). 8..15 the bursts.
/// Texture 0: the engine's noise.
pub const GROUND: &str = concat!(
    flash_wgsl!(),
    r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    var s = dad_surface(f);
    let p = f.world_position;
    let slope = 1.0 - f.world_normal.y;
    let n1 = dad_tex0_lod(p.xz * 0.0031, 0.0);
    let n2 = dad_tex0_lod(p.xz * 0.027, 0.0);
    var col = dad_param(0u).rgb * (0.55 + 0.9 * n2.x * n1.y);
    col = mix(col, dad_param(1u).rgb * (0.7 + 0.5 * n2.y), smoothstep(0.32, 0.6, slope + (n1.x - 0.5) * 0.35));
    let snow = smoothstep(dad_param(2u).x - 80.0, dad_param(2u).x + 60.0, p.y + (n1.z - 0.5) * 180.0) * (1.0 - smoothstep(0.5, 0.85, slope));
    col = mix(col, vec3<f32>(0.6, 0.65, 0.75), snow);
    col = mix(col, vec3<f32>(0.03, 0.028, 0.025), 1.0 - smoothstep(0.3, 1.6, p.y));
    s.base_color = vec4<f32>(col, 1.0);
    s.roughness = mix(0.92, 0.6, snow);
    var c = dad_lit(s, f).rgb;
    c = c + col * flash_light(p, f.world_normal, 0.4, 1.2);
    return vec4<f32>(c, 1.0);
}
"#
);

/// Trees: their vertex colour, moonlit tips (the colour's alpha is how far
/// up the tree), lit by the bursts. Params: 0 a tint. 8..15 the bursts.
pub const TREE: &str = concat!(
    flash_wgsl!(),
    r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    var s = dad_surface(f);
    let col = f.color.rgb * dad_param(0u).rgb * (0.6 + 0.35 * f.color.a);
    s.base_color = vec4<f32>(col, 1.0);
    s.roughness = 0.9;
    var c = dad_lit(s, f).rgb;
    c = c + col * flash_light(f.world_position, f.world_normal, 0.6, 1.2);
    return vec4<f32>(c, 1.0);
}
"#
);

/// The town, boats, quays and the lighthouse: the vertex colour, and its
/// alpha says what a face is: walls with windows (under 1/3, the rest a
/// seed), plain (to 2/3), roofs (above). Walls' uv is in metres (along,
/// up): a grid of windows, some lit warm. Params: 0 x the share of windows
/// lit, y their brightness. 8..15 the bursts.
pub const TOWN: &str = concat!(
    flash_wgsl!(),
    r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    var s = dad_surface(f);
    let a = f.color.a;
    var col = f.color.rgb;
    var emit = vec3<f32>(0.0);
    s.roughness = 0.85;
    if (a < 0.33) {
        let seed = a * 3.0;
        let cell = floor(f.uv / vec2<f32>(3.0, 3.2));
        let fr = fract(f.uv / vec2<f32>(3.0, 3.2));
        let win = step(0.3, fr.x) * step(fr.x, 0.7) * step(0.32, fr.y) * step(fr.y, 0.82);
        let h = dad_hash13(vec3<f32>(cell, seed * 97.0));
        let lit = step(1.0 - dad_param(0u).x, h);
        let warm = mix(vec3<f32>(1.0, 0.55, 0.22), vec3<f32>(1.0, 0.8, 0.5), fract(h * 7.31));
        emit = warm * lit * win * dad_param(0u).y * (0.7 + 0.6 * fract(h * 3.7));
        col = mix(col, vec3<f32>(0.02, 0.022, 0.03), win * (1.0 - lit));
        s.roughness = mix(0.85, 0.2, win);
    } else if (a > 0.66) {
        s.roughness = 0.7;
    }
    s.base_color = vec4<f32>(col, 1.0);
    s.emissive = emit;
    var c = dad_lit(s, f).rgb;
    c = c + col * flash_light(f.world_position, f.world_normal, 0.2, 1.2);
    return vec4<f32>(c, 1.0);
}
"#
);

/// A soft camera-facing light, one instance each: street lamps, the
/// jetty's lanterns, the barges' lamps, the lighthouse, mast lights. Each
/// instance's size is its scale. Params: 0 colour, w strength; 1 x a slow
/// breathing (0: steady).
pub const LAMP: &str = r#"
fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let size = length(o.world_position - v.instance_origin) / max(length(v.position.xy), 1e-4);
    let to = normalize(dad_camera_position() - v.instance_origin);
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to));
    let up = cross(to, right);
    o.world_position = v.instance_origin + to * size * 0.5 + (right * v.position.x + up * v.position.y) * size;
    o.world_normal = to;
    o.uv1 = vec2<f32>(dad_hash13(floor(v.instance_origin * 3.0)) * 6.2831, 0.0);
    return o;
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let q = f.uv * 2.0 - 1.0;
    let r = length(q);
    let core = pow(max(1.0 - r * 4.0, 0.0), 2.0);
    let glow = pow(max(1.0 - r, 0.0), 3.0);
    let c = dad_param(0u);
    let br = 1.0 + dad_param(1u).x * 0.25 * sin(dad_time() * 1.3 + f.uv1.x);
    return vec4<f32>(c.rgb * c.w * (glow * 0.35 + core * 3.0) * br, 0.0);
}
"#;

/// The aim: a soft ring in the sky where a player's next shell will burst,
/// in their colour, turning slowly. Params: 0 colour, w strength.
pub const AIM: &str = r#"
fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let size = length(o.world_position - v.instance_origin) / max(length(v.position.xy), 1e-4);
    let to = normalize(dad_camera_position() - v.instance_origin);
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to));
    let up = cross(to, right);
    o.world_position = v.instance_origin + (right * v.position.x + up * v.position.y) * size;
    o.world_normal = to;
    return o;
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let q = f.uv * 2.0 - 1.0;
    let r = length(q);
    let c = dad_param(0u);
    let ring = smoothstep(0.74, 0.82, r) * (1.0 - smoothstep(0.9, 0.98, r));
    let ang = atan2(q.y, q.x);
    let dash = 0.45 + 0.55 * step(0.45, fract(ang * 1.9099 + dad_time() * 0.12));
    let pip = (1.0 - smoothstep(0.05, 0.12, r)) * 0.8;
    let fill = (1.0 - smoothstep(0.2, 0.85, r)) * 0.06;
    return vec4<f32>(c.rgb * c.w * (ring * dash + pip + fill), 0.0);
}
"#;

/// A shell: its flash, its climb, its smoke and its stars, flown from its
/// params and the clock. Each quad's role is the whole part of uv1.x (0
/// flash, 1 climb, 2 smoke, 3 stars) with its place among its kind as the
/// fraction; uv1.y and the vertex colour are five random numbers.
/// Params: 0 launch time, burst time, kind, size; 1 from (xyz), w a seed;
/// 2 the burst (xyz), w its stars' life (s); 3 colour, w brightness;
/// 4 inner colour, w 1 with inner stars; 5 ember colour, w glitter;
/// 6 wind (xyz), w smoke; 7 the ring's or heart's facing (xyz), w stars.
/// Kinds: 0 peony, 1 chrysanthemum, 2 ring, 3 crackle, 4 comets, 5 willow,
/// 6 heart.
pub const SHELL: &str = r#"
const SH_TAU: f32 = 6.2831853;
const SH_GOLDEN: f32 = 2.3999632;
const SH_G: f32 = 9.0;

fn h1(x: f32) -> f32 {
    return fract(sin(x * 127.1 + 311.7) * 43758.5453);
}

// Flight under gravity and wind with air drag k, in closed form: the
// velocity relaxes from v0 towards the drift acc / k.
fn fly(p0: vec3<f32>, v0: vec3<f32>, k: f32, acc: vec3<f32>, t: f32) -> vec3<f32> {
    let vt = acc / k;
    return p0 + vt * t + (v0 - vt) * (1.0 - exp(-k * t)) / k;
}

// The climb: from the barge to the burst, slowing as it rises.
fn climb(t: f32) -> vec3<f32> {
    let p0 = dad_param(0u);
    let start = dad_param(1u).xyz;
    let to = dad_param(2u).xyz;
    let u = clamp((t - p0.x) / max(p0.y - p0.x, 0.1), 0.0, 1.0);
    let e = 1.0 - (1.0 - u) * (1.0 - u);
    let wob = sin(u * 11.0 + dad_param(1u).w * 40.0) * 0.5 * u;
    return vec3<f32>(mix(start.x, to.x, u) + wob, mix(start.y, to.y, e), mix(start.z, to.z, u));
}

// The comets' paths (kind 4): seven fanned out from the barge.
fn comet_v(c: f32, size: f32, seed: f32) -> vec3<f32> {
    let fan = (c - 3.0) / 3.0;
    return vec3<f32>(fan * 15.0 + (h1(c + seed * 9.0) - 0.5) * 6.0, 60.0 + h1(c * 3.1 + seed) * 12.0, (h1(c * 5.7 + seed) - 0.5) * 10.0) * size;
}

fn comet_at(c: f32, t: f32) -> vec3<f32> {
    let p0 = dad_param(0u);
    let acc = vec3<f32>(0.0, -SH_G, 0.0) + dad_param(6u).xyz * 0.3;
    return fly(dad_param(1u).xyz, comet_v(c, p0.w, dad_param(1u).w), 0.3, acc, max(t, 0.0));
}

fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let p0 = dad_param(0u);
    let now = dad_time();
    let kind = i32(p0.z + 0.5);
    let size = p0.w;
    let seed = dad_param(1u).w;
    let to = dad_param(2u).xyz;
    let life = dad_param(2u).w;
    let ca = dad_param(3u);
    let cb = dad_param(4u);
    let cc = dad_param(5u);
    let wind = dad_param(6u).xyz;
    let face = dad_param(7u);
    let n = max(face.w, 1.0);
    let role = floor(v.uv1.x + 0.001);
    let frac = v.uv1.x - role;
    let r = v.color;
    let tau = now - p0.y;
    var head = to;
    var tail = to;
    var col = vec3<f32>(0.0);
    var col_tail = vec3<f32>(0.0);
    var w = 0.0;
    var soft = 0.0;

    if (role < 0.5) {
        // The burst's flash: a soft glow at its heart for a moment.
        if (tau >= 0.0 && tau < 0.7 && kind != 4) {
            let k = exp(-tau / 0.09);
            col = mix(vec3<f32>(1.0, 0.92, 0.8), ca.rgb, 0.4) * k * 1.6;
            w = (7.0 + 6.0 * size) * (0.55 + 0.45 * k);
            soft = 1.0;
        }
    } else if (role < 1.5) {
        // The climb: the shell's glowing head, and the sparks it sheds.
        let j = floor(frac * 28.0 + 0.5);
        let te = now - j * 0.045;
        let since = now - te;
        if (kind != 4 && te >= p0.x && te < p0.y) {
            let base = climb(te);
            if (j < 0.5) {
                head = base;
                tail = climb(max(te - 0.08, p0.x));
                col = vec3<f32>(1.0, 0.75, 0.4) * 3.0;
                w = 0.5;
            } else {
                let rv = (r.xyz - 0.5) * 4.0;
                let acc = vec3<f32>(0.0, -SH_G, 0.0) + wind;
                head = fly(base, rv, 1.0, acc, since);
                tail = fly(base, rv, 1.0, acc, max(since - 0.04, 0.0));
                let fade = max(1.0 - since / 1.1, 0.0);
                col = vec3<f32>(1.0, 0.55, 0.2) * 1.6 * fade * fade * (0.5 + h1(floor(now * 14.0) + j));
                w = 0.28;
            }
            col_tail = col * 0.4;
        }
    } else if (role < 2.5) {
        // Smoke: puffs drifting off on the wind, lit by the burst at first,
        // then faint grey in the moonlight.
        if (tau > 0.0 && tau < 10.0) {
            let dir = normalize(r.xyz - 0.5 + vec3<f32>(0.0, 0.001, 0.0));
            let reach = 30.0 * size;
            head = to + dir * reach * 0.6 * (1.0 - exp(-tau * 1.4)) + wind * tau + vec3<f32>(0.0, 0.9 * tau, 0.0);
            tail = head;
            let fade = smoothstep(0.0, 0.6, tau) * (1.0 - smoothstep(3.5, 10.0, tau)) * dad_param(6u).w;
            col = (ca.rgb * ca.w * 0.014 * exp(-tau / 0.9) + vec3<f32>(0.0035, 0.004, 0.0065)) * fade;
            w = reach * (0.4 + 0.07 * tau) * (0.7 + 0.6 * r.w);
            soft = 1.0;
        }
    } else {
        // The stars.
        let i = floor(frac * n + 0.5);
        let rl = life * (0.78 + 0.44 * r.x);
        let acc_base = vec3<f32>(0.0, -SH_G, 0.0);
        if (kind == 4) {
            // Comets: seven heads rising in a fan from the launch, each
            // splitting in four at the burst, with glitter along the way.
            let since = now - p0.x;
            let c = i - floor(i / 7.0) * 7.0;
            if (i < 7.0) {
                if (since >= 0.0 && tau < 0.05) {
                    head = comet_at(c, since);
                    tail = comet_at(c, since - 0.55);
                    col = vec3<f32>(1.0, 0.9, 0.72) * ca.w * 0.9;
                    col_tail = vec3<f32>(1.0, 0.55, 0.2) * ca.w * 0.25;
                    w = 1.2;
                }
            } else if (i < 35.0) {
                if (tau >= 0.0 && tau < 1.4) {
                    let q = floor((i - 7.0) / 7.0);
                    let ang = q * SH_TAU * 0.25 + c * 0.7 + seed * 6.0;
                    let dir = vec3<f32>(cos(ang), sin(ang), 0.35 * sin(ang * 1.7));
                    let start = comet_at(c, p0.y - p0.x);
                    head = fly(start, dir * 32.0 * size, 2.2, acc_base, tau);
                    tail = fly(start, dir * 32.0 * size, 2.2, acc_base, max(tau - 0.12, 0.0));
                    let env = smoothstep(0.0, 0.04, tau) * (1.0 - smoothstep(0.7, 1.4, tau));
                    col = mix(vec3<f32>(1.0, 0.95, 0.85), ca.rgb, 0.5) * ca.w * env;
                    col_tail = col * 0.3;
                    w = 0.8;
                }
            } else {
                let span = max(p0.y - p0.x, 0.1);
                let te = r.y * span;
                let age = since - te;
                if (age >= 0.0 && age < 0.9) {
                    let base = comet_at(c, te);
                    let rv = (r.xzw - 0.5) * 7.0;
                    head = fly(base, rv, 1.5, acc_base, age);
                    tail = fly(base, rv, 1.5, acc_base, max(age - 0.05, 0.0));
                    let fade = 1.0 - age / 0.9;
                    col = vec3<f32>(1.0, 0.72, 0.35) * 1.8 * fade * fade * (0.4 + 0.9 * h1(floor(now * 18.0) + i));
                    col_tail = col * 0.3;
                    w = 0.32;
                }
            }
        } else if (tau >= 0.0 && tau < rl) {
            // An evenly spread sphere of stars (a Fibonacci sphere).
            let zz = clamp(1.0 - (2.0 * i + 1.0) / n + (r.z - 0.5) * 0.8 / n, -1.0, 1.0);
            let rr = sqrt(max(1.0 - zz * zz, 0.0));
            let ph = i * SH_GOLDEN + r.w * 0.25;
            var dir = vec3<f32>(rr * cos(ph), zz, rr * sin(ph));
            var speed = 88.0 * size * (0.94 + 0.12 * r.y);
            var k = 2.3;
            var trail = 0.07;
            var c = ca.rgb;
            var ct = ca.rgb * 0.35;
            var width = 1.0;
            var glit = 0.0;
            var ember = 0.5;
            let inner = cb.w > 0.5 && (i - floor(i / 4.0) * 4.0) < 0.5;
            // The ring's and heart's plane, facing the audience.
            let fz = normalize(face.xyz);
            let fx = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), fz));
            let fy = cross(fz, fx);
            let th = frac * SH_TAU + (r.z - 0.5) * 0.04;
            if (kind == 1) {
                trail = 0.42;
                width = 0.85;
                glit = 1.0;
                ct = mix(ca.rgb, cc.rgb, 0.6) * 0.5;
            } else if (kind == 2) {
                if (!inner) {
                    dir = fx * cos(th) + fy * sin(th);
                    speed = 82.0 * size * (0.98 + 0.04 * r.y);
                    trail = 0.09;
                }
            } else if (kind == 3) {
                speed = speed * 0.72;
                trail = 0.05;
            } else if (kind == 5) {
                speed = 66.0 * size * (0.9 + 0.2 * r.y);
                k = 1.45;
                trail = min(tau, 1.15);
                width = 0.75;
                glit = 0.7;
                ember = 1.0;
                ct = cc.rgb * 0.55;
            } else if (kind == 6) {
                let hx = 16.0 * sin(th) * sin(th) * sin(th);
                let hy = 13.0 * cos(th) - 5.0 * cos(2.0 * th) - 2.0 * cos(3.0 * th) - cos(4.0 * th);
                dir = (fx * hx + fy * hy) / 17.0;
                speed = 85.0 * size;
                trail = 0.08;
                c = select(cb.rgb, ca.rgb, hx < 0.0);
                ct = c * 0.35;
            }
            if (inner) {
                speed = speed * select(0.45, 0.32, kind == 2);
                c = cb.rgb;
                ct = cb.rgb * 0.35;
                width = 0.85;
            }
            let acc = acc_base + wind * k;
            let v0 = dir * speed;
            head = fly(to, v0, k, acc, tau);
            tail = fly(to, v0, k, acc, max(tau - trail, 0.0));
            var env = smoothstep(0.0, 0.05, tau) * (1.0 - smoothstep(0.6 * rl, rl, tau));
            // White-hot at first, fading to embers at the end.
            c = mix(vec3<f32>(1.0, 0.95, 0.85), c, smoothstep(0.0, 0.3, tau));
            c = mix(c, cc.rgb, smoothstep(0.4 * rl, rl, tau) * 0.7 * ember);
            if (kind == 3) {
                // Crackles: late in life each star pops in tiny flashes.
                let late = smoothstep(0.35 * rl, 0.5 * rl, tau);
                let pop = step(0.6, h1(floor(now * 20.0 + r.z * 10.0) + i * 7.13));
                let jit = (vec3<f32>(h1(i + floor(now * 20.0)), h1(i * 1.3 + 2.0), h1(i * 2.1 + 5.0)) - 0.5) * 5.0 * late;
                head = head + jit;
                tail = tail + jit;
                env = env * mix(1.0, pop * 2.6, late);
                c = mix(c, vec3<f32>(1.0, 0.95, 0.8), late);
                width = mix(width, 1.25, late);
            }
            env = env * (1.0 - glit * 0.45 + glit * 0.9 * h1(floor(now * 15.0) + i * 1.7));
            col = c * ca.w * env;
            col_tail = ct * ca.w * env;
            w = width * (0.75 + 0.5 * r.w);
        }
    }

    // A camera-facing capsule from the tail to the head, never thinner
    // than about a pixel and a half (thinner would twinkle), keeping its
    // light when widened.
    let cam = dad_camera_position();
    let dist = length(cam - head);
    let wd = max(w, dist * 0.0016);
    let keep = select(1.0, (w / wd) * (w / wd) * 0.6 + 0.4 * (w / wd), w > 0.0 && soft < 0.5);
    let axis = head - tail;
    let len = length(axis);
    let to_cam = normalize(cam - head);
    let dir = select(vec3<f32>(0.0, 1.0, 0.0), axis / max(len, 1e-5), len > 1e-4);
    var side = cross(dir, to_cam);
    if (length(side) < 1e-4) {
        side = cross(vec3<f32>(1.0, 0.0, 0.0), to_cam);
    }
    side = normalize(side);
    let a = tail - dir * wd;
    let b = head + dir * wd;
    let on = select(0.0, 1.0, w > 0.0);
    o.world_position = mix(a, b, v.uv.y) + side * (v.uv.x * 2.0 - 1.0) * wd * on;
    o.world_normal = to_cam;
    o.uv = v.uv;
    o.uv1 = vec2<f32>(len, wd);
    o.color = vec4<f32>(mix(col_tail, col, v.uv.y) * keep, soft);
    return o;
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let len = f.uv1.x;
    let w = max(f.uv1.y, 1e-3);
    let s = f.uv.y * (len + 2.0 * w) - w;
    let xw = (f.uv.x * 2.0 - 1.0) * w;
    let ds = max(max(-s, s - len), 0.0);
    let d = length(vec2<f32>(xw, ds)) / w;
    let soft = pow(max(1.0 - d, 0.0), 2.2);
    let hard = (exp(-d * d * 5.0) * 0.55 + exp(-d * d * 28.0) * 1.3) * max(1.0 - d, 0.0);
    let k = mix(hard, soft, f.color.a);
    return vec4<f32>(f.color.rgb * k, 0.0);
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shader_defines_its_fragment_and_avoids_reserved_names() {
        for (name, src) in [
            ("sky", SKY),
            ("water", WATER),
            ("ground", GROUND),
            ("tree", TREE),
            ("town", TOWN),
            ("lamp", LAMP),
            ("aim", AIM),
            ("shell", SHELL),
        ] {
            assert!(src.contains("fn dad_fragment("), "{name}");
            // Only the engine's names start with dad_ (the entry points
            // excepted).
            for line in src.lines().filter(|l| l.trim_start().starts_with("fn ")) {
                let f = line
                    .trim_start()
                    .trim_start_matches("fn ")
                    .split('(')
                    .next()
                    .unwrap();
                assert!(
                    !f.starts_with("dad_") || f == "dad_fragment" || f == "dad_vertex",
                    "{name}: {f}"
                );
            }
        }
        // The lit materials read the bursts' lights.
        for src in [SKY, WATER, GROUND, TREE, TOWN] {
            assert!(src.contains("fn flash_light("));
        }
    }
}
