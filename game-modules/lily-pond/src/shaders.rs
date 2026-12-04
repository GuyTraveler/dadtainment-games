//! The game's WGSL materials (docs/SDK3D.md's contract: the engine wraps
//! these functions with its bindings and entry points).

/// The sky: a gradient from the horizon up, the sun's (or moon's) warm
/// glow and disc, soft drifting clouds lit from the sun's side, stars.
/// Params: 0 zenith, 1 horizon, 2 towards the sun (xyz), w: the disc's
/// size (a cosine); 3 the sun's colour, w: its glow; 4 x stars, y clouds,
/// z moon (1: a pale disc), w the clouds' brightness; 5 below the horizon.
pub const SKY: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let dir = normalize(f.world_position - dad_camera_position());
    let h = dir.y;
    let sun = dad_param(2u);
    let sc = dad_param(3u);
    let o = dad_param(4u);
    let hor = dad_param(1u).rgb;
    var c = mix(hor, dad_param(0u).rgb, pow(clamp(h, 0.0, 1.0), 0.5));
    let sd = max(dot(dir, normalize(sun.xyz)), 0.0);
    c = c + sc.rgb * (pow(sd, 5.0) * 0.3 + pow(sd, 40.0) * 0.7) * sc.w * (1.0 - 0.5 * clamp(h, 0.0, 1.0));
    // Clouds: soft streaks, lit warm on the sun's side.
    let cp = dir.xz / max(h + 0.1, 0.05);
    let n = dad_noise3(vec3<f32>(cp * vec2<f32>(0.5, 1.1) + vec2<f32>(dad_time() * 0.003, 0.0), 0.0)) * 0.65 + dad_noise3(vec3<f32>(cp * 1.9, 2.3)) * 0.35;
    let cloud = smoothstep(0.5, 0.78, n) * smoothstep(0.015, 0.2, h) * o.y;
    let lit = mix(hor * 1.05, sc.rgb * 0.8 + hor * 0.35, pow(sd, 2.5));
    c = mix(c, lit * o.w, cloud * 0.8);
    // Stars.
    let g = floor(dir * 220.0);
    let tw = 0.6 + 0.4 * sin(dad_time() * 1.7 + dad_hash13(g * 1.3) * 30.0);
    let star = step(0.9972, dad_hash13(g)) * smoothstep(0.04, 0.35, h) * o.x * tw;
    c = c + vec3<f32>(star * 1.6);
    // The disc.
    let disc = smoothstep(sun.w, sun.w + 0.0002, sd);
    c = c + sc.rgb * disc * mix(18.0, 2.2, o.z);
    c = mix(c, dad_param(5u).rgb, smoothstep(0.0, -0.06, h));
    return vec4<f32>(c, 1.0);
}
"#;

