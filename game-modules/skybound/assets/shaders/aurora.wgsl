// An aurora curtain: an additive ribbon (uv.x along it, uv.y up it) with
// vertical rays drifting along. Params: 0 low colour (w: strength),
// 1 high colour. Additive: the engine adds the colour; alpha is 0.

fn h1(x: f32) -> f32 {
    return fract(sin(x * 127.1) * 43758.5453);
}

fn vn(x: f32) -> f32 {
    let i = floor(x);
    let f = fract(x);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(h1(i), h1(i + 1.0), u);
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let uv = f.uv;
    let t = dad_time();
    let x = uv.x * 90.0;
    let rays = vn(x + t * 0.6) * 0.6 + vn(x * 2.7 - t * 0.9) * 0.4;
    let fold = 0.6 + 0.4 * sin(uv.x * 14.0 + t * 0.3);
    let foot = smoothstep(0.0, 0.08, uv.y) * pow(clamp(1.0 - uv.y, 0.0, 1.0), 1.6);
    let edge = smoothstep(0.0, 0.08, uv.x) * smoothstep(1.0, 0.92, uv.x);
    let gaps = smoothstep(0.35, 0.8, vn(uv.x * 11.0 + t * 0.05));
    let k = pow(max(rays, 0.0), 3.0) * fold * foot * edge * gaps;
    let c = mix(dad_param(0u).rgb, dad_param(1u).rgb, smoothstep(0.15, 0.7, uv.y));
    return vec4<f32>(c * k * dad_param(0u).w, 0.0);
}
