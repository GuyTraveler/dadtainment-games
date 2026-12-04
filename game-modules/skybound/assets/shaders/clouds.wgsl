// The cloud sea and the cloud bank, raymarched at low resolution in their
// own view (about 480x270 on a 1080p TV) on a camera-facing quad.
//
// - Shape: a coverage field (cumulus heaps, the start's bank) carved by
//   noise; the engine's tiling noise texture (slot 0) stands in for a 3D
//   noise by blending two slices.
// - Light: four taps toward the moon, a soft multiple-scattering term,
//   sky-visibility occlusion (dark hollows, bright tops) and a teal glow
//   from below (the islands' light).
// - Islands: the march stops at the scene distance from the occluder view
//   (slot 2), so islands stand inside the clouds.
// - Temporal accumulation: each frame starts its march at a new offset and
//   is blended with last frame's result (slot 1), reprojected with last
//   frame's camera (params 8-11). 48 steps then look like hundreds.
//
// Output: premultiplied colour, alpha = coverage.
//
// Params: 0 moon dir (w steps), 1 moon colour (w sigma), 2 ambient top
// (w cloud base), 3 ambient bottom (w slab top), 4 bank (x, z, radius,
// top), 5 (sea low top, sea high top, coverage, fog distance), 6 under-glow
// (w new sample weight), 7 camera forward (w frame), 8-11 last frame's
// clip_from_world columns, 12 horizon colour (w history valid), 13 (wind,
// shape scale, detail scale, max distance), 14 the quality tier's cost
// switches (x light taps 2 or 4, y sky occlusion on, z detail erosion on,
// w the longest march in metres: fog hides what's beyond).

fn noise4(uv: vec2<f32>) -> vec4<f32> {
    return dad_tex0_lod(uv, 0.0);
}

// 3D-ish noise from the 2D texture: two slices a quarter tile apart.
fn noise3(p: vec3<f32>) -> vec4<f32> {
    let z = p.y * 4.0;
    let iz = floor(z);
    let fz = z - iz;
    let o = vec2<f32>(0.137, 0.291);
    let a = noise4(p.xz + o * iz);
    let b = noise4(p.xz + o * (iz + 1.0));
    return mix(a, b, fz * fz * (3.0 - 2.0 * fz));
}

fn fbm(n: vec4<f32>) -> f32 {
    return dot(n, vec4<f32>(0.5, 0.25, 0.15, 0.1)) / 1.0;
}

fn hg(mu: f32, g: f32) -> f32 {
    let g2 = g * g;
    return (1.0 - g2) / pow(1.0 + g2 - 2.0 * g * mu, 1.5);
}

fn density(pw: vec3<f32>, detail: bool, fine: f32) -> f32 {
    let base = dad_param(2u).w;
    let top = dad_param(3u).w;
    if pw.y < base || pw.y > top {
        return 0.0;
    }
    let sea = dad_param(5u);
    let sc = dad_param(13u);
    let q = pw + vec3<f32>(1.0, 0.0, 0.35) * dad_time() * sc.x;
    let cs = fbm(noise4(q.xz / (sc.y * 9.0)));
    var cov = mix(0.6, 1.0, smoothstep(0.3, 0.72, cs)) * sea.z;
    var top_l = mix(sea.x, sea.y, cov * cov);
    let bank = dad_param(4u);
    var bk = 0.0;
    if bank.z > 0.0 {
        bk = 1.0 - smoothstep(bank.z * 0.55, bank.z, length(pw.xz - bank.xy));
        top_l = mix(top_l, max(top_l, bank.w), bk);
        cov = max(cov, bk);
    }
    // Cumulus heaps: mid-scale bumps on the tops (gentler on the bank, so
    // the climb out of it ends where the route says).
    let heap = fbm(noise4(q.xz / (sc.y * 0.7) + vec2<f32>(0.37, 0.11)));
    top_l += (heap - 0.45) * 110.0 * (1.0 - 0.7 * bk);
    let h = (pw.y - base) / max(top_l - base, 1.0);
    if h > 1.0 {
        return 0.0;
    }
    let profile = smoothstep(0.0, 0.08, h) * clamp((1.0 - h) * 5.0, 0.0, 1.0);
    let m = cov * profile;
    let n = fbm(noise3(q / sc.y));
    var d = clamp((n - (1.0 - m)) / max(m, 0.001), 0.0, 1.0);
    if detail && d > 0.0 {
        let e = fbm(noise3(q / sc.z)) * mix(0.75, 1.0, fine);
        d = clamp((d - e * 0.45) / (1.0 - e * 0.45), 0.0, 1.0);
    }
    return d;
}