/// The pond: the mirror view's reflection (or the sky's colours when it's
/// off), a Fresnel blend over the water's body (deep in the middle, a
/// lighter green near the banks), slow ripples from the engine's noise,
/// rings spreading from landings and splashes, and the sun's glint.
/// Params: 0 deep, w: reflection strength; 1 shallow, w: 1 with the
/// mirror view; 2 the sky low, 3 the sky high (the fallback reflection);
/// 4 towards the sun, w: glint; 5 the glint's colour, w: how choppy;
/// 6 the banks (meander, its rate, seed, half width); 7 the ends (near z,
/// far z); 8..15 rings (x, z, start time, strength).
/// Textures: 0 the mirror view, 1 the engine's noise.
pub const WATER: &str = r#"
fn bank_dist(p: vec2<f32>) -> f32 {
    let b = dad_param(6u);
    let e = dad_param(7u);
    let cx = b.x * sin(p.y * b.y);
    let w = b.w + 1.6 * sin(p.y * 0.07 + b.z) + 0.9 * sin(p.y * 0.19 + b.z * 2.3);
    return min(w - abs(p.x - cx), min(e.x - p.y, p.y - e.y));
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let t = dad_time();
    let p = f.world_position.xz;
    let a = dad_tex1(p * 0.045 + vec2<f32>(t * 0.006, t * 0.004));
    let b = dad_tex1(p * 0.14 + vec2<f32>(-t * 0.011, t * 0.008));
    var g = ((a.xy - 0.5) * 0.6 + (b.zw - 0.5) * 0.4) * 0.16 * dad_param(5u).w;
    for (var i = 0u; i < 8u; i = i + 1u) {
        let r = dad_param(8u + i);
        let age = t - r.z;
        if (age > 0.0 && age < 3.5 && r.w > 0.0) {
            let d = p - r.xy;
            let dist = length(d);
            let x = dist - age * 1.0;
            let ring = exp(-x * x * 10.0) * sin(x * 13.0) * (1.0 - age / 3.5) * r.w;
            g = g + d / max(dist, 0.001) * ring * 0.3;
        }
    }
    let n = normalize(vec3<f32>(-g.x, 1.0, -g.y));
    let v = f.view_dir;
    let ndv = max(dot(n, v), 0.0);
    let fres = 0.08 + 0.92 * pow(1.0 - ndv, 4.0);
    let rdir = reflect(-v, n);
    let ruv = clamp(vec2<f32>(f.screen_uv.x, 1.0 - f.screen_uv.y) + g * vec2<f32>(0.25, 0.5), vec2<f32>(0.001), vec2<f32>(0.999));
    let mirror = dad_tex0(ruv).rgb;
    let skyc = mix(dad_param(2u).rgb, dad_param(3u).rgb, pow(clamp(rdir.y, 0.0, 1.0), 0.5));
    let refl = mix(skyc, mirror, dad_param(1u).w);
    let d = bank_dist(p);
    let shallow = 1.0 - smoothstep(0.0, 3.0, d);
    var s = dad_surface(f);
    s.base_color = vec4<f32>(mix(dad_param(0u).rgb, dad_param(1u).rgb, shallow * 0.85), 1.0);
    s.roughness = 0.85;
    s.normal = n;
    let body = dad_lit(s, f).rgb;
    let sun = dad_param(4u);
    let glint = pow(max(dot(rdir, normalize(sun.xyz)), 0.0), 300.0) * sun.w;
    var c = mix(body, refl, fres * dad_param(0u).w);
    c = c + dad_param(5u).rgb * glint;
    // A faint wet line at the water's edge.
    c = c + vec3<f32>(0.04, 0.045, 0.035) * (1.0 - smoothstep(0.0, 0.3, d)) * smoothstep(-0.2, 0.0, d);
    return vec4<f32>(c, 1.0);
}
"#;

/// Lily pads: they bob and tip gently (each its own way), radial veins,
/// a waxy mottled green, a lighter middle and a red-brown lip.
/// Params: 0 the green, w: how much they bob (m); 1 the lip's colour.
pub const PAD: &str = r#"
fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let ph = dot(v.instance_origin.xz, vec2<f32>(0.71, 0.37));
    let t = dad_time();
    let bob = dad_param(0u).w;
    let lx = o.world_position.x - v.instance_origin.x;
    let lz = o.world_position.z - v.instance_origin.z;
    o.world_position.y = o.world_position.y + sin(t * 1.1 + ph) * bob + (lx * sin(t * 0.8 + ph * 1.3) + lz * cos(t * 0.7 + ph)) * bob * 0.2;
    o.uv1 = vec2<f32>(fract(sin(ph * 12.9898) * 43758.5453), 0.0);
    return o;
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    var s = dad_surface(f);
    let h = f.uv1.x;
    let r = f.uv.y;
    var leaf = dad_param(0u).rgb * (0.8 + 0.35 * h);
    let mottled = dad_noise3(vec3<f32>(f.world_position.xz * 2.4, h * 9.0));
    leaf = leaf * (0.85 + 0.25 * mottled);
    let vein = 1.0 - smoothstep(0.02, 0.06, abs(fract(f.uv.x * 24.0) - 0.5) * (0.25 + r));
    leaf = mix(leaf, leaf * 1.35 + vec3<f32>(0.03, 0.04, 0.0), vein * 0.4 * smoothstep(0.08, 0.3, r) * (1.0 - smoothstep(0.85, 0.95, r)));
    leaf = mix(leaf * 1.15, leaf, smoothstep(0.0, 0.18, r));
    leaf = mix(leaf, dad_param(1u).rgb, smoothstep(0.9, 1.0, r) * 0.55);
    if (f.color.a < 0.75) {
        leaf = dad_param(1u).rgb * 0.7;
    }
    s.base_color = vec4<f32>(leaf, 1.0);
    s.roughness = 0.6 + 0.25 * mottled;
    s.reflectance = 0.25;
    return dad_lit(s, f);
}
"#;

