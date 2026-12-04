// Pet Pals fur: shell texturing. Each furry part's mesh is the part (the
// skin, shell 0) and copies of it numbered 1..total in uv1.x; this pushes
// shell k out along the normal by k/active of the fur's length, and each
// shell keeps only the strands' cross-sections at that height, so the
// stack reads as soft plush fur. Shells past the active count (the
// quality tier) collapse to nothing.
//
// Vertex colour: rgb the coat there (markings), alpha the fur's length
// there (0: bare skin: a nose, the inside of an ear). uv counts strand
// cells (one strand each).
//
// Shading is soft and cute: wrapped light with a warm glow where it wraps
// (like light through fur), roots darker than tips, a soft rim of light
// round the silhouette.
//
// params[0]: tint (rgb), fur length (m)
// params[1]: tip colour multiplier (rgb), strand density 0..1
// params[2]: active shells, built shells, wetness 0..1, fluff (strand width)
// params[3]: rim colour (rgb), rim strength
// params[4]: droop (xyz, world, in fur lengths at the tips)
// params[5], [6]: a hand (xyz, world) parting the fur, radius (w; 0 none)
// params[7]: mud 0..1, suds 0..1, sheen 0..1, -

fn shell_index(uv1: vec2<f32>) -> f32 {
    return floor(uv1.x + 0.5);
}

fn part(wp: vec3<f32>, n: vec3<f32>, hand: vec4<f32>) -> vec4<f32> {
    // xyz: push sideways (unit-ish), w: how near (0..1).
    if (hand.w <= 0.0) {
        return vec4<f32>(0.0);
    }
    let d = wp - hand.xyz;
    let dist = length(d);
    let near = 1.0 - smoothstep(hand.w * 0.35, hand.w, dist);
    let side = d - n * dot(d, n);
    return vec4<f32>(side / max(length(side), 0.0001), near);
}

fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let k = shell_index(v.uv1);
    let s = dad_param(2u);
    if (k > s.x + 0.5) {
        // Not drawn at this tier: a degenerate triangle.
        o.world_position = vec3<f32>(0.0, -1000.0, 0.0);
        return o;
    }
    if (k < 0.5) {
        return o;
    }
    let h = k / max(s.x, 1.0);
    let wet = s.z;
    let len = dad_param(0u).w * v.color.a * (1.0 - 0.6 * wet);
    let n = o.world_normal;
    var off = n * len * h;
    // Droop (heavier when wet), a gentle sway.
    let sway = sin(dad_time() * 1.7 + dot(v.instance_origin, vec3<f32>(3.1, 1.7, 2.3))) * 0.15;
    off += (dad_param(4u).xyz * (1.0 + 2.0 * wet) + vec3<f32>(sway, 0.0, 0.0) * 0.3) * len * h * h;
    // Hands part the fur where they touch.
    let a = part(o.world_position, n, dad_param(5u));
    let b = part(o.world_position, n, dad_param(6u));
    let near = max(a.w, b.w);
    off = off * (1.0 - 0.55 * near) + (a.xyz * a.w + b.xyz * b.w) * len * h * 0.9;
    o.world_position += off;
    return o;
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p0 = dad_param(0u);
    let p1 = dad_param(1u);
    let s = dad_param(2u);
    let p7 = dad_param(7u);
    let k = shell_index(f.uv1);
    let h = k / max(s.x, 1.0);
    let fur = f.color.a;
    let cell = floor(f.uv);
    let r0 = dad_hash13(vec3<f32>(cell, 1.7));
    if (k > 0.5) {
        if (fur < 0.03) {
            discard;
        }
        // One strand per cell: a little off-centre, of its own length,
        // tapering to its tip.
        let jit = vec2<f32>(dad_hash13(vec3<f32>(cell, 3.1)), dad_hash13(vec3<f32>(cell, 5.3))) - 0.5;
        let d = length(fract(f.uv) - 0.5 - jit * 0.35);
        let slen = 0.55 + 0.45 * r0;
        let width = (0.45 + 0.25 * s.w) * (1.0 - h / slen);
        if (h > slen || d > width || r0 > p1.w + 0.15) {
            discard;
        }
    }
    let wet = s.z;
    var albedo = f.color.rgb * p0.rgb;
    // Roots in shade, tips lighter; strands vary a little.
    let depth = select(1.0, mix(0.74, 1.0, h), fur >= 0.03);
    albedo *= depth * (0.95 + 0.1 * r0) * mix(vec3<f32>(1.0), p1.rgb, h * h);
    albedo *= 1.0 - 0.3 * wet;
    // Mud, washed off; suds on the outer shells.
    let blot = dad_noise3(f.world_position * 55.0);
    let low = 1.0 - smoothstep(0.06, 0.26, f.world_position.y);
    if (p7.x > 0.0 && blot < p7.x * low * 0.85) {
        albedo = mix(albedo, vec3<f32>(0.23, 0.15, 0.09), 0.85);
    }
    let foam = dad_noise3(f.world_position * 36.0 + vec3<f32>(0.0, dad_time() * 0.2, 0.0));
    let suds = p7.y * smoothstep(0.35, 0.6, foam) * smoothstep(0.2, 0.7, h + 0.3);
    albedo = mix(albedo, vec3<f32>(0.97, 0.97, 1.0), suds);

    let n = normalize(f.world_normal);
    var surf = dad_surface(f);
    surf.base_color = vec4<f32>(albedo, 1.0);
    surf.roughness = mix(0.82, 0.35, max(wet, p7.z * 0.6));
    surf.reflectance = 0.3;
    surf.normal = n;
    surf.occlusion = mix(0.75, 1.0, h);
    let lit = dad_lit(surf, f).rgb;
    // Soft, cute light: the light wraps round the form with a warm glow
    // (as through fur and ears), and a rim lights the silhouette.
    let l = dad_sun_direction();
    let ndl = dot(n, l);
    let wrap = clamp((ndl + 0.55) / 1.55, 0.0, 1.0);
    let glow = max(wrap - max(ndl, 0.0), 0.0);
    let scale = dad_sun_color() * 0.3183;
    let warm = albedo * vec3<f32>(1.0, 0.72, 0.6) * glow * 0.55 * scale;
    let fres = pow(1.0 - clamp(dot(n, f.view_dir), 0.0, 1.0), 3.0);
    let rim = dad_param(3u);
    let rim_light = rim.rgb * rim.w * fres * (0.4 + 0.6 * h) * (scale * 0.35 + dad_ambient() * 0.6);
    return vec4<f32>(lit + warm + rim_light, 1.0);
}
