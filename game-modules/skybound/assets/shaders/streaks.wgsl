// Wind streaks rushing past the camera: one static mesh of thin quads
// that this vertex shader places round the camera every frame, scrolling
// toward it at the flyer's speed. uv1: each streak's seeds; uv.x: its
// head (0) or tail (1); uv.y: its side (-1, 1).
// Params: 0 camera position (w: speed), 1 forward (w: brightness),
// 2 right, 3 up, 4 colour.

const SPAN: f32 = 70.0;

fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let cam = dad_param(0u);
    let fwd = dad_param(1u).xyz;
    let right = dad_param(2u).xyz;
    let up = dad_param(3u).xyz;
    let s = v.uv1;
    let r = 3.0 + s.x * 14.0;
    let ang = s.y * 6.2832;
    let phase = fract(s.x * 7.13 + s.y * 3.7 + dad_time() * cam.w / SPAN);
    let along = SPAN * (1.0 - phase) - 10.0;
    let len = cam.w * 0.09 * (1.0 + s.y);
    let head = cam.xyz + fwd * along + right * cos(ang) * r + up * sin(ang) * r * 0.7;
    let p = head - fwd * len * v.uv.x;
    let to = normalize(cam.xyz - p);
    let side = normalize(cross(fwd, to));
    o.world_position = p + side * v.uv.y * (0.035 + 0.02 * s.x);
    // Fade in and out along the scroll.
    let fade = min(phase * 4.0, 1.0) * min((1.0 - phase) * 3.0, 1.0);
    o.color = vec4<f32>(fade * (1.0 - v.uv.x * 0.9), 0.0, 0.0, 1.0);
    return o;
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let k = f.color.r * dad_param(1u).w * (1.0 - abs(f.uv.y));
    return vec4<f32>(dad_param(4u).rgb * k, 0.0);
}