/// The frogs: classes in the vertex alpha (skin, belly, eye, pupil,
/// cheek, gold, dark), soft spots on the skin, a Fresnel rim in the
/// frog's colour. The vertex colour's red is baked shading.
/// Params: 0 the skin, w: spots; 1 the rim, w: its strength; 2 the belly.
pub const FROG: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    var s = dad_surface(f);
    let a = f.color.a;
    let ao = f.color.r;
    var col = vec3<f32>(1.0);
    var emit = vec3<f32>(0.0);
    s.roughness = 0.45;
    if (a > 0.92) {
        let skin = dad_param(0u);
        let lp = vec3<f32>(f.uv.x, f.uv.y, f.uv1.x);
        let n = dad_noise3(lp * 12.0);
        let spot = smoothstep(0.6, 0.68, n) * skin.w;
        col = skin.rgb * mix(1.0, 0.6, spot) * ao;
        s.roughness = 0.42;
        s.reflectance = 0.4;
    } else if (a > 0.78) {
        col = dad_param(2u).rgb * ao;
        s.roughness = 0.5;
    } else if (a > 0.62) {
        col = vec3<f32>(0.96, 0.96, 0.93) * ao;
        s.roughness = 0.1;
        s.reflectance = 0.7;
    } else if (a > 0.47) {
        col = vec3<f32>(0.015, 0.015, 0.025);
        s.roughness = 0.06;
        s.reflectance = 0.8;
    } else if (a > 0.32) {
        col = vec3<f32>(1.0, 0.42, 0.5) * ao;
        s.roughness = 0.55;
    } else if (a > 0.17) {
        col = vec3<f32>(1.0, 0.74, 0.25);
        s.metallic = 1.0;
        s.roughness = 0.25;
        emit = vec3<f32>(0.3, 0.18, 0.04);
    } else {
        col = vec3<f32>(0.12, 0.03, 0.04);
        s.roughness = 0.6;
    }
    s.base_color = vec4<f32>(col, 1.0);
    s.emissive = emit;
    var c = dad_lit(s, f);
    let rim = dad_param(1u);
    let ndv = clamp(dot(f.world_normal, f.view_dir), 0.0, 1.0);
    let up = clamp(f.world_normal.y * 0.5 + 0.7, 0.0, 1.0);
    c = vec4<f32>(c.rgb + rim.rgb * pow(1.0 - ndv, 3.5) * rim.w * up, 1.0);
    return c;
}
"#;

