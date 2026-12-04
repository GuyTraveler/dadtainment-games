// Beat Dojo's anchors: every pad of every player in one instanced draw
// (muted) and one more for the lit ones (glow), pictures from the atlas
// (src/atlas.rs; texture 0: R face, G picture, B rim, A outline).
//
// Each instance carries its picture in its z scale (the quad is flat, so
// z scale moves nothing): floor(code) is seat * 64 + atlas cell, and for
// the glow its fraction is the brightness. The vertex shader reads it back
// as the length of the instance's z axis.
// params:
//   0: x mode (0 muted, 1 glow)
//   1..7: the pitch colours, low to high (melodic voices)
//   8..11: the players' glow colours (HDR)
//   12: muted face, 13: muted rim, 14: muted picture, 15: drum tint

const GRID: f32 = 8.0;
const PADS: f32 = 6.0;
const RING: f32 = 36.0;

fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    var a = v;
    a.position = vec3<f32>(0.0, 0.0, 0.0);
    var b = v;
    b.position = vec3<f32>(0.0, 0.0, 1.0);
    let code = length(dad_vertex_default(b).world_position - dad_vertex_default(a).world_position);
    o.uv1 = vec2<f32>(code, 0.0);
    return o;
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let code = f.uv1.x;
    let id = floor(code);
    let seat = floor(id / 64.0);
    let cell = id - seat * 64.0;
    let cxy = vec2<f32>(cell - floor(cell / GRID) * GRID, floor(cell / GRID));
    let t = dad_tex0((cxy + clamp(f.uv, vec2<f32>(0.002), vec2<f32>(0.998))) / GRID);
    let voice = floor(cell / PADS);
    let rank = cell - voice * PADS;
    // The picture's tint: pitch colours for a melodic voice, warm for drums.
    var tint = dad_param(15u).rgb;
    if (voice > 0.5 && cell < RING) {
        tint = dad_param(1u + u32(rank)).rgb;
    }
    if (dad_param(0u).x < 0.5) {
        // Muted: opaque slate, a paler rim, the picture dimmed and
        // desaturated but still clear to read.
        var c = mix(dad_param(12u).rgb, dad_param(13u).rgb, t.b);
        c = mix(c, mix(dad_param(14u).rgb, tint * 0.55, 0.3), t.g);
        return vec4<f32>(c, t.a);
    }
    // Lit: the rim in the player's colour, the picture in its own.
    let level = fract(code);
    let pc = dad_param(8u + u32(clamp(seat, 0.0, 3.0))).rgb;
    let c = pc * (t.b + 0.12 * t.r * (1.0 - t.g)) + tint * 1.6 * t.g;
    return vec4<f32>(c * level, 0.0);
}
