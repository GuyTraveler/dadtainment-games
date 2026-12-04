//! Game WGSL for the style prototype (docs/SDK3D.md contract).

/// A sky dome (inside of a big sphere): vertical gradient, sun glow,
/// optional stars and nebula. p0 top, p1 horizon, p2 bottom, p3 sun dir
/// (xyz) + size, p4 sun colour (rgb) + strength, p5 x stars y nebula z
/// band w seed, p6 nebula colour A, p7 nebula colour B.
pub const SKY: &str = r#"
fn hash2(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let rd = normalize(-f.view_dir);
    let y = rd.y;
    let top = dad_param(0u).rgb;
    let hor = dad_param(1u).rgb;
    let bot = dad_param(2u).rgb;
    var c = mix(hor, top, pow(clamp(y, 0.0, 1.0), 0.55));
    if (y < 0.0) {
        c = mix(hor, bot, pow(clamp(-y * 3.0, 0.0, 1.0), 0.6));
    }
    let sd = normalize(dad_param(3u).xyz);
    let sun = max(dot(rd, sd), 0.0);
    let sp = dad_param(4u);
    c += sp.rgb * (pow(sun, 8.0) * 0.35 + pow(sun, 64.0) * 0.8) * sp.a;
    let disc = smoothstep(1.0 - dad_param(3u).w, 1.0 - dad_param(3u).w * 0.7, sun);
    c += sp.rgb * disc * sp.a * 2.0;
    let o = dad_param(5u);
    // stars
    if (o.x > 0.0) {
        let uv = vec2<f32>(atan2(rd.z, rd.x) * 120.0, asin(clamp(y, -1.0, 1.0)) * 120.0);
        let cell = floor(uv);
        let h = hash2(cell + o.w);
        let fr = fract(uv) - 0.5;
        let st = smoothstep(0.06, 0.0, length(fr)) * step(0.985, h) * smoothstep(-0.05, 0.25, y);
        c += vec3<f32>(1.0, 0.95, 0.9) * st * o.x * (0.5 + 2.0 * fract(h * 91.0));
    }
    // nebula
    if (o.y > 0.0) {
        let q = rd * 2.2 + vec3<f32>(o.w);
        let n = dad_noise3(q) * 0.55 + dad_noise3(q * 2.3) * 0.3 + dad_noise3(q * 5.1) * 0.15;
        let m = smoothstep(0.42, 0.85, n);
        let band = exp(-pow((y - 0.25) * o.z, 2.0));
        c += mix(dad_param(6u).rgb, dad_param(7u).rgb, dad_noise3(q * 1.7)) * m * band * o.y;
    }
    return vec4<f32>(c, 1.0);
}
"#;

/// Additive materials return alpha 0 (the engine's ADD blend is
/// premultiplied: src + dst * (1 - a)).
///
/// Soft additive light: shafts (frustums, uv.y up the beam), glows.
/// p0 colour (rgb) x strength (a); p1 x: fade power along, y: edge power.
pub const BEAM: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p = dad_param(0u);
    let o = dad_param(1u);
    let along = pow(clamp(1.0 - f.uv.y, 0.0, 1.0), o.x);
    let edge = pow(abs(dot(normalize(f.world_normal), f.view_dir)), o.y);
    let a = along * edge;
    return vec4<f32>(p.rgb * p.a * a, 0.0);
}
"#;

/// A radial soft glow on a quad or disc (uv centre 0.5): p0 colour x k.
pub const GLOW: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p = dad_param(0u);
    let d = length(f.uv - vec2<f32>(0.5)) * 2.0;
    let a = pow(clamp(1.0 - d, 0.0, 1.0), 2.2);
    return vec4<f32>(p.rgb * p.a * a, 0.0);
}
"#;

/// The players' movement trails: p0 colour (rgb) x strength (a);
/// additive, fading to the tail and the edges.
pub const TRAIL: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p = dad_param(0u);
    let tail = pow(clamp(1.0 - f.uv.x, 0.0, 1.0), 1.6);
    let across = 1.0 - abs(f.uv.y * 2.0 - 1.0);
    let core = smoothstep(0.0, 0.9, across);
    let hot = smoothstep(0.55, 1.0, across);
    let c = p.rgb * core + vec3<f32>(1.0) * hot * 0.6;
    return vec4<f32>(c * p.a * tail, 0.0);
}
"#;

