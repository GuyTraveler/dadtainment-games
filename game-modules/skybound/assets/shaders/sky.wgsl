// The night sky on a big sphere round the camera: a moonlit gradient, a
// last glow of dusk low on one side, twinkling stars and the full moon.
// Params: 0 moon dir (w: moon brightness), 1 zenith, 2 horizon (moon
// side), 3 horizon (away), 4 dusk glow (xyz colour, w strength), 5 dusk
// direction, 6 below the horizon.

fn hash33(q: vec3<f32>) -> vec3<f32> {
    var x = fract(q * vec3<f32>(0.1031, 0.1030, 0.0973));
    x += dot(x, x.yxz + 33.33);
    return fract((x.xxy + x.yxx) * x.zyx);
}

fn stars(d: vec3<f32>) -> vec3<f32> {
    let q = d * 380.0;
    let h = hash33(floor(q));
    let f = fract(q) - 0.5 - (h - 0.5) * 0.6;
    let s = smoothstep(0.11, 0.0, length(f)) * step(0.972, h.x);
    let tw = 0.7 + 0.3 * sin(dad_time() * (1.0 + h.y * 3.0) + h.z * 40.0);
    let tint = mix(vec3<f32>(0.7, 0.8, 1.0), vec3<f32>(1.0, 0.85, 0.7), h.z);
    return tint * s * tw * (2.0 + 6.0 * h.y);
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let d = -f.view_dir;
    let md = normalize(dad_param(0u).xyz);
    let mm = dot(d, md);
    let side = dot(normalize(vec2<f32>(d.x, d.z) + vec2<f32>(1e-5, 0.0)), normalize(vec2<f32>(md.x, md.z) + vec2<f32>(1e-5, 0.0))) * 0.5 + 0.5;
    let horizon = mix(dad_param(3u).rgb, dad_param(2u).rgb, side);
    let up = clamp(d.y, 0.0, 1.0);
    var c = mix(horizon, dad_param(1u).rgb, pow(up, 0.45));
    // Dusk's last light, low on one side.
    let dusk = dad_param(4u);
    let dd = normalize(dad_param(5u).xyz);
    let g = max(dot(normalize(vec3<f32>(d.x, 0.0, d.z)), normalize(vec3<f32>(dd.x, 0.0, dd.z))), 0.0);
    c += dusk.rgb * dusk.w * pow(g, 3.0) * exp(-abs(d.y) * 9.0);
    // Below the horizon the haze deepens into the abyss under the clouds.
    c = mix(c, dad_param(6u).rgb, smoothstep(0.0, 0.35, -d.y));
    c += stars(d) * smoothstep(-0.02, 0.25, d.y);
    // The moon: a disc with faint maria, and its halo.
    let moon = smoothstep(0.99985, 0.99989, mm);
    let mq = (d - md * mm) * 6000.0;
    let maria = 0.8 + 0.2 * sin(mq.x * 0.9 + sin(mq.z * 1.3)) * sin(mq.y * 1.1);
    c += vec3<f32>(1.0, 0.97, 0.9) * moon * dad_param(0u).w * maria;
    c += vec3<f32>(0.35, 0.45, 0.7) * (pow(max(mm, 0.0), 600.0) * 0.6 + pow(max(mm, 0.0), 40.0) * 0.05);
    return vec4<f32>(c, 1.0);
}
