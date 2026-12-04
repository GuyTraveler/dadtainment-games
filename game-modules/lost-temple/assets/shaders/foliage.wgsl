// Lost Temple foliage: GPU wind sway, a wake where the runners pass, and
// leaves that glow when the sun is behind them.
//
// Vertex colour: rgb the leaf's colour, alpha the bend weight (0 at the
// root, 1+ at the tips). Opaque geometry: no alpha test.
//
// params[0]: wind amplitude (m), speed, gust share, flutter (m)
// params[1..4]: the runners' feet (xyz) and wake radius (w; 0 = none)
// params[5]: tint (rgb), back-light strength (w)

fn wake(wp: vec3<f32>, r: vec4<f32>) -> vec2<f32> {
    if (r.w <= 0.0) {
        return vec2<f32>(0.0);
    }
    let d = wp.xz - r.xz;
    let dist = length(d);
    let near = (1.0 - smoothstep(0.3, r.w, dist)) * (1.0 - smoothstep(1.5, 3.0, wp.y - r.y));
    return d / max(dist, 0.001) * near * 0.6;
}

fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let w = v.color.a;
    let p = dad_param(0u);
    let t = dad_time() * p.y;
    let wp = o.world_position;
    let ph = dot(wp.xz, vec2<f32>(0.11, 0.07));
    let gust = 0.5 + 0.5 * sin(t * 0.31 + wp.x * 0.025 + wp.z * 0.04);
    let sway = sin(t + ph) * 0.6 + sin(t * 2.3 + ph * 1.7) * 0.25;
    var off = vec2<f32>(0.8, 0.6) * (sway + gust * p.z) * p.x;
    let fl = sin(t * 6.5 + dot(wp, vec3<f32>(3.1, 2.3, 2.7))) * p.w;
    off += vec2<f32>(fl, -fl * 0.7);
    off += wake(wp, dad_param(1u)) + wake(wp, dad_param(2u)) + wake(wp, dad_param(3u)) + wake(wp, dad_param(4u));
    let b = off * w;
    o.world_position = vec3<f32>(wp.x + b.x, wp.y - dot(b, b) * 0.35, wp.z + b.y);
    return o;
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let tint = dad_param(5u);
    var s = dad_surface(f);
    let albedo = f.color.rgb * tint.rgb;
    s.base_color = vec4<f32>(albedo, 1.0);
    s.roughness = 0.6;
    s.reflectance = 0.45;
    let lit = dad_lit(s, f);
    // Sunlight through the leaf when it is between the camera and the sun.
    let back = pow(max(dot(-f.view_dir, dad_sun_direction()), 0.0), 4.0) * tint.w;
    return vec4<f32>(lit.rgb + albedo * dad_sun_color() * back * 0.12, 1.0);
}