/// A solid ribbon (paper streamer, paint, ink): lit, cut to a taper.
/// p0 colour, p1 x roughness, y unlit mix, z ink edge (0..1).
pub const RIBBON: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p = dad_param(0u);
    let o = dad_param(1u);
    let across = abs(f.uv.y * 2.0 - 1.0);
    let w = 1.0 - pow(f.uv.x, 1.3);
    if (across > w) { discard; }
    var s = dad_surface(f);
    s.base_color = vec4<f32>(p.rgb, 1.0);
    s.roughness = o.x;
    var c = mix(dad_lit(s, f).rgb, p.rgb, o.y);
    let ink = smoothstep(w - 0.18 * o.z, w, across) * step(0.01, o.z);
    c = mix(c, vec3<f32>(0.02, 0.02, 0.03), ink);
    return vec4<f32>(c, 1.0);
}
"#;

/// A reflective floor: dark base + the mirrored view, slightly rippled,
/// plus optional grid lines. tex0: the mirror view. p0 base colour (rgb),
/// reflection strength (a); p1 grid colour (rgb) x strength (a);
/// p2 x grid spacing, y line width, z ripple, w scroll speed; p3 tint of
/// the reflection (rgb), w roughness blur.
pub const MIRROR: &str = r#"
fn hue(h: f32) -> vec3<f32> {
    let k = vec3<f32>(1.0, 2.0 / 3.0, 1.0 / 3.0);
    let p = abs(fract(vec3<f32>(h) + k) * 6.0 - vec3<f32>(3.0));
    return clamp(p - vec3<f32>(1.0), vec3<f32>(0.0), vec3<f32>(1.0));
}
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p0 = dad_param(0u);
    let p1 = dad_param(1u);
    let p2 = dad_param(2u);
    let p3 = dad_param(3u);
    let p4 = dad_param(4u);
    let wp = f.world_position;
    let rip = vec2<f32>(dad_noise3(vec3<f32>(wp.x * 3.0, 0.0, wp.z * 3.0)) - 0.5, dad_noise3(vec3<f32>(wp.z * 3.0, 1.0, wp.x * 3.0)) - 0.5) * p2.z;
    let uv = vec2<f32>(f.screen_uv.x, 1.0 - f.screen_uv.y) + rip;
    let b = p3.w;
    var r = dad_tex0(uv).rgb * 0.4;
    r += dad_tex0(uv + vec2<f32>(b, 0.0)).rgb * 0.15;
    r += dad_tex0(uv - vec2<f32>(b, 0.0)).rgb * 0.15;
    r += dad_tex0(uv + vec2<f32>(0.0, b * 1.5)).rgb * 0.15;
    r += dad_tex0(uv - vec2<f32>(0.0, b * 1.5)).rgb * 0.15;
    let fres = 0.35 + 0.65 * pow(1.0 - max(dot(f.world_normal, f.view_dir), 0.0), 3.0);
    var s = dad_surface(f);
    s.base_color = vec4<f32>(p0.rgb, 1.0);
    s.roughness = 0.35;
    var c = dad_lit(s, f).rgb + r * p3.rgb * p0.a * fres;
    // The grid, anti-aliased by its screen-space footprint (no shimmer at
    // the phone's half resolution), fading out where cells get too small.
    let g = (wp.xz + vec2<f32>(0.0, dad_time() * p2.w)) / max(p2.x, 0.01);
    let px = fwidth(g);
    let d = abs(fract(g) - 0.5);
    let w = max(px.x, px.y);
    let dist = min(d.x, d.y);
    let line = 1.0 - smoothstep(p2.y, p2.y + w * 1.5, dist);
    let halo = (1.0 - smoothstep(0.0, p2.y * 5.0 + w * 3.0, dist)) * 0.18;
    let fade = exp(-length(wp.xz) * 0.025) * clamp(1.5 - w * 4.0, 0.0, 1.0);
    c += p1.rgb * p1.a * (line + halo) * fade;
    // The cheap reflection (the Low tier, no mirror pass): what the mirror
    // would show most, drawn straight into the floor.
    let k = p4.x;
    if (p4.y > 0.5 && p4.y < 1.5) {
        // Prism Hall: each glass blade's reflection, a spectral streak that
        // runs from the blade's foot down the screen towards the camera
        // (the floor points that line up with the blade from the eye).
        let cz = dad_camera_position().z;
        let xs = wp.x * (cz + 9.5) / max(cz - wp.z, 0.2);
        let dx = abs(fract(xs + 0.5) - 0.5);
        let streak = 1.0 - smoothstep(0.04, 0.2, dx);
        let reach = pow(clamp((cz - wp.z) / (cz + 9.5), 0.0, 1.0), 0.8) * smoothstep(-11.0, -9.0, wp.z);
        let col = hue(clamp(xs / 22.0 + 0.5, 0.0, 1.0) * 0.85);
        let pool = exp(-pow((wp.z + 5.0) / 3.5, 2.0)) * exp(-abs(wp.x) * 0.25) * 0.12;
        c += col * k * (streak * reach * 0.55 + pool);
    } else if (p4.y > 1.5) {
        // Synthwave Drive: the sun's streak down the glass, shimmering.
        let width = 0.8 + max(-wp.z, 0.0) * 0.05;
        let streak = exp(-abs(wp.x) / width) * smoothstep(4.0, -30.0, wp.z);
        let bands = 0.65 + 0.35 * sin(wp.z * 2.5 + dad_time() * 1.5);
        let col = mix(vec3<f32>(1.0, 0.25, 0.55), vec3<f32>(1.0, 0.7, 0.25), smoothstep(-5.0, -60.0, wp.z));
        c += col * k * streak * bands;
    }
    return vec4<f32>(c, 1.0);
}
"#;

