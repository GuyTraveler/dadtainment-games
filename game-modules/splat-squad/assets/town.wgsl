// Splat Squad's town material (Comic Graffiti): a grey town that gets its
// colour back where the squad paints it.
//
// Per vertex (the game's mesh): color.rgb = the restored albedo; color.a
// packs the material kind (0 plaster, 1 stone, 2 roof, 3 wood, 4 glass,
// 5 leaf, 6 sky, 7 metal), the landmark id and the baked AO; uv = world
// metres (procedural detail); uv1 = paint-atlas uv (-1: not paintable).
//
// Textures: 0 the paint atlas (players' colours, alpha = coverage),
// 1 the restore atlas (white where the colour is back).
// Params:
//   0: x meter (0..1), y toon light ratio, z paint relief, w grey level
//   1: landmarks 1-4 awake (0..1), 2: landmarks 5-8
//   3: x paint texel, y glow seconds, z wet seconds, w restore reach (m)
//   4-9: recent impacts (xyz, w = start time); 10: x the time, y the
//   finale's flood reach (metres, 0: none), zw where it floods from (xz)
//
// The look: light quantised into flat bands, halftone dots in the shade,
// ink lines on paint edges, on the rim of the colour coming back and on
// grazing silhouettes; the grey town is a newsprint grey, the colour comes
// back as a flat fill.

const LUM = vec3<f32>(0.2126, 0.7152, 0.0722);
const INK = vec3<f32>(0.03, 0.02, 0.05);

