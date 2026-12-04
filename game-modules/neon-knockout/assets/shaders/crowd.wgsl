// Beat Dojo's crowd: every fan in one instanced draw (show.rs).
//
// A fan is one mesh: a round back, a head of hair (sometimes a bun), two
// arms on shoulder pivots, a glow stick and a phone light. Parts are
// tagged in uv.x, uv.y runs along an arm (0 shoulder .. 1 hand). The game
// only places each fan; all the dancing is here, from a per-fan seed:
//   - the seed rides in the instance's z scale (1 + seed; the fan's depth
//     is rebuilt at its own size, so it moves nothing);
//   - each fan gets a shirt, hair, skin, a glow stick or phone light (or
//     neither), a dance (bounce, sway, clap, wave) and a slightly loose
//     timing, so no two move in lockstep;
//   - lit warmly from the stage behind them: a gold rim along the top and
//     edges, soft warm fill on their backs. Never from below, no faces.
// params:
//   0: x song time in beats, y beat pulse, z energy (0..1), w cheer (0..1, eased)
//   1: rgb the section's colour (linear), w the jump (0..1)
//   2..5: hit waves: x screen x of the hit (-1..1), y age (s), z strength
//   6: x how far the arms may rise in the middle (under the players)

const PI: f32 = 3.14159265;
const SHOULDER: vec3<f32> = vec3<f32>(0.2, -0.27, 0.0);
const HIP: vec3<f32> = vec3<f32>(0.0, -0.75, 0.0);

fn h1(seed: f32, k: f32) -> f32 {
    return fract(sin(seed * 91.3458 + k * 47.123) * 43758.5453);
}

fn rotz(p: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec3<f32>(c * p.x - s * p.y, s * p.x + c * p.y, p.z);
}

fn pick6(i: f32, a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, d: vec3<f32>, e: vec3<f32>, f: vec3<f32>) -> vec3<f32> {
    if i < 1.0 { return a; }
    if i < 2.0 { return b; }
    if i < 3.0 { return c; }
    if i < 4.0 { return d; }
    if i < 5.0 { return e; }
    return f;
}

// Shirts: warm and cheerful, a few cool ones for contrast (sRGB-ish, linear-ish).
fn shirt(i: f32) -> vec3<f32> {
    return pick6(i, vec3<f32>(0.95, 0.32, 0.22), vec3<f32>(1.0, 0.55, 0.12), vec3<f32>(1.0, 0.78, 0.18),
                 vec3<f32>(0.92, 0.28, 0.52), vec3<f32>(0.18, 0.62, 0.62), vec3<f32>(0.52, 0.32, 0.85));
}

fn hair(i: f32) -> vec3<f32> {
    return pick6(i, vec3<f32>(0.10, 0.05, 0.03), vec3<f32>(0.22, 0.10, 0.04), vec3<f32>(0.05, 0.035, 0.03),
                 vec3<f32>(0.45, 0.14, 0.04), vec3<f32>(0.50, 0.32, 0.11), vec3<f32>(0.16, 0.08, 0.05));
}

fn skin(i: f32) -> vec3<f32> {
    return pick6(i, vec3<f32>(0.98, 0.76, 0.60), vec3<f32>(0.86, 0.60, 0.42), vec3<f32>(0.64, 0.42, 0.28),
                 vec3<f32>(0.45, 0.28, 0.18), vec3<f32>(0.95, 0.70, 0.55), vec3<f32>(0.76, 0.52, 0.36));
}

fn stick(i: f32) -> vec3<f32> {
    return pick6(i, vec3<f32>(1.0, 0.12, 0.5), vec3<f32>(0.08, 0.8, 1.0), vec3<f32>(0.35, 1.0, 0.12),
                 vec3<f32>(1.0, 0.7, 0.08), vec3<f32>(1.0, 0.38, 0.04), vec3<f32>(0.6, 0.25, 1.0));
}

// The angle of an arm from straight up (outwards positive) for a dance.
fn arm_up(style: f32, side: f32, b: f32, ph: f32) -> f32 {
    if style < 1.0 {
        // Bounce: fists pumping in a V on the beat.
        return 0.55 - 0.18 * sin(PI * ph);
    }
    if style < 2.0 {
        // Sway: both arms up, leaning together over two beats.
        return 0.4 + side * 0.3 * sin(PI * b);
    }
    if style < 3.0 {
        // Clap over the head: together on the beat.
        return -0.4 + 0.75 * sin(PI * ph);
    }
    // Wave: both hands up, waving side to side.
    return 0.3 + side * 0.4 * sin(PI * b * 2.0);
}

fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    var a = v;
    a.position = vec3<f32>(0.0, 0.0, 0.0);
    let o0 = dad_vertex_default(a).world_position;
    a.position = vec3<f32>(1.0, 0.0, 0.0);
    let ax = dad_vertex_default(a).world_position - o0;
    a.position = vec3<f32>(0.0, 1.0, 0.0);
    let ay = dad_vertex_default(a).world_position - o0;
    a.position = vec3<f32>(0.0, 0.0, 1.0);
    let az = dad_vertex_default(a).world_position - o0;
    let size = length(ax);
    if size < 0.001 {
        return o;
    }
    let zl = length(az);
    let seed = clamp(zl - 1.0, 0.0, 1.0) * 97.0;
    let part = v.uv.x;
    let along = v.uv.y;

    let p0 = dad_param(0u);
    let p1 = dad_param(1u);
    let energy = p0.z;
    let style = floor(h1(seed, 1.0) * 4.0);
    let keen = h1(seed, 3.0);
    // Loose timing: each fan a little ahead or behind the beat.
    let b = p0.x + (h1(seed, 2.0) - 0.5) * 0.18;
    let ph = fract(b);
    let sx = dad_world_to_screen_uv(o0).x * 2.0 - 1.0;
    let middle = 1.0 - smoothstep(0.3, 0.6, abs(sx));

    // Hit waves: a hop and a cheer rolling out from the player's side.
    var hop = 0.0;
    for (var i = 2u; i < 6u; i = i + 1u) {
        let w = dad_param(i);
        let local = w.y - abs(sx - w.x) / 1.8 - keen * 0.05;
        if local > 0.0 && local < 0.55 {
            hop = max(hop, sin(PI * local / 0.55) * w.z);
        }
    }

    // How high the arms are: the dance's own (clappers and wavers go up as
    // the music fills), the chorus's cheer (keen ones first), a hit wave.
    let own = select(0.0, smoothstep(0.45 + 0.35 * keen, 0.95, energy), style >= 2.0);
    var lift = clamp(max(own, p0.w * (0.75 + 0.5 * keen)) + hop, 0.0, 1.0);
    lift = lift * mix(1.0, dad_param(6u).x, middle);

    // The body: a bounce on the beat (big for bouncers), a sway, a jump.
    let bounce_amp = select(0.012, 0.04, style < 1.0) * (0.4 + 0.6 * energy);
    var lift_y = bounce_amp * abs(sin(PI * ph)) + p1.w * 0.13 * (0.6 + 0.4 * keen) + hop * 0.07;
    let sway_amp = select(0.03, 0.11, style > 0.5 && style < 1.5) * (0.5 + 0.5 * energy);
    let sway = sway_amp * sin(PI * b + keen);

    var p = v.position;
    var n = v.normal;
    var col = vec3<f32>(1.0);
    var glow = 0.0;
    let si = floor(h1(seed, 4.0) * 6.0);
    let hi = floor(h1(seed, 5.0) * 6.0);
    let ki = floor(h1(seed, 6.0) * 6.0);
    let carry = h1(seed, 7.0);
    if part < 0.5 {
        col = shirt(si);
    } else if part < 1.5 {
        col = hair(hi);
        // The head sways a touch more than the body.
        p = rotz(p, sway * 0.6);
    } else if part < 4.5 || part > 5.5 {
        // An arm (2 left, 3 right) or what the right hand holds (4 stick, 6 light).
        let side = select(-1.0, 1.0, part > 2.5);
        let down = PI - 0.22 - 0.05 * sin(PI * b + keen * 3.0);
        let up = arm_up(style, side, b, ph);
        let ang = mix(down, up, lift);
        if part < 3.5 {
            col = select(skin(ki), shirt(si), along < 0.32);
        } else {
            let holds = select(carry < 0.45, carry > 0.75, part > 5.5);
            if !holds {
                p = vec3<f32>(0.0, 0.46, 0.0);
            }
            if part < 4.5 {
                col = stick(floor(h1(seed, 8.0) * 6.0));
                glow = 3.0 + 1.0 * p0.y;
                // A little wiggle in the hand.
                p = rotz(p - vec3<f32>(0.0, 0.46, 0.0), 0.35 * sin(PI * b * 2.0 + keen)) + vec3<f32>(0.0, 0.46, 0.0);
            } else {
                col = vec3<f32>(1.0, 0.86, 0.62);
                glow = 2.6;
            }
        }
        p = rotz(p, -side * ang) + vec3<f32>(side * SHOULDER.x, SHOULDER.y, SHOULDER.z);
        n = rotz(n, -side * ang);
    } else {
        // The bun (some fans).
        col = hair(hi);
        if h1(seed, 9.0) > 0.3 {
            p = vec3<f32>(0.0, 0.0, 0.0);
        }
        p = rotz(p, sway * 0.6);
    }
    // The whole fan sways from the hips, then bounces.
    p = rotz(p - HIP, sway) + HIP + vec3<f32>(0.0, lift_y, 0.0);
    n = rotz(n, sway);

    let zd = az / zl;
    o.world_position = o0 + ax * p.x + ay * p.y + zd * (size * p.z);
    o.world_normal = normalize(ax * n.x + ay * n.y + zd * (size * n.z));
    o.color = vec4<f32>(col, glow);
    return o;
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p1 = dad_param(1u);
    let glow = f.color.a;
    if glow > 0.5 {
        return vec4<f32>(f.color.rgb * glow, 1.0);
    }
    let n = f.world_normal;
    let facing = clamp(dot(n, f.view_dir), 0.0, 1.0);
    let rim = pow(1.0 - facing, 4.0);
    let top = clamp(n.y, 0.0, 1.0);
    // Warm stage light from behind and above, a touch of the section's colour.
    let warm = vec3<f32>(1.0, 0.72, 0.42);
    let light = mix(warm, p1.rgb / max(max(p1.r, max(p1.g, p1.b)), 0.001), 0.25);
    let energy = dad_param(0u).z;
    let fill = 0.26 + 0.1 * energy;
    // The rim light picks up the surface's own colour, so hair stays hair.
    let tinted = light * (0.35 + 0.65 * f.color.rgb / max(max(f.color.r, max(f.color.g, f.color.b)), 0.05));
    let c = f.color.rgb * (fill + 0.35 * top) + tinted * (0.45 * rim + 0.12 * pow(top, 4.0)) * (0.7 + 0.4 * energy);
    return vec4<f32>(c, 1.0);
}
