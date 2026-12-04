//! The game's WGSL materials (docs/SDK3D.md's contract: the engine wraps
//! these functions with its bindings and entry points).

/// The sky: a gradient from the horizon up, the sun's warm glow and disc,
/// soft drifting clouds lit from the sun's side.
/// Params: 0 zenith, 1 horizon, 2 towards the sun (xyz), w: the disc's
/// size (a cosine); 3 the sun's colour, w: its glow; 4 x clouds, y the
/// clouds' brightness; 5 below the horizon.
pub const SKY: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let dir = normalize(f.world_position - dad_camera_position());
    let h = dir.y;
    let sun = dad_param(2u);
    let sc = dad_param(3u);
    let o = dad_param(4u);
    let hor = dad_param(1u).rgb;
    var c = mix(hor, dad_param(0u).rgb, pow(clamp(h, 0.0, 1.0), 0.55));
    let sd = max(dot(dir, normalize(sun.xyz)), 0.0);
    c = c + sc.rgb * (pow(sd, 6.0) * 0.25 + pow(sd, 48.0) * 0.6) * sc.w * (1.0 - 0.5 * clamp(h, 0.0, 1.0));
    // Soft, puffy clouds drifting slowly, lit warm on the sun's side.
    let cp = dir.xz / max(h + 0.12, 0.05);
    let n = dad_noise3(vec3<f32>(cp * vec2<f32>(0.42, 0.8) + vec2<f32>(dad_time() * 0.004, 0.0), 0.0)) * 0.6
          + dad_noise3(vec3<f32>(cp * 1.6, 4.1)) * 0.3 + dad_noise3(vec3<f32>(cp * 4.0, 7.3)) * 0.1;
    let cloud = smoothstep(0.48, 0.74, n) * smoothstep(0.02, 0.22, h) * o.x;
    let lit = mix(vec3<f32>(1.0, 1.0, 1.02) * o.y, sc.rgb * 0.7 + hor * 0.5, pow(sd, 3.0) * 0.6);
    let shade = mix(lit * 0.82, lit, smoothstep(0.5, 0.8, n));
    c = mix(c, shade, cloud * 0.85);
    let disc = smoothstep(sun.w, sun.w + 0.0002, sd);
    c = c + sc.rgb * disc * 14.0;
    c = mix(c, dad_param(5u).rgb, smoothstep(0.0, -0.06, h));
    return vec4<f32>(c, 1.0);
}
"#;

/// The meadow: two greens mixed by soft noise patches, clover-dark spots,
/// a sunny sheen, and a gentle trampled lawn where the players stand.
/// Params: 0 lush green, 1 sunny green, 2 dry tips, w: patchiness;
/// 3 the lawn's centre (x, z) and radius (z), w: its strength.
/// Texture 0: the engine's noise.
pub const MEADOW: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p = f.world_position.xz;
    let a = dad_tex0(p * 0.06);
    let b = dad_tex0(p * 0.31 + vec2<f32>(0.37, 0.11));
    let c = dad_tex0(p * 1.7 + vec2<f32>(0.71, 0.53));
    var col = mix(dad_param(0u).rgb, dad_param(1u).rgb, smoothstep(0.3, 0.75, a.x * 0.7 + b.y * 0.3));
    col = mix(col, dad_param(2u).rgb, smoothstep(0.62, 0.9, b.z) * dad_param(2u).w);
    // Fine blades: a little light and dark at a small scale.
    col = col * (0.86 + 0.28 * c.w);
    // Clover-dark spots.
    col = col * (1.0 - 0.18 * smoothstep(0.72, 0.85, a.w * 0.5 + c.x * 0.5));
    // The lawn round the players: trimmed, a touch lighter.
    let l = dad_param(3u);
    let d = length(vec2<f32>((p.x - l.x) * 0.55, p.y - l.y)) / max(l.z, 0.01);
    col = mix(col, dad_param(1u).rgb * 1.08, (1.0 - smoothstep(0.6, 1.0, d)) * l.w);
    var s = dad_surface(f);
    s.base_color = vec4<f32>(col, 1.0);
    s.roughness = 0.88;
    s.reflectance = 0.3;
    // Bumpy blades, from the noise.
    let g = vec2<f32>(c.x - 0.5, c.y - 0.5) * 0.35;
    s.normal = normalize(vec3<f32>(g.x, 1.0, g.y));
    return dad_lit(s, f);
}
"#;

/// The storybook look for every modelled piece (props, the pet, the
/// creatures): its vertex colour in soft toon bands (a picture-book's flat
/// light and shade with a soft edge between them), cool shadows and warm
/// light, a gentle rim of light, and a thin ink line at the silhouette.
/// Params: 0 tint (rgb), w: the ink line's strength; 1 x bands, y the
/// bands' softness (0..0.5), z the rim's strength, w the shadow's depth.
pub const TOON: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let t = dad_param(0u);
    let p = dad_param(1u);
    let base = f.color.rgb * t.rgb;
    var s = dad_surface(f);
    s.base_color = vec4<f32>(base, 1.0);
    s.roughness = 0.9;
    s.reflectance = 0.2;
    let lit = dad_lit(s, f).rgb;
    let w = vec3<f32>(0.299, 0.587, 0.114);
    let l = dot(lit, w) / max(dot(base, w), 0.02);
    let bands = max(p.x, 2.0);
    let x = clamp(l, 0.0, 1.6) * bands;
    let q = (floor(x) + smoothstep(0.5 - p.y, 0.5 + p.y, fract(x))) / bands;
    let k = clamp(q, 0.0, 1.25);
    var c = base * ((1.0 - p.w) + p.w * 1.45 * k);
    c = c * mix(vec3<f32>(0.88, 0.92, 1.06), vec3<f32>(1.03, 1.0, 0.95), clamp(k, 0.0, 1.0));
    let ndv = max(dot(f.world_normal, f.view_dir), 0.0);
    c = c + base * pow(1.0 - ndv, 3.0) * p.z;
    c = mix(c, base * 0.22, smoothstep(0.78, 0.86, 1.0 - ndv) * t.w);
    return vec4<f32>(c, 1.0);
}
"#;

