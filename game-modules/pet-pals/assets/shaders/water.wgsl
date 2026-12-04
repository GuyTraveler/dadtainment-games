// Pet Paradise's pond and stream: clear shallow water over the sandy bed,
// deeper teal in the middle, the sky in it at a glance, slow ripples,
// little glints of sun, a soft white edge at the shore; warmer at sunset.
// Vertex alpha: 0 at the shore, 1 in the middle.
//
// params[0]: shallow colour (rgb), its opacity
// params[1]: deep colour (rgb), the glints' strength
// params[2]: the sky's colour in it (rgb), the flow along x (the stream)
// params[3]: sunset tint (rgb), sunset amount

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p0 = dad_param(0u);
    let p1 = dad_param(1u);
    let p2 = dad_param(2u);
    let p3 = dad_param(3u);
    let t = dad_time();
    let uv = f.world_position.xz;
    let n1 = dad_noise3(vec3<f32>(uv * 0.8 + vec2<f32>(t * p2.w, 0.0), t * 0.22));
    let n2 = dad_noise3(vec3<f32>(uv * 2.1 + vec2<f32>(7.0, 3.0), t * 0.37));
    let middle = f.color.a;
    var c = mix(p0.rgb, p1.rgb, smoothstep(0.0, 0.9, middle));
    let fres = pow(1.0 - clamp(f.view_dir.y, 0.0, 1.0), 3.0);
    c = mix(c, p2.rgb, fres * 0.65);
    let rip = smoothstep(0.58, 0.66, n1 * 0.65 + n2 * 0.35) - smoothstep(0.66, 0.74, n1 * 0.65 + n2 * 0.35);
    c = c + vec3<f32>(rip * 0.1);
    let g = smoothstep(0.86, 0.95, dad_noise3(vec3<f32>(uv * 5.0, t * 1.1))) * smoothstep(0.2, 0.6, middle);
    c = c + vec3<f32>(g * p1.w);
    let foam = 1.0 - smoothstep(0.0, 0.16, middle + (n2 - 0.5) * 0.08);
    c = mix(c, vec3<f32>(1.0, 1.0, 1.0), foam * 0.75);
    c = mix(c, c * p3.rgb, p3.w);
    let a = mix(p0.w, 0.9, smoothstep(0.0, 0.7, middle));
    return vec4<f32>(c, max(a, foam * 0.8));
}
