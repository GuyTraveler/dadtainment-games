// Beat Dojo's back wall: a sound stage at night, drawn here on one quad
// (no textures). Warm acoustic slats, a soft amber glow low behind the
// players, and an oscilloscope trace drifting across, its swing following
// the music. Everything moves slowly (the anchors stay the brightest,
// steadiest things on screen).
// params:
//   0: x chart time (s), y beat pulse 0..1, z music level 0..1 (smoothed),
//      w the trace's height (m)
//   1: colour at the floor, 2: colour at the top, 3: the trace (HDR),
//   4: the glow behind the players, 5: the light show's colour (HDR)

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p0 = dad_param(0u);
    let x = f.world_position.x;
    let y = f.world_position.y;
    var col = mix(dad_param(1u).rgb, dad_param(2u).rgb, smoothstep(-0.5, 7.5, y));
    // Acoustic slats: soft vertical grooves every 0.6 m.
    let s = fract(x / 0.6);
    let groove = smoothstep(0.0, 0.05, s) * smoothstep(1.0, 0.95, s);
    col = col * (0.72 + 0.28 * groove);
    // The warm glow behind the players, breathing a little on the beat.
    let glow = exp(-abs(x) * 0.16) * exp(-max(y - 0.4, 0.0) * 0.5);
    col = col + dad_param(4u).rgb * glow * (0.85 + 0.15 * p0.y);
    // The oscilloscope trace: three slow sines, a bigger swing when the
    // music is fuller.
    let t = p0.x;
    let amp = 0.06 + 0.2 * p0.z;
    let wave = sin(x * 1.7 + t * 1.3) * 0.55 + sin(x * 3.7 - t * 2.1) * 0.25 + sin(x * 0.55 + t * 0.45) * 0.45;
    let d = abs(y - (p0.w + wave * amp));
    let line = exp(-d * 45.0) + 0.2 * exp(-d * 7.0);
    col = col + dad_param(3u).rgb * line * smoothstep(13.0, 7.0, abs(x));
    // The light show: soft beams of the section's colour sweeping across
    // the upper wall (its strength rides in the colour; none in the menus).
    let sweep = 0.5 + 0.5 * sin(x * 0.9 - t * 1.6);
    let bands = smoothstep(0.55, 1.0, sweep) + 0.35 * smoothstep(0.7, 1.0, 0.5 + 0.5 * sin(x * 2.3 + t * 2.4));
    col = col + dad_param(5u).rgb * bands * smoothstep(1.6, 4.5, y) * (0.75 + 0.25 * p0.y);
    return vec4<f32>(col, 1.0);
}
