// The waterfall: streaks of noise scrolling down, white foam at the foot
// and the lip, soft side edges. Fog is applied by the engine.
//
// params[0]: deep colour (rgb)
// params[1]: foam colour (rgb)
// params[2]: brightness, flow speed, streak scale, opacity

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let deep = dad_param(0u).rgb;
    let foam = dad_param(1u).rgb;
    let k = dad_param(2u);
    let t = dad_time() * k.y;
    let u = f.uv.x;
    let v = f.uv.y;
    let s = k.z;
    let n1 = dad_noise3(vec3<f32>(u * 22.0 * s, v * 4.0 - t * 1.4, 0.0));
    let n2 = dad_noise3(vec3<f32>(u * 61.0 * s, v * 9.0 - t * 2.9, 3.0));
    let n3 = dad_noise3(vec3<f32>(u * 140.0 * s, v * 22.0 - t * 4.5, 7.0));
    let streak = smoothstep(0.35, 0.95, n1 * 0.5 + n2 * 0.35 + n3 * 0.25);
    let foot = smoothstep(0.78, 1.0, v);
    let lip = 1.0 - smoothstep(0.0, 0.06, v);
    let edge = smoothstep(0.0, 0.12, u) * (1.0 - smoothstep(0.88, 1.0, u));
    let q = clamp(streak * 0.8 + foot * 0.9 + lip * 0.5, 0.0, 1.0);
    let col = mix(deep, foam, q) * k.x;
    let alpha = edge * clamp(k.w * (0.45 + 0.55 * q + foot * 0.4), 0.0, 1.0);
    return vec4<f32>(col, alpha);
}