/// Synthwave floor: glowing grid lines over dark, scrolling towards the
/// camera. p0 line colour x strength, p1 base colour, p2 x spacing, y width, z speed.
pub const GRID: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p0 = dad_param(0u);
    let p2 = dad_param(2u);
    let wp = f.world_position;
    let g = vec2<f32>(wp.x, wp.z + dad_time() * p2.z) / p2.x;
    let d = abs(fract(g) - 0.5);
    let w = p2.y * (1.0 + length(wp - dad_camera_position()) * 0.04);
    let line = smoothstep(w, 0.0, min(d.x, d.y));
    let glow = smoothstep(w * 6.0, 0.0, min(d.x, d.y)) * 0.25;
    var s = dad_surface(f);
    s.base_color = vec4<f32>(dad_param(1u).rgb, 1.0);
    s.roughness = 0.25;
    s.metallic = 0.3;
    let c = dad_lit(s, f).rgb + p0.rgb * p0.a * (line + glow);
    return vec4<f32>(c, 1.0);
}
"#;

/// Sand with caustics: p0 sand colour, p1 caustic colour x strength, p2 x scale.
pub const CAUSTIC: &str = r#"
fn cell(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let fr = fract(p);
    var m = 1.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let o = vec2<f32>(f32(x), f32(y));
            let h = vec2<f32>(fract(sin(dot(i + o, vec2<f32>(127.1, 311.7))) * 43758.5), fract(sin(dot(i + o, vec2<f32>(269.5, 183.3))) * 43758.5));
            let pt = o + 0.5 + 0.4 * sin(dad_time() * 0.6 + 6.2831 * h);
            m = min(m, length(pt - fr));
        }
    }
    return m;
}
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let wp = f.world_position;
    let sc = dad_param(2u).x;
    let c1 = cell(wp.xz * sc);
    let c2 = cell(wp.xz * sc * 1.7 + vec2<f32>(3.1, 1.7));
    let ca = pow(1.0 - smoothstep(0.0, 0.5, c1), 6.0) + pow(1.0 - smoothstep(0.0, 0.5, c2), 6.0) * 0.6;
    var s = dad_surface(f);
    let n = dad_noise3(wp * 4.0) * 0.15 + 0.85;
    s.base_color = vec4<f32>(dad_param(0u).rgb * n, 1.0);
    s.roughness = 0.9;
    let p1 = dad_param(1u);
    let c = dad_lit(s, f).rgb + p1.rgb * p1.a * ca;
    return vec4<f32>(c, 1.0);
}
"#;

