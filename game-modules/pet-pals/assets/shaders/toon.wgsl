// Pet Pals' Cosy look: pastel flat shading with one gentle highlight (the
// concept's soft radial overlay, in 3D). Vertex colour is the paint. The
// light is fixed in the params, not the scene's suns, so the animals and
// the sets keep the same soft look everywhere; the outline is a separate
// inverted hull (cosy.rs), so this stays one cheap pass with no textures.
//
// params[0]: tint (rgb), -
// params[1]: the key's direction (towards it, world), the highlight's strength
// params[2]: the shade's tint towards the silhouette (rgb), its strength
// params[3]: form shading (how much the key shapes it), brightness,
//            highlight start (n.l), highlight end (n.l)

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p0 = dad_param(0u);
    let p1 = dad_param(1u);
    let p2 = dad_param(2u);
    let p3 = dad_param(3u);
    var c = f.color.rgb * p0.rgb;
    let n = normalize(f.world_normal);
    let l = normalize(p1.xyz);
    let ndl = dot(n, l);
    // Barely shaped by the key: a soft, wrapped falloff.
    c *= mix(1.0 - p3.x, 1.0, smoothstep(-0.8, 0.7, ndl));
    // A rosy shade rolling towards the edges.
    let edge = 1.0 - clamp(dot(n, f.view_dir), 0.0, 1.0);
    c = mix(c, c * p2.rgb, p2.w * smoothstep(0.25, 1.0, edge));
    // One gentle highlight where it faces the key.
    let h = smoothstep(p3.z, p3.w, ndl) * p1.w;
    c = mix(c, vec3<f32>(1.0, 1.0, 1.0), h);
    return vec4<f32>(c * p3.y, 1.0);
}
