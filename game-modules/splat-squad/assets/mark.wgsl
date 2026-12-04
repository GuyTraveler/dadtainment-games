// Splat Squad's aim marks (the ring where the paint will land, and the
// dots of its arc): flat, unlit, drawn over the town (no depth test), so
// a wall's relief or a tree never hides where a throw is going.
//
// Params: 0: the player's colour (linear rgb). Vertex colour red: 1 the
// player's colour, 0 the comic's ink (the ring's rims).

const INK = vec3<f32>(0.03, 0.02, 0.05);

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let c = dad_param(0u).rgb;
    return vec4<f32>(mix(INK, c, clamp(f.color.r, 0.0, 1.0)), 1.0);
}