fn hash2(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash2(i), hash2(i + vec2<f32>(1.0, 0.0)), u.x), mix(hash2(i + vec2<f32>(0.0, 1.0)), hash2(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}

fn landmark(l: u32) -> f32 {
    if (l == 0u) {
        return 0.0;
    }
    let a = dad_param(1u);
    let b = dad_param(2u);
    var v = array<f32, 8>(a.x, a.y, a.z, a.w, b.x, b.y, b.z, b.w);
    return v[min(l - 1u, 7u)];
}

// Paving, roof courses, planks: a little tone in the flat colour.
fn detail(kind: u32, uv: vec2<f32>) -> f32 {
    if (kind == 1u) {
        let t = uv / vec2<f32>(0.75, 0.55);
        let row = floor(t.y);
        let tt = vec2<f32>(t.x + 0.5 * (row - 2.0 * floor(row * 0.5)), t.y);
        let f = fract(tt);
        let grout = min(min(f.x, 1.0 - f.x) * 0.75, min(f.y, 1.0 - f.y) * 0.55);
        return mix(0.55, 1.0, step(0.02, grout)) * (0.95 + 0.05 * hash2(floor(tt)));
    }
    if (kind == 2u) {
        return 0.85 + 0.15 * smoothstep(0.0, 0.25, fract(uv.y / 0.32));
    }
    if (kind == 3u) {
        return 0.88 + 0.12 * smoothstep(0.0, 0.08, abs(fract(uv.x / 0.18) - 0.5));
    }
    if (kind == 5u) {
        return 0.85 + 0.3 * vnoise(uv * 6.0);
    }
    return 0.94 + 0.08 * vnoise(uv * 1.7);
}

// The recent impacts: (wet gloss 0..1, glowing colour front 0..1) here.
fn impacts(p: vec3<f32>) -> vec2<f32> {
    let now = dad_param(10u).x;
    let c = dad_param(3u);
    var wet = 0.0;
    var glow = 0.0;
    for (var i = 0u; i < 6u; i++) {
        let im = dad_param(4u + i);
        let age = now - im.w;
        if (age < 0.0 || age > c.z + 1.0) {
            continue;
        }
        let d = distance(p, im.xyz);
        // Fresh paint stays glossy for a while, drying from the edge in.
        wet = max(wet, clamp(1.0 - age / c.z, 0.0, 1.0) * (1.0 - smoothstep(1.2, 2.2, d)));
        // The colour front: a ring running out from the impact.
        let f = clamp(age / 2.4, 0.0, 1.0);
        let r = c.w * (1.0 - (1.0 - f) * (1.0 - f));
        glow = max(glow, (1.0 - smoothstep(0.0, 0.45, abs(d - r))) * (1.0 - f));
    }
    return vec2<f32>(wet, glow);
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    // Unpack: kind, landmark, AO.
    let ca = f.color.a * 256.0;
    let code = u32(floor(ca));
    let kind = code & 7u;
    let lm = code >> 3u;
    let ao = clamp((fract(ca) - 0.02) / 0.95, 0.0, 1.0);
    let p0 = dad_param(0u);
    let texel = dad_param(3u).x;

    let has = f32(f.uv1.x >= 0.0);
    let uvc = clamp(f.uv1, vec2<f32>(0.0), vec2<f32>(1.0));
    let paint = dad_tex0(uvc) * has;
    let restored = dad_tex1(uvc).r * has;
    let ax = dad_tex0(uvc + vec2<f32>(texel * 1.5, 0.0)).a * has;
    let ay = dad_tex0(uvc + vec2<f32>(0.0, texel * 1.5)).a * has;
    // Derivatives at the top (uniform control flow).
    let dpx = dpdx(f.world_position);
    let dpy = dpdy(f.world_position);
    let duvx = dpdx(f.uv1);
    let duvy = dpdy(f.uv1);
    let fw_a = fwidth(paint.a);
    let fw_r = fwidth(restored);

    // Colour back: painted here, a woken landmark, or a little everywhere
    // as the whole town fills. The comic fills it flat, with an inked rim.
    let fill = smoothstep(0.5 - fw_r, 0.5 + fw_r, restored);
    // The finale: the colour floods out over everything from the middle of
    // the plaza (param 10: y its reach in metres, zw where it starts).
    let fl = dad_param(10u);
    let flood = (1.0 - smoothstep(fl.y - 4.0, fl.y, distance(f.world_position.xz, fl.zw))) * step(0.01, fl.y);
    var restore = max(max(max(fill, landmark(lm)), p0.x * 0.22), flood);
    if (kind == 6u) {
        restore = max(restore, 0.7 + 0.3 * p0.x);
    }
    var base = f.color.rgb * detail(kind, f.uv);
    let g = dot(base, LUM);
    let grey = mix(vec3<f32>(g), g * vec3<f32>(0.86, 0.94, 1.12), 0.85) * p0.w + 0.025;
    var col = mix(grey, max(mix(vec3<f32>(g), base, 1.18), vec3<f32>(0.0)), restore);

    // The sky: unlit, a halftone band towards the horizon.
    if (kind == 6u) {
        let rot = vec2<f32>(f.frag_coord.x - f.frag_coord.y, f.frag_coord.x + f.frag_coord.y) * 0.7071 / 9.0;
        let d = length(fract(rot) - 0.5);
        let amt = 0.35 * clamp(1.0 - abs(f.world_position.y) / 60.0, 0.0, 1.0);
        return vec4<f32>(mix(col, col * 0.82, step(d, amt * 0.6)), 1.0);
    }

    // Paint, its relief (from the coverage's slope) and wet gloss.
    let cov = smoothstep(0.5 - fw_a, 0.5 + fw_a, paint.a);
    col = mix(col, paint.rgb / max(paint.a, 0.001), cov);
    let hit = impacts(f.world_position);
    let wet = hit.x * cov;
    var n = f.world_normal;
    let det = duvx.x * duvy.y - duvx.y * duvy.x;
    if (has > 0.5 && abs(det) > 1e-12) {
        let t = (dpx * duvy.y - dpy * duvx.y) / det;
        let b = (dpy * duvx.x - dpx * duvy.x) / det;
        let k = p0.z / (texel * 1.5);
        let grad = ((ax - paint.a) * k * t / max(dot(t, t), 1e-6) + (ay - paint.a) * k * b / max(dot(b, b), 1e-6));
        n = normalize(n - (grad - dot(grad, n) * n));
    }

    var s = dad_surface(f);
    s.base_color = vec4<f32>(col, 1.0);
    s.normal = n;
    s.roughness = mix(mix(0.85, 0.5, cov), 0.06, wet);
    s.metallic = select(0.0, 0.8, kind == 7u) * (1.0 - cov);
    s.occlusion = ao;
    let lit = dad_lit(s, f);

    // Comic: light in three flat bands, halftone in the shade.
    let ratio = dot(lit.rgb, LUM) / max(dot(col, LUM), 0.02) / p0.y;
    var band = 1.0;
    if (ratio < 0.42) {
        band = 0.58;
    } else if (ratio < 0.78) {
        band = 0.8;
    }
    var c = col * band * mix(0.6, 1.0, ao);
    let rot = vec2<f32>(f.frag_coord.x - f.frag_coord.y, f.frag_coord.x + f.frag_coord.y) * 0.7071 / 7.0;
    let dots = length(fract(rot) - 0.5);
    let dark = clamp((0.85 - ratio) * 1.3, 0.0, 1.0);
    c = mix(c, c * 0.45, step(dots, dark * 0.42) * step(band, 0.9));
    // A hard comic highlight on glossy paint.
    let h = normalize(dad_sun_direction() + f.view_dir);
    let spec = pow(max(dot(n, h), 0.0), mix(30.0, 160.0, wet));
    c = mix(c, vec3<f32>(1.0), step(0.55, spec) * cov * (0.4 + 0.6 * wet));
    // Ink: paint edges, the rim of the colour coming back, silhouettes.
    let edge = 1.0 - smoothstep(0.0, 2.2 * fw_a + 0.02, abs(paint.a - 0.5));
    c = mix(c, INK, edge * step(0.02, fw_a) * has);
    let rim = 1.0 - smoothstep(0.0, 1.2 * fw_r + 0.004, abs(restored - 0.5));
    c = mix(c, INK, rim * step(0.004, fw_r) * has * (1.0 - cov) * step(landmark(lm), 0.5) * (1.0 - flood));
    c = mix(c, INK, 1.0 - smoothstep(0.08, 0.18, dot(n, f.view_dir)));
    // The colour front's warm shimmer.
    c += vec3<f32>(1.0, 0.8, 0.42) * hit.y * 0.3 * (1.0 - cov);
    return vec4<f32>(c, 1.0);
}