/// Pop-art halftone: dots over a colour (screen space), with an optional
/// sunburst of rays round a centre. p0 base colour, p1 dot colour,
/// p2 x dot size (px), y density, z rays count, w rays strength;
/// p3 ray colour, p4 xy centre (screen uv).
pub const HALFTONE: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p2 = dad_param(2u);
    let px = f.frag_coord.xy;
    let rot = mat2x2<f32>(0.7071, -0.7071, 0.7071, 0.7071);
    let g = rot * px / p2.x;
    let d = length(fract(g) - 0.5);
    let ctr = dad_param(4u).xy;
    let q = f.screen_uv - ctr;
    let ang = atan2(q.y, q.x * 1.7778);
    let rays = step(0.0, sin(ang * p2.z)) * p2.w;
    var c = mix(dad_param(0u).rgb, dad_param(3u).rgb, rays);
    let rad = clamp(length(q * vec2<f32>(1.7778, 1.0)) * 0.9, 0.0, 1.0);
    let dotr = mix(0.12, 0.42, rad) * p2.y;
    c = mix(c, dad_param(1u).rgb, smoothstep(dotr + 0.04, dotr - 0.04, d));
    return vec4<f32>(c, 1.0);
}
"#;

/// Kaleidoscope / stained glass mandala on a disc (uv centre 0.5).
/// p0..p3 four glass colours, p4 x segments, y rings, z spin, w lead width.
pub const MANDALA: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let q = (f.uv - vec2<f32>(0.5)) * 2.0;
    let r = length(q);
    let o = dad_param(4u);
    var a = atan2(q.y, q.x) + dad_time() * o.z;
    let seg = 6.2831 / o.x;
    a = abs(fract(a / seg + 0.5) - 0.5) * seg;
    let p = vec2<f32>(cos(a), sin(a)) * r;
    let ring = floor(r * o.y);
    let k = fract(sin(ring * 12.9898 + floor(p.y * 6.0) * 78.233) * 43758.5);
    var col = dad_param(0u).rgb;
    if (k > 0.25) { col = dad_param(1u).rgb; }
    if (k > 0.5) { col = dad_param(2u).rgb; }
    if (k > 0.75) { col = dad_param(3u).rgb; }
    let lead1 = abs(fract(r * o.y) - 0.5);
    let lead2 = abs(fract(p.y * 6.0) - 0.5);
    let lead = smoothstep(o.w, 0.0, 0.5 - max(lead1, lead2));
    let petal = 0.75 + 0.25 * sin(a * o.x * 2.0 + r * 9.0);
    var s = dad_surface(f);
    s.base_color = vec4<f32>(vec3<f32>(0.04), 1.0);
    s.roughness = 0.15;
    let lit = dad_lit(s, f).rgb;
    let c = mix(col * petal * 1.6 + lit, vec3<f32>(0.02, 0.018, 0.015) + lit, lead);
    let edge = smoothstep(1.0, 0.97, r);
    return vec4<f32>(c * edge, 1.0);
}
"#;

/// Aurora curtains (vertical strips, uv.y up): additive, rippled.
/// p0 low colour x k, p1 high colour, p2 x speed, y frequency.
pub const AURORA: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p0 = dad_param(0u);
    let p2 = dad_param(2u);
    let t = dad_time() * p2.x;
    let x = f.uv.x * p2.y;
    let n = dad_noise3(vec3<f32>(x, t, 0.0)) * 0.6 + dad_noise3(vec3<f32>(x * 3.1, t * 1.7, 4.0)) * 0.4;
    let rays = pow(dad_noise3(vec3<f32>(x * 9.0, t * 0.5, 8.0)), 2.0);
    let y = f.uv.y;
    let base = smoothstep(0.0, 0.12, y) * pow(1.0 - y, 1.6);
    let a = base * (0.35 + 0.65 * n) * (0.5 + rays);
    let c = mix(p0.rgb, dad_param(1u).rgb, smoothstep(0.1, 0.8, y));
    return vec4<f32>(c * a * p0.a, 0.0);
}
"#;