/// Flowers and buds: petals from a pale base to the tip's colour, with
/// fine lines; the golden centre; green sepals. Light through the petals
/// from behind; at night they glow softly.
/// Params: 0 the tip, w: glow; 1 the base; 2 the centre; 3 the sepals.
pub const FLOWER: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    var s = dad_surface(f);
    let a = f.color.a;
    let p0 = dad_param(0u);
    var col = dad_param(3u).rgb;
    var emit = vec3<f32>(0.0);
    s.roughness = 0.55;
    if (a > 0.6) {
        let k = clamp(f.uv.y, 0.0, 1.0);
        col = mix(dad_param(1u).rgb, p0.rgb, smoothstep(0.1, 0.9, k));
        col = col * (0.93 + 0.07 * sin(f.uv.x * 22.0));
        emit = col * p0.w * (0.25 + 0.75 * k);
        s.roughness = 0.45;
    } else if (a > 0.2) {
        col = dad_param(2u).rgb;
        emit = col * p0.w * 1.5;
        s.roughness = 0.7;
    }
    s.base_color = vec4<f32>(col, 1.0);
    s.emissive = emit;
    var c = dad_lit(s, f);
    let back = pow(clamp(dot(-f.view_dir, dad_sun_direction()), 0.0, 1.0), 3.0);
    c = vec4<f32>(c.rgb + col * dad_sun_color() * back * 0.12, 1.0);
    return c;
}
"#;

/// Reeds, grass, willows and trees: they sway in the breeze by the wind
/// weight in the vertex alpha, with light through the leaves from behind.
/// Params: 0 x sway (m), y speed, z gust; 1 a tint, w: how much light
/// comes through.
pub const FOLIAGE: &str = r#"
fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let p = dad_param(0u);
    let base = o.world_position;
    let ph = dot(base.xz, vec2<f32>(0.37, 0.71)) * 0.25;
    let t = dad_time() * p.y + ph;
    let gust = 0.7 + 0.3 * sin(dad_time() * 0.45 + base.x * 0.05) * p.z;
    let w = v.color.a * v.color.a;
    o.world_position = o.world_position + vec3<f32>(sin(t), 0.0, cos(t * 0.83)) * p.x * w * gust;
    return o;
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    var s = dad_surface(f);
    let tint = dad_param(1u);
    let col = f.color.rgb * tint.rgb;
    s.base_color = vec4<f32>(col, 1.0);
    s.roughness = 0.8;
    var c = dad_lit(s, f);
    let back = pow(clamp(dot(-f.view_dir, dad_sun_direction()), 0.0, 1.0), 3.0);
    c = vec4<f32>(c.rgb + col * dad_sun_color() * back * tint.w * (0.3 + f.color.a), 1.0);
    return c;
}
"#;

/// The banks: meadow grass with soft patches, darker wet earth by the
/// water, earth on the steep bits, and little flowers in the grass.
/// Params: 0 grass, 1 dry grass, 2 wet earth, 3 x: flowers.
pub const GROUND: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    var s = dad_surface(f);
    let p = f.world_position;
    let n1 = dad_noise3(vec3<f32>(p.xz * 0.3, 0.0));
    let n2 = dad_noise3(vec3<f32>(p.xz * 2.3, 3.0));
    var col = mix(dad_param(0u).rgb, dad_param(1u).rgb, smoothstep(0.35, 0.8, n1));
    col = col * (0.82 + 0.3 * n2);
    let wet = 1.0 - smoothstep(0.05, 0.3, p.y);
    col = mix(col, dad_param(2u).rgb, wet);
    let slope = 1.0 - f.world_normal.y;
    col = mix(col, dad_param(2u).rgb * 1.3, smoothstep(0.3, 0.6, slope) * 0.5);
    let cell = floor(p.xz * 2.5);
    let h = dad_hash13(vec3<f32>(cell, 1.0));
    let fc = fract(p.xz * 2.5) - 0.5 - (vec2<f32>(dad_hash13(vec3<f32>(cell, 2.0)), dad_hash13(vec3<f32>(cell, 3.0))) - 0.5) * 0.6;
    let blossom = (1.0 - smoothstep(0.07, 0.12, length(fc))) * step(1.0 - dad_param(3u).x, h) * (1.0 - wet) * (1.0 - smoothstep(0.15, 0.3, slope));
    let petal = mix(vec3<f32>(1.0, 0.95, 0.88), vec3<f32>(1.0, 0.55, 0.72), step(0.55, fract(h * 13.0)));
    col = mix(col, mix(petal, vec3<f32>(1.0, 0.82, 0.2), step(0.8, fract(h * 7.0))), blossom);
    s.base_color = vec4<f32>(col, 1.0);
    s.roughness = mix(0.95, 0.35, wet);
    return dad_lit(s, f);
}
"#;

