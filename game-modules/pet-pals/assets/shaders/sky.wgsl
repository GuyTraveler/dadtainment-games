// Pet Paradise's sky: a soft day sky (pale pink at the horizon to clear
// blue overhead) turning to a warm sunset (gold and peach low down, rose
// and lilac above), a sun with a gentle glow.
//
// params[0]: the sun's direction (towards it), the sunset amount
// params[1]: day horizon (rgb), -
// params[2]: day zenith (rgb), -
// params[3]: sunset horizon (rgb), -
// params[4]: sunset middle (rgb), -
// params[5]: sunset zenith (rgb), -

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p0 = dad_param(0u);
    let dir = normalize(f.world_position - dad_camera_position());
    let up = clamp(dir.y, -0.2, 1.0);
    let day = mix(dad_param(1u).rgb, dad_param(2u).rgb, smoothstep(0.0, 0.55, up));
    let low = mix(dad_param(3u).rgb, dad_param(4u).rgb, smoothstep(0.0, 0.22, up));
    let eve = mix(low, dad_param(5u).rgb, smoothstep(0.18, 0.75, up));
    var c = mix(day, eve, p0.w);
    let sun = normalize(p0.xyz);
    let sd = max(dot(dir, sun), 0.0);
    let glow = pow(sd, 10.0) * 0.35 + pow(sd, 90.0) * 0.5;
    let warm = mix(vec3<f32>(1.0, 0.97, 0.88), vec3<f32>(1.0, 0.78, 0.5), p0.w);
    c = c + warm * glow;
    let disc = smoothstep(0.9990, 0.9994, sd);
    c = mix(c, mix(vec3<f32>(1.0, 0.98, 0.9), vec3<f32>(1.0, 0.86, 0.6), p0.w), disc);
    return vec4<f32>(c, 1.0);
}