/// Disco floor tiles (instanced, MATF_VERTEX): each tile's colour from
/// its position, lit in a wave. p0..p3 four colours, p4 x speed, y glow.
pub const TILES: &str = r#"
fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let c = v.instance_origin;
    let h = fract(sin(dot(floor(c.xz * 2.0 + 0.5), vec2<f32>(12.9898, 78.233))) * 43758.5453);
    let d = length(c.xz - vec2<f32>(0.0, 0.0));
    let wave = 0.5 + 0.5 * sin(d * 2.2 - dad_time() * dad_param(4u).x + h * 2.0);
    var col = dad_param(0u).rgb;
    if (h > 0.25) { col = dad_param(1u).rgb; }
    if (h > 0.5) { col = dad_param(2u).rgb; }
    if (h > 0.75) { col = dad_param(3u).rgb; }
    o.color = vec4<f32>(col, smoothstep(0.35, 0.95, wave));
    return o;
}
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let e = abs(f.uv - vec2<f32>(0.5)) * 2.0;
    let frame = smoothstep(0.82, 0.92, max(e.x, e.y));
    var s = dad_surface(f);
    s.base_color = vec4<f32>(mix(f.color.rgb * 0.25, vec3<f32>(0.9), frame * 0.3), 1.0);
    s.roughness = 0.12;
    let glow = f.color.rgb * (0.15 + f.color.a * dad_param(4u).y) * (1.0 - frame) * (1.0 - 0.45 * length(e) * 0.7);
    return vec4<f32>(dad_lit(s, f).rgb + glow, 1.0);
}
"#;

/// Instanced glow particles (MATF_VERTEX): camera-facing quads around
/// each instance, colour from p0..p1 by a per-instance hash; additive.
/// p2 x size, y twinkle speed, z drift up speed, w drift height.
pub const MOTES: &str = r#"
fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let c0 = v.instance_origin;
    let h = fract(sin(dot(c0.xz, vec2<f32>(12.9898, 78.233)) + c0.y * 3.1) * 43758.5453);
    let p2 = dad_param(2u);
    let rise = fract(h + dad_time() * p2.z / max(p2.w, 0.01)) * p2.w;
    let c = c0 + vec3<f32>(sin(dad_time() * 0.7 + h * 30.0) * 0.08, rise, cos(dad_time() * 0.5 + h * 20.0) * 0.08);
    let to_cam = normalize(dad_camera_position() - c);
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_cam));
    let up = cross(to_cam, right);
    let tw = 0.55 + 0.45 * sin(dad_time() * p2.y + h * 40.0);
    let size = p2.x * (0.6 + 0.8 * fract(h * 17.0)) * tw;
    o.world_position = c + (right * (v.uv.x - 0.5) + up * (v.uv.y - 0.5)) * size;
    o.color = vec4<f32>(mix(dad_param(0u).rgb, dad_param(1u).rgb, fract(h * 7.0)), tw);
    return o;
}
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let d = length(f.uv - vec2<f32>(0.5)) * 2.0;
    let a = pow(clamp(1.0 - d, 0.0, 1.0), 2.0) * f.color.a;
    return vec4<f32>(f.color.rgb * a * dad_param(0u).a, 0.0);
}
"#;

/// Wet clay / candy: lit, with a soft subsurface-ish wrap and a rim.
/// p0 colour, p1 x roughness, y wrap, z rim strength, p2 rim colour.
pub const CLAY: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p0 = dad_param(0u);
    let p1 = dad_param(1u);
    var s = dad_surface(f);
    let n = dad_noise3(f.world_position * 18.0) * 0.06;
    s.base_color = vec4<f32>(p0.rgb * (0.94 + n), 1.0);
    s.roughness = p1.x;
    let lit = dad_lit(s, f).rgb;
    let wrap = p0.rgb * dad_ambient() * p1.y;
    let rim = pow(1.0 - max(dot(f.world_normal, f.view_dir), 0.0), 3.0) * p1.z;
    return vec4<f32>(lit + wrap + dad_param(2u).rgb * rim, 1.0);
}
"#;