/// A soft camera-facing glow (fireflies, the guide's light, the aim's
/// dots, sparkles), one instance each; fireflies wander a little.
/// Params: 0 colour, w: strength; 1 x flicker speed, y wander speed,
/// z wander (m).
pub const GLOW: &str = r#"
fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let size = length(o.world_position - v.instance_origin) / max(length(v.position.xy), 1e-4);
    let to = normalize(dad_camera_position() - v.instance_origin);
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to));
    let up = cross(to, right);
    let ph = dad_hash13(floor(v.instance_origin * 7.0)) * 6.2831;
    let w = dad_param(1u);
    let t = dad_time() * w.y;
    let wander = vec3<f32>(sin(t * 0.9 + ph), sin(t * 1.3 + ph * 2.0) * 0.6, cos(t * 0.7 + ph)) * w.z;
    o.world_position = v.instance_origin + wander + (right * v.position.x + up * v.position.y) * size;
    o.world_normal = to;
    o.uv1 = vec2<f32>(ph, 0.0);
    return o;
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let q = f.uv * 2.0 - 1.0;
    let r = length(q);
    let core = pow(max(1.0 - r * 3.0, 0.0), 2.0);
    let glow = pow(max(1.0 - r, 0.0), 3.0);
    let c = dad_param(0u);
    let fl = 0.7 + 0.3 * sin(dad_time() * dad_param(1u).x + f.uv1.x * 5.0);
    return vec4<f32>(c.rgb * c.w * (glow * 0.6 + core * 2.0) * fl, 0.0);
}
"#;

/// The ring on the pad a jump will land on: a soft dashed ring turning
/// slowly round a faint fill, pulsing gently, in the frog's colour.
/// Params: 0 colour, w: strength.
pub const RING: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let q = f.uv * 2.0 - 1.0;
    let r = length(q);
    let c = dad_param(0u);
    let pulse = 0.8 + 0.2 * sin(dad_time() * 3.5);
    let ring = smoothstep(0.76, 0.84, r) * (1.0 - smoothstep(0.92, 0.99, r));
    let fill = (1.0 - smoothstep(0.2, 0.9, r)) * 0.14;
    let ang = atan2(q.y, q.x);
    let dash = 0.55 + 0.45 * step(0.4, fract(ang * 1.9099 + dad_time() * 0.25));
    let a = (ring * dash + fill) * c.w * pulse;
    return vec4<f32>(c.rgb * a, 0.0);
}
"#;

/// Bursts with no state: a splash's droplets, a bloom's petals and
/// sparkles. Each sprite's seed is in uv1; the vertex shader flies it from
/// the start. Params: 0 x start time, yzw where; 1 colour, w speed;
/// 2 x gravity, y life (s), z size (m), w brightness.
pub const BURST: &str = r#"
fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let b = dad_param(0u);
    let k = dad_param(1u);
    let g = dad_param(2u);
    let t = max(dad_time() - b.x, 0.0);
    let s = v.uv1;
    let ang = s.x * 6.2831853;
    let up = 0.45 + 0.55 * s.y;
    let dir = vec3<f32>(cos(ang) * (1.0 - up * 0.55), up, sin(ang) * (1.0 - up * 0.55));
    let speed = (0.8 + 1.6 * fract(s.y * 13.1 + v.color.a)) * k.w;
    let c = b.yzw + dir * speed * t - vec3<f32>(0.0, 0.5 * g.x * t * t, 0.0);
    let to_cam = normalize(dad_camera_position() - c);
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_cam));
    let upv = cross(to_cam, right);
    let life = clamp(1.0 - t / g.y, 0.0, 1.0);
    let size = g.z * (0.5 + 0.5 * fract(s.x * 7.7)) * sqrt(life) * step(-0.03, c.y - b.z + 0.05);
    o.world_position = c + (right * (v.uv.x - 0.5) + upv * (v.uv.y - 0.5)) * size * 2.0;
    o.color = vec4<f32>(k.rgb, life * g.w);
    return o;
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let d = length(f.uv - vec2<f32>(0.5)) * 2.0;
    let a = pow(clamp(1.0 - d, 0.0, 1.0), 1.5) * f.color.a;
    return vec4<f32>(f.color.rgb * a, 0.0);
}
"#;