fn white(px: vec2<f32>) -> f32 {
    var x = fract(px * vec2<f32>(0.1031, 0.1030));
    x += dot(x, x.yx + 33.33);
    return fract((x.x + x.y) * x.x);
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let ro = dad_camera_position();
    let rd = -f.view_dir;
    let sc = dad_param(13u);
    // Where the islands are (m along this ray), from the occluder view.
    let tmax = min(dad_tex2_lod(f.screen_uv, 0.0).r, sc.w);
    let base = dad_param(2u).w;
    let top = dad_param(3u).w;
    var t0 = 0.0;
    var t1 = tmax;
    if abs(rd.y) < 0.0001 {
        if ro.y < base || ro.y > top {
            return vec4<f32>(0.0);
        }
    } else {
        let ta = (base - ro.y) / rd.y;
        let tb = (top - ro.y) / rd.y;
        t0 = max(min(ta, tb), 0.0);
        t1 = min(max(ta, tb), tmax);
    }
    let q = dad_param(14u);
    t1 = min(t1, t0 + q.w);
    if t1 <= t0 {
        return vec4<f32>(0.0);
    }
    let moon = normalize(dad_param(0u).xyz);
    let mu = dot(rd, moon);
    let phase = mix(hg(mu, 0.62), hg(mu, -0.2), 0.45);
    let sigma = dad_param(1u).w;
    let fogd = dad_param(5u).w;
    let horizon = dad_param(12u).rgb;
    let steps = i32(dad_param(0u).w);
    let jit = fract(white(f.frag_coord.xy) + dad_param(7u).w * 0.618034);
    var tr = 1.0;
    var col = vec3<f32>(0.0);
    var t_rep = -1.0;
    let span = t1 - t0;
    for (var i = 0; i < steps; i++) {
        let k = (f32(i) + jit) / f32(steps);
        let t = t0 + span * k * k;
        let dt = span * (2.0 * k + 1.0 / f32(steps)) / f32(steps);
        let pw = ro + rd * t;
        let d = density(pw, q.z > 0.5, 1.0 - smoothstep(250.0, 1200.0, t));
        if d > 0.002 {
            var od = 0.0;
            if q.x > 3.0 {
                od = density(pw + moon * 10.0, false, 0.0) * 10.0;
                od += density(pw + moon * 30.0, false, 0.0) * 20.0;
                od += density(pw + moon * 70.0, false, 0.0) * 40.0;
                od += density(pw + moon * 150.0, false, 0.0) * 80.0;
            } else {
                od = density(pw + moon * 18.0, false, 0.0) * 30.0;
                od += density(pw + moon * 90.0, false, 0.0) * 120.0;
            }
            od *= sigma;
            let ts = exp(-od);
            let ts2 = exp(-od * 0.25);
            let h01 = clamp((pw.y - base) / (top - base), 0.0, 1.0);
            var ao = mix(0.55, 1.0, h01);
            if q.y > 0.5 {
                let upd = density(pw + vec3<f32>(0.0, 30.0, 0.0), false, 0.0) * 30.0 + density(pw + vec3<f32>(0.0, 90.0, 0.0), false, 0.0) * 60.0;
                ao = mix(0.35, 1.0, exp(-upd * sigma * 0.7));
            }
            let amb = mix(dad_param(3u).rgb, dad_param(2u).rgb, clamp(h01 * 1.15, 0.0, 1.0)) * ao;
            var l = dad_param(1u).rgb * (ts * phase + ts2 * 0.3 * phase) + amb;
            l += dad_param(6u).rgb * exp(-h01 * 4.0) * (0.6 + 0.8 * d);
            l = mix(l, horizon, 1.0 - exp(-t / fogd));
            let a = exp(-d * sigma * dt);
            col += tr * l * (1.0 - a);
            tr *= a;
            if t_rep < 0.0 && tr < 0.6 {
                t_rep = t;
            }
            if tr < 0.01 {
                break;
            }
        }
    }
    let cur = vec4<f32>(col, 1.0 - tr);
    if dad_param(12u).w < 0.5 {
        return cur;
    }
    // Temporal accumulation: this pixel's cloud, where it was last frame.
    if t_rep < 0.0 {
        t_rep = min(t1, 4000.0);
    }
    let prev = mat4x4<f32>(dad_param(8u), dad_param(9u), dad_param(10u), dad_param(11u));
    let pc = prev * vec4<f32>(ro + rd * t_rep, 1.0);
    if pc.w <= 0.0 {
        return cur;
    }
    let uv = pc.xy / pc.w * vec2<f32>(0.5, -0.5) + 0.5;
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) {
        return cur;
    }
    return mix(dad_tex1_lod(uv, 0.0), cur, dad_param(6u).w);
}

// Fills this view: the quad's corners (local +-0.5) placed in front of the
// camera at `dist` (m), the camera's axes and lens read from the view's
// own clip_from_world, so the quad is exactly the frame (no lag).
fn fill_view(v: DadVertex, dist: f32) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let m = dad_clip_from_world();
    let r0 = vec3<f32>(m[0][0], m[1][0], m[2][0]);
    let r1 = vec3<f32>(m[0][1], m[1][1], m[2][1]);
    let r3 = vec3<f32>(m[0][3], m[1][3], m[2][3]);
    let sx = length(r0);
    let sy = length(r1);
    let right = r0 / sx;
    let up = r1 / sy;
    let fwd = normalize(r3);
    o.world_position = dad_camera_position() + fwd * dist + right * (v.position.x * 2.2 * dist / sx) + up * (v.position.y * 2.2 * dist / sy);
    o.world_normal = -fwd;
    return o;
}

fn dad_vertex(v: DadVertex) -> DadVertexOut {
    return fill_view(v, 1.0);
}
