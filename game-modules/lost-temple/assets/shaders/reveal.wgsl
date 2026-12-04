// The discoveries' light (reveal.rs): stateless particles round a find.
// One static mesh of small diamonds (seed in uv1.x, corner in uv), placed
// from the node's origin by the seed and the time, so nothing is simulated
// or uploaded per frame; the game fades them with params[2].w.
//
// params[0]: radius (x), height (y: negative falls), spin (z), rate (w)
// params[1]: particle size (x), mode (y: 0 motes spiralling up, 1 dust
//            drifting down, 2 a soft halo: one billboard at the origin)
// params[2]: colour (rgb), strength (w)

fn h(seed: f32, k: f32) -> f32 {
    return dad_hash13(vec3<f32>(seed, k, seed * 0.37 + k * 1.7));
}

fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let seed = v.uv1.x;
    let b = dad_param(0u);
    let k = dad_param(1u);
    let t = dad_time();
    let r = vec3<f32>(h(seed, 1.0), h(seed, 2.0), h(seed, 3.0));
    let origin = v.instance_origin;
    var p = origin;
    var size = k.x;
    var life = 0.5;
    if (k.y < 0.5) {
        // Motes: each rises on its own slow spiral, fading in and out.
        life = fract(t * (0.18 + r.x * 0.14) * b.w + r.y);
        let ang = r.z * 6.2832 + life * b.z * 6.2832 * (0.7 + r.x * 0.6);
        let rad = b.x * (0.25 + 0.75 * r.x) * (1.0 - 0.45 * life);
        p = origin + vec3<f32>(cos(ang) * rad, life * b.y, sin(ang) * rad);
        size = k.x * (0.6 + r.z * 0.8);
    } else if (k.y < 1.5) {
        // Dust: sifting down from a ledge, drifting a little.
        life = fract(t * (0.2 + r.x * 0.15) * b.w + r.y);
        let ang = r.z * 6.2832;
        let rad = b.x * sqrt(r.x);
        let sway = vec3<f32>(sin(t * 1.3 + seed) * 0.12, 0.0, cos(t * 1.1 + seed * 1.3) * 0.12) * life;
        p = origin + vec3<f32>(cos(ang) * rad, life * b.y, sin(ang) * rad) + sway;
        size = k.x * (0.5 + r.y);
    } else {
        // The halo: one soft disc facing the camera, breathing slowly.
        size = k.x * 1.4142 * (0.94 + 0.06 * sin(t * 1.7));
    }
    let to_cam = normalize(dad_camera_position() - p);
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_cam));
    let up = cross(to_cam, right);
    let c = v.uv * size;
    o.world_position = p + right * c.x + up * c.y;
    o.world_normal = to_cam;
    o.uv1 = vec2<f32>(seed, life);
    return o;
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let k = dad_param(1u);
    let c = dad_param(2u);
    let fade = sin(f.uv1.y * 3.14159);
    if (k.y < 0.5) {
        let d = 1.0 - clamp(abs(f.uv.x) + abs(f.uv.y), 0.0, 1.0);
        let a = d * d * c.w * fade;
        return vec4<f32>(c.rgb * a, 0.0);
    }
    if (k.y < 1.5) {
        let d = 1.0 - clamp(abs(f.uv.x) + abs(f.uv.y), 0.0, 1.0);
        return vec4<f32>(c.rgb, d * c.w * fade);
    }
    // (The diamond's corners are at 1: the disc ends at its edges' middle.)
    let q = max(1.0 - length(f.uv) / 0.7071, 0.0);
    let a = q * q * c.w;
    return vec4<f32>(c.rgb * a, 0.0);
}
