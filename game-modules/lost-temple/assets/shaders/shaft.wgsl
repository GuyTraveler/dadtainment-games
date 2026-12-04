// A light shaft through the canopy: an open cone drawn additively. The
// fresnel softens its silhouette, uv.y fades its ends, and it fades out
// near the camera (no wall of light when running through one) and far.
//
// params[0]: colour (rgb), intensity (w)
// params[1]: near fade (m), far fade (m)

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let c = dad_param(0u);
    let k = dad_param(1u);
    let d = distance(dad_camera_position(), f.world_position);
    let edge = pow(abs(dot(f.world_normal, f.view_dir)), 2.2);
    let v = f.uv.y;
    let along = smoothstep(0.0, 0.3, v) * (1.0 - smoothstep(0.55, 1.0, v));
    let near = smoothstep(k.x * 0.25, k.x, d);
    let far = 1.0 - smoothstep(k.y * 0.5, k.y, d);
    let n = dad_noise3(vec3<f32>(f.uv.x * 7.0, v * 2.5 - dad_time() * 0.12, f.world_position.x * 0.05));
    let a = edge * along * near * far * (0.55 + 0.45 * n) * c.w;
    return vec4<f32>(c.rgb * a, 0.0);
}