/// Glass: a tinted, fresnel-bright translucent surface (premultiplied).
/// p0 tint (rgb) x body alpha (a), p1 edge colour x k.
pub const GLASS: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p0 = dad_param(0u);
    let p1 = dad_param(1u);
    let fres = pow(1.0 - abs(dot(f.world_normal, f.view_dir)), 2.5);
    var s = dad_surface(f);
    s.base_color = vec4<f32>(p0.rgb, 1.0);
    s.roughness = 0.05;
    s.metallic = 0.0;
    s.reflectance = 0.9;
    let lit = dad_lit(s, f).rgb;
    let a = clamp(p0.a + fres * 0.7, 0.0, 1.0);
    let c = lit * a + p0.rgb * 0.6 * p0.a + p1.rgb * p1.a * fres;
    return vec4<f32>(c, a);
}
"#;

/// Windows on far buildings: a grid of lit panes from world position.
/// p0 wall colour, p1 window colour x k, p2 x pane size, y lit share.
pub const WINDOWS: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p2 = dad_param(2u);
    let wp = f.world_position;
    let n = f.world_normal;
    var u = wp.x;
    if (abs(n.x) > 0.5) { u = wp.z; }
    let g = vec2<f32>(u, wp.y) / p2.x;
    let cell = floor(g);
    let fr = fract(g);
    let h = fract(sin(dot(cell + floor(wp.xz * 0.1), vec2<f32>(12.9898, 78.233))) * 43758.5453);
    let pane = step(0.2, fr.x) * step(fr.x, 0.8) * step(0.25, fr.y) * step(fr.y, 0.8);
    let lit = step(1.0 - p2.y, h) * pane * step(0.5, abs(n.x) + abs(n.z));
    var s = dad_surface(f);
    s.base_color = vec4<f32>(dad_param(0u).rgb, 1.0);
    s.roughness = 0.85;
    let p1 = dad_param(1u);
    let c = dad_lit(s, f).rgb + p1.rgb * p1.a * lit * (0.6 + 0.4 * fract(h * 13.0));
    return vec4<f32>(c, 1.0);
}
"#;

/// A flat additive wash (full-screen flash): p0 colour.
pub const FLAT_ADD: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    return vec4<f32>(dad_param(0u).rgb, 0.0);
}
"#;

#[cfg(test)]
mod tests {
    //! The game's WGSL, checked the way the engine checks it before
    //! anything reaches the GPU (dadtainment src/scene3d/material.rs).
    const STUB: &str = include_str!("../../../../dadtainment/src/scene3d/material_stub.wgsl");

    fn check(name: &str, code: &str, vertex: bool) {
        let mut src = String::from(STUB);
        let offset = src.lines().count();
        src.push_str(code);
        src.push_str("\n@fragment fn dad_check_fragment() -> @location(0) vec4<f32> { var f: DadFragment; return dad_fragment(f); }\n");
        if vertex {
            src.push_str("@vertex fn dad_check_vertex() -> @builtin(position) vec4<f32> { var v: DadVertex; let o: DadVertexOut = dad_vertex(v); return vec4<f32>(o.world_position, 1.0); }\n");
        }
        let module = naga::front::wgsl::parse_str(&src).unwrap_or_else(|e| {
            panic!(
                "{name} (game code from line {}): {}",
                offset + 1,
                e.emit_to_string(&src)
            )
        });
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap_or_else(|e| {
            panic!(
                "{name} (game code from line {}): {}",
                offset + 1,
                e.emit_to_string(&src)
            )
        });
    }

    #[test]
    fn shaders_pass_the_engines_check() {
        for (name, code, vertex) in [
            ("sky", super::SKY, false),
            ("beam", super::BEAM, false),
            ("glow", super::GLOW, false),
            ("trail", super::TRAIL, false),
            ("mirror", super::MIRROR, false),
            ("glass", super::GLASS, false),
            ("motes", super::MOTES, true),
            ("flat add", super::FLAT_ADD, false),
        ] {
            check(name, code, vertex);
        }
    }
}
