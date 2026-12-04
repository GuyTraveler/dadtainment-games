// Pet Paradise's world: the Cosy look's soft toon shading (as toon.wgsl:
// one gentle highlight, a rosy shade towards the silhouette), or flat paint
// (the ground, outlines, petals), or lit by the scene's sun (the Fluffy
// look); a little wind in the leaves, flowers and grass (vertex alpha is
// the wind's weight); a soft haze with distance towards the sky's colour;
// the sunset's warmth.
//
// params[0]: mode (0 toon, 1 flat, 2 lit), wind amplitude (m), wind speed, haze strength
// params[1]: the key's direction (towards it), the highlight's strength
// params[2]: the shade's tint towards the silhouette (rgb), its strength
// params[3]: form shading, brightness, highlight start (n.l), highlight end (n.l)
// params[4]: haze colour (rgb), haze start (m)
// params[5]: sunset tint (rgb), sunset amount
// params[6]: haze end (m), -, -, -

fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let p = dad_param(0u);
    let w = v.color.a * p.y;
    if (w > 0.0) {
        let ph = dot(o.world_position.xz, vec2<f32>(0.23, 0.17));
        let t = dad_time() * p.z;
        let sway = vec3<f32>(sin(t + ph) + 0.35 * sin(t * 2.3 + ph * 1.7), 0.0, 0.6 * cos(t * 0.8 + ph * 1.3));
        o.world_position = o.world_position + sway * w;
    }
    return o;
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p0 = dad_param(0u);
    let p1 = dad_param(1u);
    let p2 = dad_param(2u);
    let p3 = dad_param(3u);
    let p4 = dad_param(4u);
    let p5 = dad_param(5u);
    let p6 = dad_param(6u);
    var c = f.color.rgb;
    if (p0.x < 0.5) {
        let n = normalize(f.world_normal);
        let l = normalize(p1.xyz);
        let ndl = dot(n, l);
        c = c * mix(1.0 - p3.x, 1.0, smoothstep(-0.8, 0.7, ndl));
        let edge = 1.0 - clamp(dot(n, f.view_dir), 0.0, 1.0);
        c = mix(c, c * p2.rgb, p2.w * smoothstep(0.25, 1.0, edge));
        let h = smoothstep(p3.z, p3.w, ndl) * p1.w;
        c = mix(c, vec3<f32>(1.0, 1.0, 1.0), h);
        c = c * p3.y;
    } else if (p0.x > 1.5) {
        var s = dad_surface(f);
        s.base_color = vec4<f32>(f.color.rgb, 1.0);
        s.roughness = 0.85;
        s.reflectance = 0.3;
        c = dad_lit(s, f).rgb;
    }
    c = mix(c, c * p5.rgb, p5.w);
    let d = distance(f.world_position, dad_camera_position());
    let haze = smoothstep(p4.w, p6.x, d) * p0.w;
    c = mix(c, p4.rgb, haze);
    return vec4<f32>(c, 1.0);
}
