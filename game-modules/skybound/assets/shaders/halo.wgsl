// A wisp's glow: a camera-facing soft halo with a four-point sparkle,
// one instance per wisp. Params: 0 colour (w: strength), 1 x: the
// sparkle's spin.

fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    // The instance's size, from how far the default transform moved the
    // corner; then face the camera.
    let size = length(o.world_position - v.instance_origin) / max(length(v.position.xy), 1e-4);
    let to = normalize(dad_camera_position() - v.instance_origin);
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to));
    let up = cross(to, right);
    let spin = dad_param(1u).x * dad_time() + v.instance_origin.x * 0.3;
    let p = vec2<f32>(v.position.x * cos(spin) - v.position.y * sin(spin), v.position.x * sin(spin) + v.position.y * cos(spin));
    o.world_position = v.instance_origin + (right * p.x + up * p.y) * size;
    o.world_normal = to;
    return o;
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let q = f.uv * 2.0 - 1.0;
    let r = length(q);
    let glow = pow(max(1.0 - r, 0.0), 2.6);
    let star = ((1.0 - min(abs(q.x) * 14.0, 1.0)) * pow(max(1.0 - abs(q.y), 0.0), 3.0)
        + (1.0 - min(abs(q.y) * 14.0, 1.0)) * pow(max(1.0 - abs(q.x), 0.0), 3.0)) * 0.8;
    let flicker = 0.85 + 0.15 * sin(dad_time() * 7.0 + f.world_position.x);
    let c = dad_param(0u);
    return vec4<f32>(c.rgb * c.w * min(glow + star, 1.0) * flicker, 0.0);
}