/// Motes floating in the light round the camera (pollen by day,
/// fireflies by night), no state: each wanders on its own loop and wraps
/// round a box about the camera. Params: 0 colour, w strength; 1 the
/// box's half size (xyz), w drift speed; 2 x flicker (1: fireflies),
/// y lowest height, z size (m).
pub const MOTES: &str = r#"
fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let cam = dad_camera_position();
    let box = dad_param(1u);
    let k = dad_param(2u);
    let t = dad_time() * box.w;
    let seed = vec3<f32>(v.uv1.x, v.uv1.y, v.color.a);
    let span = box.xyz * 2.0;
    var p = seed * span + vec3<f32>(sin(t * 0.3 + seed.x * 20.0) * 1.2, 0.0, t * 0.35 + cos(t * 0.25 + seed.z * 13.0) * 1.2);
    p.x = cam.x - box.x + fract((p.x - cam.x + box.x) / span.x) * span.x;
    p.z = cam.z - box.z + fract((p.z - cam.z + box.z) / span.z) * span.z;
    p.y = k.y + fract(seed.y + sin(t * 0.17 + seed.x * 9.0) * 0.06) * span.y;
    let to_cam = normalize(cam - p);
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_cam));
    let up = cross(to_cam, right);
    o.world_position = p + (right * (v.uv.x - 0.5) + up * (v.uv.y - 0.5)) * k.z * (0.6 + 0.8 * seed.z);
    o.uv1 = vec2<f32>(seed.x * 40.0, seed.z);
    return o;
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let d = length(f.uv - vec2<f32>(0.5)) * 2.0;
    let a = pow(clamp(1.0 - d, 0.0, 1.0), 2.0);
    let c = dad_param(0u);
    let night = dad_param(2u).x;
    let fl = mix(0.8 + 0.2 * sin(dad_time() * 2.0 + f.uv1.x), max(sin(dad_time() * 1.3 + f.uv1.x), 0.0), night);
    return vec4<f32>(c.rgb * c.w * a * fl, 0.0);
}
"#;

/// The dragonfly's wings: see-through, a shimmer of colours with the
/// angle, fine veins, a brighter edge. Params: 0 w: brightness.
pub const WING: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let ndv = abs(dot(f.world_normal, f.view_dir));
    let irid = 0.5 + 0.5 * cos(6.2831 * (vec3<f32>(0.0, 0.33, 0.67) + ndv * 1.4 + f.uv.x * 0.8));
    let vein = smoothstep(0.85, 1.0, abs(sin(f.uv.x * 26.0))) * 0.35;
    let edge = smoothstep(0.7, 1.0, abs(f.uv.y * 2.0 - 1.0));
    let col = mix(vec3<f32>(0.9, 1.0, 1.0), irid, 0.4) + vec3<f32>(vein + edge * 0.5);
    let a = 0.42 + 0.25 * (1.0 - ndv) + edge * 0.35 + vein;
    return vec4<f32>(col * dad_param(0u).w, clamp(a, 0.0, 0.9));
}
"#;
