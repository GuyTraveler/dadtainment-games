// Stateless particles: falling leaves, dust motes in the light, and the
// waterfall's mist. One static mesh of small diamonds (seed in uv1.x,
// corner in uv); every position is a function of the seed and the time,
// so nothing is simulated or uploaded per frame.
//
// params[0]: the box's half size (xyz), drift speed (w)
// params[1]: particle size (x), mode (y: 0 leaves, 1 motes, 2 mist),
//            the box's centre offset ahead of the camera (z)
// params[2]: colour (rgb), strength (w)
// Leaves and motes live in a box that travels with the camera (wrapping
// round, so they stay put in the world); mist rises from the node.
//
// Mode 3, a puff (a gust of leaves, sand or snow from a wind face; a pot
// bursting into petals): one shot from the node, driven by its age.
// params[0]: velocity (xyz, m/s), spread (w, m/s)
// params[1]: size (x), mode 3 (y), age (z, s; below 0 hidden), emitting
//            for (w, s)
// params[2]: tint (rgb), glow (w: 0 lit chips in their vertex colours,
//            above 0 soft additive specks that bright)
// params[3]: gravity (x, m/s²), swirl (y, m), life (z, s), drag (w, 1/s)
// Each speck's own delay is in uv1.y (several bursts from one mesh).

fn h(seed: f32, k: f32) -> f32 {
    return dad_hash13(vec3<f32>(seed, k, seed * 0.37 + k * 1.7));
}

fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let seed = v.uv1.x;
    let b = dad_param(0u);
    let k = dad_param(1u);
    let t = dad_time();
    let r = vec3<f32>(h(seed, 1.0), h(seed, 2.0), h(seed, 3.0));
    let cam = dad_camera_position();
    var p: vec3<f32>;
    var right: vec3<f32>;
    var up: vec3<f32>;
    if (k.y > 2.5) {
        // A puff: each speck leaves the node after its delay, flies out
        // with the gust (slowed by the air), swirls, falls, and shrinks
        // away at the end of its life.
        let pv = dad_param(3u);
        let life = pv.z * (0.7 + 0.6 * r.y);
        let a = k.z - (r.x * k.w + v.uv1.y);
        let alive = a > 0.0 && a < life;
        let ac = max(a, 0.0);
        let jit = vec3<f32>(h(seed, 4.0), h(seed, 5.0), h(seed, 6.0)) * 2.0 - 1.0;
        let vel = b.xyz * (0.75 + 0.5 * r.z) + jit * b.w;
        let fly = select(ac, (1.0 - exp(-pv.w * ac)) / max(pv.w, 0.0001), pv.w > 0.0);
        let sw = vec3<f32>(sin(ac * 5.0 + seed * 7.0), cos(ac * 4.0 + seed * 3.0) * 0.6, cos(ac * 5.0 + seed * 7.0)) * pv.y * min(ac * 2.0, 1.0);
        p = v.instance_origin + vel * fly + sw - vec3<f32>(0.0, 0.5 * pv.x * ac * ac, 0.0);
        let grow = smoothstep(0.0, 0.08, ac) * (1.0 - smoothstep(life * 0.65, life, ac));
        let s = select(0.0, k.x * (0.6 + 0.8 * r.z) * grow, alive);
        if (dad_param(2u).w > 0.0) {
            // A soft speck facing the camera.
            let to_cam = normalize(cam - p);
            right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_cam));
            up = cross(to_cam, right);
        } else {
            // A chip (a leaf, a petal, a grain) tumbling as it flies.
            let ang = ac * (4.0 + r.x * 6.0) + seed;
            right = vec3<f32>(cos(ang), sin(ang * 0.7) * 0.5, sin(ang));
            up = normalize(cross(right, vec3<f32>(0.3, 1.0, 0.2)));
        }
        let c = v.uv * s;
        o.world_position = p + right * c.x + up * c.y;
        o.world_normal = normalize(cross(right, up));
        o.uv1 = vec2<f32>(seed, 1.0);
        return o;
    }
    if (k.y < 1.5) {
        // Leaves fall and flutter; motes drift slowly.
        let size = b.xyz * 2.0;
        let drift = select(vec3<f32>(0.15, 0.05, 0.1) * (r - 0.5), vec3<f32>(0.6 + r.x * 0.6, -0.6 - r.y * 0.8, 0.8 + r.z), k.y < 0.5) * b.w;
        let centre = cam + vec3<f32>(0.0, 0.0, -k.z);
        let q = r * size + drift * t + vec3<f32>(sin(t * 2.0 + seed) * 0.6, 0.0, cos(t * 1.7 + seed) * 0.4) * (1.0 - k.y);
        p = centre + (fract((q - centre) / size + 0.5) - 0.5) * size;
        if (k.y < 0.5) {
            let ang = t * (1.5 + r.x * 3.0) + seed;
            right = vec3<f32>(cos(ang), sin(ang * 0.7) * 0.5, sin(ang));
            up = normalize(cross(right, vec3<f32>(0.3, 1.0, 0.2)));
        } else {
            let to_cam = normalize(cam - p);
            right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_cam));
            up = cross(to_cam, right);
        }
    } else {
        // Mist: rises and spreads from the waterfall's foot over its life.
        let life = fract(t * (0.15 + r.x * 0.1) + r.y);
        let origin = v.instance_origin;
        p = origin + vec3<f32>((r.x - 0.5) * b.x * 2.0 - life * 3.0, life * b.y, (r.z - 0.5) * b.z * 2.0);
        let to_cam = normalize(cam - p);
        right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_cam));
        up = cross(to_cam, right);
        let grow = 0.6 + life * 1.6;
        right *= grow;
        up *= grow;
    }
    let c = v.uv * k.x;
    o.world_position = p + right * c.x + up * c.y;
    o.world_normal = normalize(cross(right, up));
    o.uv1 = vec2<f32>(seed, select(1.0, fract(t * (0.15 + r.x * 0.1) + r.y), k.y > 1.5));
    return o;
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let k = dad_param(1u);
    let c = dad_param(2u);
    let d = 1.0 - clamp(abs(f.uv.x) + abs(f.uv.y), 0.0, 1.0);
    if (k.y > 2.5) {
        if (c.w > 0.0) {
            let a = d * d * c.w;
            return vec4<f32>(c.rgb * f.color.rgb * a, 0.0);
        }
        var s = dad_surface(f);
        s.base_color = vec4<f32>(f.color.rgb * c.rgb, 1.0);
        return dad_lit(s, f);
    }
    if (k.y < 0.5) {
        var s = dad_surface(f);
        s.base_color = vec4<f32>(f.color.rgb, 1.0);
        return dad_lit(s, f);
    }
    if (k.y < 1.5) {
        // A soft glowing speck, brighter towards the sun.
        let sun = pow(max(dot(-f.view_dir, dad_sun_direction()), 0.0), 3.0);
        let a = d * d * c.w * (0.3 + sun);
        return vec4<f32>(c.rgb * a, 0.0);
    }
    let life = f.uv1.y;
    let a = d * d * c.w * sin(life * 3.14159);
    return vec4<f32>(c.rgb, a);
}