/// An answer pad: a round storybook page facing the player, a thick rim
/// in its colour, a soft glow while a hand is on it, its colour washing up
/// from the bottom as the hand holds (a bright edge on the rising wash),
/// and a gold ring that breathes on the right one when shown. A pad set
/// aside fades and goes paler, never red.
/// Params: 0 colour, w: lit (0..1); 1 x fade (1 shown), y pale (0..1),
/// z the hint's pulse (0..1), w the hold's fill (0..1); 2 the pad's centre
/// (xyz, world), w its radius.
pub const PAGE: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let c = dad_param(0u);
    let o = dad_param(1u);
    let g = dad_param(2u);
    let rel = (f.world_position - g.xyz) / max(g.w, 0.001);
    let d = length(rel.xy);
    let col = mix(c.rgb, vec3<f32>(0.86, 0.87, 0.88), o.y * 0.75);
    let paper = vec3<f32>(1.0, 0.97, 0.9) * (0.96 + 0.04 * dad_noise3(f.world_position * 40.0));
    let pulse = 0.5 + 0.5 * sin(dad_time() * 5.0);
    let lit = c.w;
    // The rim: thicker and brighter with a hand on it.
    let rim_in = 0.86 - 0.08 * lit;
    let rim = smoothstep(rim_in - 0.015, rim_in + 0.015, d);
    // The hold: the colour washes up from the bottom.
    let level = o.w * 2.08 - 1.04 + 0.03 * sin(dad_time() * 6.0 + rel.x * 8.0);
    let on = step(0.001, o.w);
    let wash = (1.0 - smoothstep(level - 0.03, level + 0.03, rel.y)) * on;
    let crest = (1.0 - smoothstep(0.0, 0.06, abs(rel.y - level))) * on * step(o.w, 0.99);
    var face = mix(paper, mix(paper, col, 0.55), wash) + vec3<f32>(1.0, 1.0, 0.9) * crest * 0.6;
    // The side of the disc (its thickness): the rim colour, a little darker.
    let side = 1.0 - smoothstep(0.6, 0.8, abs(f.world_normal.z));
    var outc = mix(face, col * (1.0 + lit * 0.6), max(rim, side));
    // Light: a soft wrap so it reads as paper, not a sticker.
    let shade = 0.82 + 0.18 * clamp(f.world_normal.y * 0.5 + 0.7, 0.0, 1.0);
    outc = outc * shade * (1.0 + lit * 0.25);
    // The right one shown: a gold ring breathing round it.
    let gold = smoothstep(0.9, 0.97, d) * o.z * (0.6 + 0.4 * pulse);
    outc = mix(outc, vec3<f32>(1.0, 0.85, 0.3) * 1.6, gold);
    let a = o.x;
    return vec4<f32>(outc * a, a);
}
"#;

/// The pond at sunset: mirror-calm water that shows the sky (deep at your
/// feet, the warm horizon further off by Fresnel), slow ripples, a golden
/// glitter path toward the sun, soft rings where things touch the water.
/// Params: 0 deep colour; 1 the sky's colour it shows, w: ripple strength;
/// 2 towards the sun (xyz), w: the glitter's strength; 3 the sun's colour.
/// Texture 0: the engine's noise.
pub const WATER: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p = f.world_position.xz;
    let t = dad_time();
    let r = dad_param(1u).w;
    let n1 = dad_tex0(p * 0.08 + vec2<f32>(t * 0.006, t * 0.004));
    let n2 = dad_tex0(p * 0.31 - vec2<f32>(t * 0.01, -t * 0.007));
    let bump = vec2<f32>(n1.x + n2.y - 1.0, n1.y + n2.x - 1.0) * r;
    let n = normalize(vec3<f32>(bump.x, 1.0, bump.y));
    let v = f.view_dir;
    let fres = 0.12 + 0.88 * pow(1.0 - max(dot(n, v), 0.0), 4.0);
    let refl = reflect(-v, n);
    let sky = mix(dad_param(1u).rgb, dad_param(1u).rgb * vec3<f32>(0.6, 0.7, 1.05), clamp(refl.y * 2.0, 0.0, 1.0));
    var c = mix(dad_param(0u).rgb, sky, fres);
    let sun = dad_param(2u);
    let gl = pow(max(dot(refl, normalize(sun.xyz)), 0.0), 220.0) * sun.w;
    let spark = smoothstep(0.62, 0.8, n2.z) * pow(max(dot(refl, normalize(sun.xyz)), 0.0), 18.0) * sun.w * 0.3;
    c = c + dad_param(3u).rgb * (gl + spark);
    return vec4<f32>(c, 1.0);
}
"#;
