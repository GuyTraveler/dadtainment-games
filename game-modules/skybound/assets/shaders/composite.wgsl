// Lays the low-resolution cloud layer (premultiplied colour and coverage)
// over the full scene, with a small tent filter for a soft upscale.

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let px = 1.0 / max(dad_tex0_size(), vec2<f32>(1.0));
    var c = vec4<f32>(0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let w = (2.0 - abs(f32(x))) * (2.0 - abs(f32(y))) / 16.0;
            c += dad_tex0_lod(f.screen_uv + vec2<f32>(f32(x), f32(y)) * px * 0.5, 0.0) * w;
        }
    }
    return c;
}

// Fills this view: the quad's corners (local +-0.5) placed in front of the
// camera at `dist` (m), the camera's axes and lens read from the view's
// own clip_from_world, so the quad is exactly the frame (no lag).
fn fill_view(v: DadVertex, dist: f32) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let m = dad_clip_from_world();
    let r0 = vec3<f32>(m[0][0], m[1][0], m[2][0]);
    let r1 = vec3<f32>(m[0][1], m[1][1], m[2][1]);
    let r3 = vec3<f32>(m[0][3], m[1][3], m[2][3]);
    let sx = length(r0);
    let sy = length(r1);
    let right = r0 / sx;
    let up = r1 / sy;
    let fwd = normalize(r3);
    o.world_position = dad_camera_position() + fwd * dist + right * (v.position.x * 2.2 * dist / sx) + up * (v.position.y * 2.2 * dist / sy);
    o.world_normal = -fwd;
    return o;
}

fn dad_vertex(v: DadVertex) -> DadVertexOut {
    return fill_view(v, 40.0);
}
