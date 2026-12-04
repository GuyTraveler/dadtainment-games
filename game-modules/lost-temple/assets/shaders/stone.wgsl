// Lost Temple stone and ground: smooth 3D detail noise at two scales
// drives a surface-gradient bump, cavity darkening and moss that grows in
// patches on up-facing surfaces. The vertex colour carries the baked AO,
// worn edges and per-stone tint.
//
// params[0]: moss colour (rgb), moss amount (w)
// params[1]: bump strength, detail scale (per metre), cavity, moss bias

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    var s = dad_surface(f);
    let k = dad_param(1u);
    let m = dad_param(0u);
    let p = f.world_position;
    let n = f.world_normal;
    let sc = k.y * 6.0;
    let h1 = dad_noise3(p * sc) * 0.65 + dad_noise3(p * sc * 2.7 + vec3<f32>(3.1)) * 0.35;
    let h2 = dad_noise3(p * sc * 6.1 + vec3<f32>(7.7));
    let hh = h1 * 0.7 + h2 * 0.3;
    // Bump from the screen-space derivatives of the detail height.
    let dpx = dpdx(p);
    let dpy = dpdy(p);
    let dhx = dpdx(h1);
    let dhy = dpdy(h1);
    let r1 = cross(dpy, n);
    let r2 = cross(n, dpx);
    let det = dot(dpx, r1);
    let grad = sign(det) * (dhx * r1 + dhy * r2);
    s.normal = normalize(abs(det) * n - grad * k.x);
    // Moss: up-facing, in soft patches.
    let spot = dad_noise3(p * 0.35);
    let up = n.y * 0.4 + spot * 0.95 + k.w - 0.42 + (h1 - 0.5) * 0.3;
    let moss = smoothstep(0.4, 0.6, up) * m.w;
    var base = f.color.rgb * mix(1.0 - k.z, 1.0, smoothstep(0.25, 0.75, hh));
    base = mix(base, m.rgb * (0.65 + 0.7 * h2), moss);
    s.base_color = vec4<f32>(base, 1.0);
    s.roughness = mix(0.82, 0.95, moss);
    s.reflectance = 0.35;
    return dad_lit(s, f);
}
