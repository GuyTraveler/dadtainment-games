//! The game's WGSL materials (docs/SDK3D.md's contract: the engine wraps
//! these functions with its bindings and entry points).
//!
//! The look is a rainy night in an old town, just after the rain: wet
//! cobbles with puddles mirroring the lamps and the string lights,
//! plastered and brick façades whose windows light up as the party wakes,
//! low mist, a moon behind thin cloud; and as the zombies wake, colour
//! warms into everything.

/// The town's lights drawn by the materials themselves (world.rs `Glow`;
/// quality.rs `real_lights`): on the phone tiers the street lamps, the
/// party lights and the focus lights are not real point lights. Bevy's
/// clustered loop over them cost the S10e's GPU ~29% of its frame
/// (measured on the phone); here each lit material reads up to `count`
/// lights from its own params, from `first`, one vec4 each: xyz the
/// position, with y + 1000 x the range (whole metres), and w the colour
/// times its luminous intensity and the camera's exposure, packed
/// R + 256 G + 65536 B (each 0..255 of 64; 0: off). The light is Bevy's
/// point light (pbr_lighting.wgsl): its distance attenuation and range
/// window, Burley diffuse, GGX with the correlated Smith visibility and
/// Schlick's Fresnel, for a light of no radius; only the multiscatter
/// energy compensation is left out.
macro_rules! lights_wgsl {
    () => {
        r#"
fn zp_lights(first: u32, count: u32, p: vec3<f32>, normal: vec3<f32>, v: vec3<f32>, base: vec3<f32>, perceptual: f32, metallic: f32, reflectance: f32) -> vec3<f32> {
    let n = normalize(normal);
    let pr = clamp(perceptual, 0.089, 1.0);
    let a = pr * pr;
    let a2 = a * a;
    let f0 = vec3<f32>(0.16 * reflectance * reflectance * (1.0 - metallic)) + base * metallic;
    let f90 = clamp(dot(f0, vec3<f32>(16.5)), 0.0, 1.0);
    let diffuse = base * (1.0 - metallic) * 0.31830988;
    let ndv = max(dot(n, v), 0.0001);
    var sum = vec3<f32>(0.0);
    for (var i = 0u; i < count; i = i + 1u) {
        let q = dad_param(first + i);
        let range = round(q.y * 0.001);
        let to = vec3<f32>(q.x, q.y - range * 1000.0, q.z) - p;
        let d2 = dot(to, to);
        if (q.w > 0.0 && d2 < range * range) {
            let k = d2 / (range * range);
            let window = clamp(1.0 - k * k, 0.0, 1.0);
            let att = window * window / max(d2, 0.0001);
            let l = to * inverseSqrt(max(d2, 1e-8));
            let ndl = clamp(dot(n, l), 0.0, 1.0);
            let h = normalize(l + v);
            let ndh = clamp(dot(n, h), 0.0, 1.0);
            let ldh = clamp(dot(l, h), 0.0, 1.0);
            let ah = ndh * a;
            let dk = a / (1.0 - ndh * ndh + ah * ah);
            let d = dk * dk * 0.31830988;
            let vis = 0.5 / (ndl * sqrt((ndv - a2 * ndv) * ndv + a2) + ndv * sqrt((ndl - a2 * ndl) * ndl + a2));
            let x = 1.0 - ldh;
            let x5 = x * x * x * x * x;
            let fr = f0 + (vec3<f32>(f90) - f0) * x5;
            let bf90 = 0.5 + 2.0 * a * ldh * ldh;
            let xl = 1.0 - ndl;
            let xv = 1.0 - ndv;
            let burley = (1.0 + (bf90 - 1.0) * xl * xl * xl * xl * xl) * (1.0 + (bf90 - 1.0) * xv * xv * xv * xv * xv);
            let b = floor(q.w / 65536.0);
            let g = floor((q.w - b * 65536.0) / 256.0);
            let r = q.w - b * 65536.0 - g * 256.0;
            let col = vec3<f32>(r, g, b) * (64.0 / 255.0);
            sum = sum + (diffuse * burley + d * vis * fr) * col * (att * ndl);
        }
    }
    return sum;
}
"#
    };
}

/// The night sky: a gradient up from the horizon, the town's warm glow on
/// it (stronger as the party grows), a moon with a halo through thin
/// cloud, the clouds lit from the moon's side, faint stars, and the
/// fireworks lighting the sky and the clouds round them.
/// Params: 0 zenith; 1 horizon, w: the town's glow; 2 towards the moon,
/// w: the disc's size (a cosine); 3 the moon's colour, w: its halo; 4 x
/// stars, y clouds, z the clouds' light; 5 below the horizon; 6..9
/// fireworks' directions (xyz), w: strength; 10..13 their colours.
pub const SKY: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let dir = normalize(f.world_position - dad_camera_position());
    let h = dir.y;
    let moon = dad_param(2u);
    let mc = dad_param(3u);
    let o = dad_param(4u);
    let hor = dad_param(1u);
    var c = mix(hor.rgb, dad_param(0u).rgb, pow(clamp(h, 0.0, 1.0), 0.45));
    // The town's warm glow low on the sky.
    c = c + vec3<f32>(1.0, 0.55, 0.28) * hor.w * exp(-max(h, 0.0) * 9.0) * 0.3;
    let md = max(dot(dir, normalize(moon.xyz)), 0.0);
    // Clouds: soft drifting streaks, lit on the moon's side.
    let cp = dir.xz / max(h + 0.12, 0.06);
    let n = dad_noise3(vec3<f32>(cp * vec2<f32>(0.45, 0.9) + vec2<f32>(dad_time() * 0.004, 0.0), 0.0)) * 0.62 + dad_noise3(vec3<f32>(cp * 1.7, 2.3)) * 0.38;
    let cloud = smoothstep(0.42, 0.75, n) * smoothstep(0.0, 0.25, h) * o.y;
    // Fireworks light the sky round them, and the clouds most.
    var fw = vec3<f32>(0.0);
    for (var i = 0u; i < 4u; i = i + 1u) {
        let g = dad_param(6u + i);
        if (g.w > 0.0) {
            let d = max(dot(dir, normalize(g.xyz)), 0.0);
            fw = fw + dad_param(10u + i).rgb * g.w * (pow(d, 14.0) * 0.12 + pow(d, 90.0) * 0.45);
        }
    }
    let lit = mix(hor.rgb * 1.3 + vec3<f32>(0.02, 0.02, 0.03), mc.rgb * 0.5, pow(md, 3.0)) * o.z;
    c = mix(c, lit + fw * 0.6, cloud * 0.85);
    c = c + fw * (1.0 - cloud * 0.5) * 0.15;
    // The moon's halo through the mist, and its disc (dimmed by cloud).
    c = c + mc.rgb * (pow(md, 30.0) * 0.25 + pow(md, 250.0) * 0.6) * mc.w;
    let disc = smoothstep(moon.w, moon.w + 0.00015, md);
    let face = 0.85 + 0.15 * dad_noise3(dir * 900.0);
    c = c + mc.rgb * disc * 2.2 * face * (1.0 - cloud * 0.7);
    // Stars, faint, where the cloud is thin.
    let g = floor(dir * 260.0);
    let tw = 0.6 + 0.4 * sin(dad_time() * 1.7 + dad_hash13(g * 1.3) * 30.0);
    let star = step(0.9975, dad_hash13(g)) * smoothstep(0.08, 0.4, h) * o.x * tw * (1.0 - cloud);
    c = c + vec3<f32>(star * 1.2);
    c = mix(c, dad_param(5u).rgb, smoothstep(0.0, -0.08, h));
    return vec4<f32>(c, 1.0);
}
"#;

/// The ground: wet cobbles in the square and the street, flagstone
/// pavements by the houses with a granite kerb, the park's grass and its
/// gravel paths, and (roof mode) a rooftop's tiles. Puddles mirror the
/// lights (the reflection view, or the sky's colours without it); the wet
/// stones mirror them faintly through their own bumps. Confetti lies on
/// the ground where the party is on.
/// Params: 0 the fireworks' flash (rgb); 1 x wet, y puddles, z 1 with the
/// reflection view, w 1 in roof mode; 2 how lit each spot is (square,
/// street, park, rooftop): its confetti; 3 the sky low, 4 the sky high
/// (the fallback reflection); 5 the stones' colour; 6 the grass; 7 x 1:
/// marigold petals instead of confetti.
/// Textures: 0 the reflection view, 1 the engine's noise.
pub const GROUND: &str = concat!(
    lights_wgsl!(),
    r#"
fn hash2(p: vec2<f32>) -> f32 {
    return dad_hash13(vec3<f32>(p, 7.0));
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p = f.world_position.xz;
    let mode = dad_param(1u);
    let nz = dad_tex1(p * 0.031);
    let nz2 = dad_tex1(p * 0.17 + vec2<f32>(0.37, 0.11));
    let ref_uv = vec2<f32>(f.screen_uv.x, 1.0 - f.screen_uv.y);
    // Regions (the town's layout, town.rs).
    let ax = abs(p.x);
    // Modes (1 w): 0 the town, 1 roof tiles, 2 checkered marble (the
    // ballroom), 3 sandstone slabs (the tomb), 4 the manor garden (striped
    // lawns, gravel walks and circles round the spots and the gazebo, the
    // lily pond: scenes.rs POND), 5 the plaza (the town with the square
    // paved in big rose stone slabs).
    let garden = mode.w > 3.5 && mode.w < 4.5;
    let plaza = mode.w > 4.5;
    let town = mode.w < 0.5 || plaza;
    let pq = (p - vec2<f32>(-9.6, -9.2)) / vec2<f32>(3.2, 2.3);
    let pond = garden && dot(pq, pq) < 1.0;
    let walk = garden && (ax < 1.7 || length(p - vec2<f32>(0.0, -3.0)) < 5.5 || length(p - vec2<f32>(0.0, -39.0)) < 5.0 || length(p - vec2<f32>(0.0, -75.0)) < 5.0 || length(p - vec2<f32>(0.0, -88.0)) < 7.0 || (p.y < -96.0 && ax < 6.0));
    let park = town && ax < 24.0 && p.y < -58.0 && p.y > -112.0;
    let bd = length(p - vec2<f32>(0.0, -88.0));
    let path = (ax < 1.9 && p.y > -80.0) || (bd > 6.4 && bd < 8.2) || (abs(p.y + 88.0) < 1.6 && bd > 8.0);
    let in_square = p.y > -18.0;
    let pave_d = select(5.3 - ax, select(min(14.8 - ax, select(99.0, p.y + 15.8, ax > 7.4)), 99.0, p.y > 12.0), in_square);
    let pavement = town && !park && pave_d < 0.0 && !(plaza && in_square);
    let kerb = town && !park && pave_d > 0.0 && pave_d < 0.22 && !(plaza && in_square);
    let interior = mode.w > 1.5 && mode.w < 3.5;
    var base = dad_param(5u).rgb;
    var nrm = vec3<f32>(0.0, 1.0, 0.0);
    var rough = 0.42;
    var gap = 0.0;
    var wetness = mode.x;
    if (mode.w > 1.5 && mode.w < 2.5) {
        // Checkered marble, polished, veined.
        let q = p / 1.0;
        let cell = floor(q);
        let l = fract(q) - vec2<f32>(0.5);
        gap = smoothstep(0.47, 0.5, max(abs(l.x), abs(l.y))) * 0.5;
        let dark = fract((cell.x + cell.y) * 0.5) > 0.25;
        let vein = smoothstep(0.42, 0.5, abs(nz2.x - 0.5) * 2.0 * 0.5 + 0.25) * 0.25;
        // (A gentle two-tone, cream and a warm dove grey: the floor never
        // louder than the dancers.)
        base = select(vec3<f32>(0.74, 0.7, 0.64), vec3<f32>(0.3, 0.25, 0.26), dark) * (0.92 + 0.12 * nz.x) + vec3<f32>(vein * 0.6);
        // A border inlaid round the dance floor, a metre in from the
        // walls: a gold line, a band of dark green marble, a gold line.
        // (scenes.rs BALL_W: the ballroom's walls; not across the salons'
        // arches.)
        let wd = 9.0 - ax;
        let inlay = abs(wd - 1.0);
        let by_salon = abs(p.y + 18.0) < 1.2 || abs(p.y + 54.0) < 1.2;
        if (inlay < 0.22 && p.y > -86.0 && !by_salon) {
            base = select(vec3<f32>(0.03, 0.12, 0.08) * (0.9 + 0.2 * nz.x), vec3<f32>(0.8, 0.58, 0.2), inlay > 0.16 && inlay < 0.21);
            gap = 0.0;
        }
        // Polished, but soft enough that the lights and the tall windows
        // don't streak bright across it.
        rough = 0.36;
        wetness = 0.0;
    } else if (mode.w > 2.5 && mode.w < 3.5) {
        // Great sandstone slabs, worn, sand in the joints.
        let q = p / vec2<f32>(1.6, 1.2);
        let row = floor(q.y);
        let qq = vec2<f32>(q.x + row * 0.37, q.y);
        let cell = floor(qq);
        let l = fract(qq) - vec2<f32>(0.5);
        gap = smoothstep(0.45, 0.5, max(abs(l.x), abs(l.y)));
        base = dad_param(5u).rgb * (0.78 + 0.35 * hash2(cell)) * (0.9 + 0.2 * nz.y);
        rough = 0.8;
        wetness = 0.0;
    } else if (mode.w > 0.5 && mode.w < 1.5) {
        // Roof tiles: big square tiles, a little uneven.
        let q = p / 0.6;
        let cell = floor(q);
        let l = fract(q) - vec2<f32>(0.5);
        let e = max(abs(l.x), abs(l.y));
        gap = smoothstep(0.43, 0.49, e);
        base = vec3<f32>(0.2, 0.19, 0.18) * (0.8 + 0.4 * hash2(cell));
        nrm = normalize(vec3<f32>((hash2(cell + 3.1) - 0.5) * 0.06, 1.0, (hash2(cell + 7.7) - 0.5) * 0.06));
    } else if (garden) {
        if (pond) {
            // Still dark water (the puddles' mirror, below).
            base = vec3<f32>(0.012, 0.018, 0.022);
            rough = 0.05;
        } else if (walk) {
            // Raked gravel: grey-beige stones, raked in soft lines along
            // the walk.
            let fine = dad_tex1(p * 1.7);
            let rake = 0.5 + 0.5 * sin(select(p.x, p.y, ax < 1.7) * 22.0);
            base = vec3<f32>(0.4, 0.38, 0.33) * (0.82 + 0.22 * fine.x + 0.06 * rake) * (0.92 + 0.16 * nz.x);
            rough = 0.92;
            wetness = mode.x * 0.2;
        } else {
            // A mown lawn, in stripes.
            let stripe = smoothstep(0.42, 0.58, abs(fract(p.x / 2.4) - 0.5) * 2.0);
            base = dad_param(6u).rgb * (0.78 + 0.3 * stripe) * (0.8 + 0.35 * nz.x) * (0.9 + 0.2 * nz2.y);
            rough = 0.9;
            wetness = mode.x * 0.15;
        }
    } else if (plaza && in_square) {
        // The plaza: big rose stone slabs laid on the diagonal, bands of
        // pale stone in a grid.
        let d = vec2<f32>(p.x + p.y, p.x - p.y) * 0.7071 / 1.25;
        let cell = floor(d);
        let l = fract(d) - vec2<f32>(0.5);
        gap = smoothstep(0.45, 0.5, max(abs(l.x), abs(l.y))) * 0.8;
        let band = max(1.0 - smoothstep(0.012, 0.022, abs(fract(p.x / 6.0) - 0.5)), 1.0 - smoothstep(0.012, 0.022, abs(fract(p.y / 6.0) - 0.5)));
        base = mix(dad_param(5u).rgb * (0.82 + 0.3 * hash2(cell)) * (0.92 + 0.16 * nz.y), vec3<f32>(0.7, 0.6, 0.52), band * 0.8);
        gap = gap * (1.0 - band);
        rough = 0.6;
    } else if (park && !path) {
        base = dad_param(6u).rgb * (0.7 + 0.5 * nz.x) * (0.85 + 0.3 * nz2.y);
        rough = 0.9;
        wetness = mode.x * 0.25;
    } else if (park) {
        base = vec3<f32>(0.32, 0.29, 0.24) * (0.75 + 0.5 * nz2.x);
        rough = 0.85;
        wetness = mode.x * 0.5;
    } else if (pavement) {
        // Flagstones in a running bond.
        let q = p * vec2<f32>(1.0, 1.0) / vec2<f32>(0.9, 0.6);
        let row = floor(q.y);
        let qq = vec2<f32>(q.x + row * 0.5, q.y);
        let cell = floor(qq);
        let l = fract(qq) - vec2<f32>(0.5);
        gap = smoothstep(0.44, 0.49, max(abs(l.x), abs(l.y)));
        base = vec3<f32>(0.34, 0.33, 0.31) * (0.8 + 0.35 * hash2(cell));
    } else if (kerb) {
        base = vec3<f32>(0.42, 0.42, 0.42);
        rough = 0.35;
    } else {
        // Cobbles: rounded setts in rows, each its own shade, mossy
        // joints between them.
        let q = p * vec2<f32>(4.6, 6.2);
        let row = floor(q.y);
        let qq = vec2<f32>(q.x + fract(row * 0.5) + hash2(vec2<f32>(row, 1.0)) * 0.3, q.y);
        let cell = floor(qq);
        let l = fract(qq) - vec2<f32>(0.5);
        let r = length(l * vec2<f32>(1.0, 1.15));
        let e = max(abs(l.x), abs(l.y) * 1.08);
        gap = smoothstep(0.36, 0.47, e * 0.7 + r * 0.32);
        let hs = hash2(cell);
        base = dad_param(5u).rgb * (0.65 + 0.55 * hs) * vec3<f32>(1.0, 0.97 + 0.06 * hash2(cell + 2.0), 0.95 + 0.1 * hs);
        // The stone's dome: tipped normals towards its edges.
        let tip = l * 2.0 * smoothstep(0.15, 0.48, e);
        nrm = normalize(vec3<f32>(tip.x * 0.55, 1.0, tip.y * 0.55));
        rough = 0.32 + 0.2 * hs;
    }
    // Joints: darker, wet, a little moss.
    let moss = vec3<f32>(0.05, 0.08, 0.03);
    base = mix(base, mix(vec3<f32>(0.04, 0.04, 0.035), moss, nz2.z), gap);
    nrm = normalize(mix(nrm, vec3<f32>(0.0, 1.0, 0.0), gap));
    // Puddles in the dips (never on the grass, nor indoors).
    let pud = max(smoothstep(0.56, 0.6, nz.y * 0.7 + nz2.w * 0.3 + mode.y * 0.25 - 0.25) * select(1.0, 0.0, (park && !path) || garden || interior), select(0.0, 1.0, pond));
    nrm = normalize(mix(nrm, vec3<f32>(0.0, 1.0, 0.0), pud));
    // Confetti scattered where the party is on.
    let spot_lit = select(select(select(dad_param(2u).x, dad_param(2u).y, p.y < -19.0), dad_param(2u).z, p.y < -58.0), dad_param(2u).w, mode.w > 0.5 && mode.w < 1.5);
    let cc = floor(p * 9.0);
    let ch = hash2(cc);
    let cl = fract(p * 9.0) - vec2<f32>(0.5) - (vec2<f32>(hash2(cc + 5.0), hash2(cc + 9.0)) - vec2<f32>(0.5)) * 0.5;
    let piece = (1.0 - smoothstep(0.08, 0.13, max(abs(cl.x), abs(cl.y * 0.6)))) * step(1.0 - spot_lit * 0.09, ch) * (1.0 - pud);
    var palette = array<vec3<f32>, 5>(vec3<f32>(0.9, 0.15, 0.2), vec3<f32>(1.0, 0.75, 0.1), vec3<f32>(0.15, 0.5, 1.0), vec3<f32>(0.2, 0.8, 0.35), vec3<f32>(0.85, 0.3, 0.9));
    var petals = array<vec3<f32>, 5>(vec3<f32>(1.0, 0.42, 0.02), vec3<f32>(1.0, 0.55, 0.05), vec3<f32>(1.0, 0.75, 0.1), vec3<f32>(0.85, 0.05, 0.45), vec3<f32>(0.95, 0.35, 0.02));
    var pc = palette[u32(fract(ch * 31.0) * 4.99)];
    let scatter = dad_param(7u).x;
    if (scatter > 0.5 && scatter < 1.5) {
        pc = petals[u32(fract(ch * 31.0) * 4.99)];
    } else if (scatter > 1.5 && scatter < 2.5) {
        pc = mix(vec3<f32>(0.85, 0.78, 0.6), vec3<f32>(1.0, 0.75, 0.2), step(0.6, fract(ch * 17.0)));
    } else if (scatter > 2.5 && scatter < 3.5) {
        pc = mix(vec3<f32>(0.45, 0.1, 0.6), vec3<f32>(1.0, 0.45, 0.05), step(0.5, fract(ch * 17.0)));
    } else if (scatter > 3.5) {
        pc = mix(vec3<f32>(0.7, 0.85, 1.0), vec3<f32>(0.95, 0.95, 1.0), fract(ch * 17.0));
    }
    base = mix(base, pc, piece);
    // Wet: darker, and glossier.
    let wet = clamp(wetness * (0.55 + 0.45 * gap) + pud, 0.0, 1.0);
    base = base * (1.0 - 0.45 * wet);
    var s = dad_surface(f);
    s.base_color = vec4<f32>(base, 1.0);
    s.roughness = mix(rough, mix(0.24, 0.1, pud), wet * (1.0 - piece));
    // (The marble: a low specular, so no light blazes across it.)
    s.reflectance = select(0.5, 0.18, mode.w > 1.5 && mode.w < 2.5);
    s.normal = nrm;
    var c = dad_lit(s, f).rgb + zp_lights(8u, 8u, f.world_position, s.normal, f.view_dir, s.base_color.rgb, s.roughness, s.metallic, s.reflectance);
    c = c + base * dad_param(0u).rgb;
    // The reflection: the view's mirror image (or the sky), through the
    // surface's bumps, by Fresnel, strongest in the puddles.
    let ndv = clamp(dot(nrm, f.view_dir), 0.0, 1.0);
    let fres = 0.03 + 0.97 * pow(1.0 - ndv, 5.0);
    let off = nrm.xz * vec2<f32>(0.5, 0.9) * (1.0 - pud * 0.85);
    let mirror = dad_tex0(clamp(ref_uv + off * 0.06, vec2<f32>(0.001), vec2<f32>(0.999))).rgb;
    let rdir = reflect(-f.view_dir, nrm);
    let skyc = mix(dad_param(3u).rgb, dad_param(4u).rgb, clamp(rdir.y, 0.0, 1.0));
    let refl = mix(skyc, mirror, mode.z);
    var amount = (pud * 0.85 + wet * 0.3 * (1.0 - pud)) * (1.0 - piece);
    var shown = refl;
    if (mode.w > 1.5 && mode.w < 2.5) {
        // The marble: a faint polished sheen of the room, its brightest
        // parts (the windows, the candles) held down.
        amount = 0.14 * (1.0 - piece);
        shown = min(refl, vec3<f32>(0.35));
    }
    c = c + shown * fres * amount * 1.6 + shown * amount * 0.08;
    // The garden's gravel stays a neutral grey-beige under the party's
    // coloured lights (its brightness kept, most of their tint taken out).
    if (garden && walk && !pond) {
        let lum = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
        c = mix(c, lum * vec3<f32>(1.04, 1.0, 0.9), 0.65 * (1.0 - piece));
    }
    return vec4<f32>(c, 1.0);
}
"#
);

/// The houses' walls: plaster (stained and damp at the foot) or brick in
/// a running bond, string courses between the floors, windows in frames
/// with sills and some with shutters (lit warm behind curtains, more of
/// them as the party wakes; dark ones mirror the sky), shop fronts on the
/// ground floor, and the bakery's big glowing window under its sign band.
/// The plaza (param 4 w 1): painted adobe instead, lumpy and soft, a
/// darker painted band along the foot (the zócalo) and a trim band under
/// the parapet, small deep-set windows well apart (the wall's thickness
/// in shade along the top and one side), a painted trim round each, and
/// in each either wooden shutters (closed; a crack of light when lit) or
/// an iron grille (a reja) over the glass; wooden double doors on the
/// ground floor now and then.
/// Params: 0 how lit each street spot's windows are (square, street,
/// park), w: the rest of town; 1 the window light, w: its strength; 2 the
/// dark glass, w: the shutters' share; 3 the fireworks' flash (rgb); 4 the
/// sky (what dark glass shows), w: 1 the plaza's adobe.
pub const FACADE: &str = concat!(
    lights_wgsl!(),
    r#"
fn h2(a: vec2<f32>, s: f32) -> f32 {
    return dad_hash13(vec3<f32>(a, s));
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let u = f.uv.x;
    let v = f.uv.y;
    let seed = f.uv1.x * 97.0;
    let wall_h = f.uv1.y;
    let style = f.color.a;
    let wp = f.world_position;
    let brick = style > 0.7 && style < 0.8;
    let shops = style > 0.4 && style < 0.6;
    let bakery = style < 0.3;
    // Which street spot this house belongs to (town.rs spot_of).
    let lit_p = dad_param(0u);
    var lit = lit_p.w;
    if (wp.z > -19.0 && wp.z < 32.0) { lit = lit_p.x; } else if (wp.z > -56.0 && wp.z <= -19.0) { lit = lit_p.y; } else if (wp.z <= -56.0 && wp.z > -125.0) { lit = lit_p.z; }
    let nz = dad_noise3(vec3<f32>(u * 0.7, v * 0.5, seed));
    let adobe = dad_param(4u).w > 0.5;
    var col = f.color.rgb;
    if (adobe) {
        // Painted adobe: soft lumps and a little wear, no rain streaks.
        let lump = dad_noise3(vec3<f32>(u * 2.3, v * 2.3, seed + 5.0));
        col = col * (0.86 + 0.18 * nz + 0.1 * lump);
    } else if (brick) {
        let row = floor(v / 0.075);
        let bu = (u + row * 0.11) / 0.24;
        let cell = vec2<f32>(floor(bu), row);
        let mortar = 1.0 - (smoothstep(0.0, 0.08, fract(bu)) * smoothstep(0.0, 0.18, fract(v / 0.075)));
        col = col * (0.75 + 0.45 * h2(cell, seed)) ;
        col = mix(col, vec3<f32>(0.32, 0.3, 0.27), mortar * 0.8);
    } else {
        col = col * (0.82 + 0.3 * nz);
        // Rain streaks down from the cornice.
        let streak = dad_noise3(vec3<f32>(u * 3.0, 0.0, seed)) * smoothstep(wall_h - 3.0, wall_h, v);
        col = col * (1.0 - 0.25 * streak);
    }
    // Damp at the foot of the wall.
    col = col * (1.0 - select(0.35, 0.12, adobe) * (1.0 - smoothstep(0.2, 0.9, v + nz * 0.3)));
    // String courses between the floors.
    let fl = select(floor((v - 3.6) / 3.1) + 1.0, 0.0, v < 3.6);
    let fy = select(v - 3.6 - (fl - 1.0) * 3.1, v, v < 3.6);
    let course = (1.0 - smoothstep(0.0, 0.05, abs(fy - 0.0))) * step(0.5, fl) * select(1.0, 0.0, adobe);
    col = mix(col, f.color.rgb * 1.15 + vec3<f32>(0.05), course * 0.7);
    var emit = vec3<f32>(0.0);
    var rough = 0.85;
    var metal = 0.0;
    if (adobe) {
        // The house's trim colour: cream most, else cobalt or terracotta.
        var trims = array<vec3<f32>, 4>(vec3<f32>(0.9, 0.86, 0.76), vec3<f32>(0.1, 0.18, 0.5), vec3<f32>(0.9, 0.86, 0.76), vec3<f32>(0.55, 0.17, 0.08));
        let trim = trims[u32(h2(vec2<f32>(seed, 1.0), 3.0) * 3.99)];
        // The zócalo along the foot (a darker shade of the wall, a trim
        // line on top), and a trim band under the parapet.
        if (v < 0.85) {
            col = f.color.rgb * (0.5 + 0.08 * nz);
        } else if (v < 0.92) {
            col = trim;
        }
        if (v > wall_h - 0.55 && v < wall_h - 0.38) {
            col = trim * (0.92 + 0.08 * nz);
        }
        // Small windows, well apart, deep in the thick walls.
        let spacing = 3.3;
        let cu = floor(u / spacing);
        let lu = u - cu * spacing;
        let cell = vec2<f32>(cu, fl);
        let hs = h2(cell, seed);
        let door = fl < 1.0 && hs > 0.72;
        var wx = 1.25;
        var ww = 0.8;
        // (Upstairs, clear above the portales' roof.)
        var wy = select(1.0, 1.55, fl >= 1.0);
        var wh = select(1.15, 1.05, fl >= 1.0);
        if (door) {
            wx = 1.1; ww = 1.1; wy = 0.0; wh = 2.35;
        }
        // (The whole window on the wall, clear of the parapet's band.)
        let top = select(wy + wh, 3.6 + (fl - 1.0) * 3.1 + wy + wh, fl >= 1.0);
        let ok = u > 1.0 && top < wall_h - 0.7;
        let lx = (lu - wx) / ww;
        let ly = (fy - wy) / wh;
        let tx = 0.2 / ww;
        let ty = 0.2 / wh;
        let in_open = ok && lx > 0.0 && lx < 1.0 && ly > 0.0 && ly < 1.0;
        let in_trim = ok && !in_open && lx > -tx && lx < 1.0 + tx && ly > select(-ty, 0.0, door) && ly < 1.0 + ty;
        let ledge = ok && !door && ly <= 0.0 && ly > -ty * 1.5 && lx > -tx * 1.7 && lx < 1.0 + tx * 1.7;
        // Each window's own painted colours, vivid against the wall: the
        // frame one (never close to the wall's), the shutters or door
        // another.
        var paints = array<vec3<f32>, 5>(vec3<f32>(0.06, 0.22, 0.72), vec3<f32>(0.03, 0.55, 0.52), vec3<f32>(0.88, 0.2, 0.5), vec3<f32>(0.12, 0.55, 0.18), vec3<f32>(0.98, 0.72, 0.08));
        var pi = u32(h2(cell, seed + 11.0) * 4.99);
        if (distance(paints[pi], f.color.rgb) < 0.4) {
            pi = (pi + 2u) % 5u;
        }
        let frame_c = paints[pi];
        let wood = paints[(pi + 1u + u32(h2(cell, seed + 4.0) * 2.99)) % 5u];
        if (in_trim) {
            col = frame_c * (0.92 + 0.08 * nz);
            rough = 0.6;
            // A cream outline round the frame, for contrast at a distance.
            let ox = min(lx + tx, 1.0 + tx - lx) * ww;
            let oy = select(min(ly + ty, 1.0 + ty - ly), 1.0 + ty - ly, door) * wh;
            if (min(ox, oy) < 0.035) {
                col = vec3<f32>(0.95, 0.92, 0.84);
            }
        }
        if (ledge) {
            col = frame_c * 0.75;
            rough = 0.6;
        }
        if (in_open) {
            let mx = lx * ww;
            let my = ly * wh;
            // The reveal: the wall's thickness, in shade along the top and
            // the left side.
            let rev_top = my > wh - 0.17;
            let rev_side = mx < 0.14;
            let ix = (mx - 0.14) / (ww - 0.14);
            let iy = my / (wh - 0.17);
            let on = h2(cell, seed + 1.0) < lit;
            let strength = dad_param(1u).w * (0.7 + 0.6 * h2(cell, seed + 7.0));
            if (rev_top || rev_side) {
                col = f.color.rgb * select(0.5, 0.3, rev_top);
                rough = 0.9;
            } else if (door || hs < select(0.4, 0.5, fl >= 1.0)) {
                // Wooden leaves: planks, the seam between two leaves, two
                // battens; lit, the shutters stand ajar on a warm crack.
                let plank = 0.86 + 0.14 * h2(vec2<f32>(floor(ix * (ww - 0.14) / 0.11), cu), seed + 2.0);
                let line = smoothstep(0.82, 0.95, abs(fract(ix * (ww - 0.14) / 0.11) - 0.5) * 2.0);
                let batten = select(0.0, 1.0, abs(iy - 0.18) < 0.05 || abs(iy - 0.82) < 0.05);
                col = wood * plank * (1.0 - 0.35 * line) * (1.0 + 0.15 * batten);
                rough = 0.75;
                let crack = abs(ix - 0.5);
                if (!door && on && crack < 0.06) {
                    col = vec3<f32>(0.02);
                    emit = dad_param(1u).rgb * strength * (0.6 + 0.4 * iy);
                } else if (crack < 0.012) {
                    col = col * 0.35;
                }
                if (door) {
                    // Iron studs in rows.
                    let st = vec2<f32>(fract(ix * 4.0) - 0.5, fract(iy * 6.0) - 0.5);
                    if (length(st * vec2<f32>(1.0, 1.4)) < 0.09) {
                        col = vec3<f32>(0.05, 0.045, 0.04);
                        rough = 0.4;
                    }
                }
            } else {
                // Glass behind an iron grille.
                if (on) {
                    let curtain = smoothstep(0.2, 0.08, ix) + smoothstep(0.8, 0.92, ix);
                    col = vec3<f32>(0.02);
                    emit = dad_param(1u).rgb * (0.5 + 0.5 * iy) * mix(1.0, 0.4, curtain) * strength;
                    rough = 0.2;
                } else {
                    // Lace curtains behind the glass (not a dark hole).
                    let lace = 0.5 + 0.5 * sin(ix * 60.0) * sin(iy * 70.0);
                    col = vec3<f32>(0.86, 0.83, 0.76) * (0.78 + 0.22 * lace) * (0.75 + 0.25 * iy);
                    rough = 0.8;
                }
                let bx = abs(fract(ix * (ww - 0.14) / 0.13) - 0.5) * 0.13;
                let bar = bx < 0.012 || abs(iy - 0.1) < 0.02 || abs(iy - 0.9) < 0.02 || abs(iy - 0.5) < 0.012;
                if (bar) {
                    col = vec3<f32>(0.04, 0.035, 0.035);
                    emit = vec3<f32>(0.0);
                    rough = 0.45;
                    metal = 0.0;
                }
            }
        }
        // A pot of geraniums on most windows' sills, and papel picado
        // strung above some (metres from the window's middle and foot).
        let cxm = lu - (wx + 0.5 * ww);
        let ym = fy - wy;
        if (ok && !door && h2(cell, seed + 13.0) > 0.3) {
            let pot = ym > 0.0 && ym < 0.24 && abs(cxm) < 0.1 + 0.04 * ym / 0.24;
            let bush = length(vec2<f32>(cxm, (ym - 0.34) * 1.3)) < 0.19;
            if (bush) {
                let b = floor(vec2<f32>(cxm, ym) * 18.0);
                let bloom = h2(b, seed + 17.0) > 0.55;
                let leaf = vec3<f32>(0.08, 0.38, 0.1) * (0.75 + 0.45 * h2(b, seed + 19.0));
                let flower = select(vec3<f32>(0.95, 0.08, 0.22), vec3<f32>(0.98, 0.45, 0.68), h2(b, seed + 23.0) > 0.5);
                col = select(leaf, flower, bloom);
                emit = vec3<f32>(0.0);
                rough = 0.8;
                metal = 0.0;
            }
            if (pot) {
                col = select(vec3<f32>(0.62, 0.25, 0.12), vec3<f32>(0.78, 0.36, 0.18), ym > 0.19);
                emit = vec3<f32>(0.0);
                rough = 0.8;
                metal = 0.0;
            }
        }
        let above = fy - (wy + wh) - 0.2;
        if (ok && h2(cell, seed + 29.0) > 0.45 && above > 0.06 && above < 0.4 && abs(cxm) < 0.5 * ww + 0.3) {
            let q = (cxm + 2.0) / 0.22;
            let fx = fract(q);
            if (above > 0.36) {
                // The string.
                col = vec3<f32>(0.25, 0.22, 0.2);
            } else if (fx > 0.1 && fx < 0.9 && above > 0.1 + 0.035 * abs(sin(fx * 9.42))) {
                col = paints[u32(floor(q)) % 5u] * 1.05;
                rough = 0.9;
            }
        }
    } else {
    // Windows.
    let spacing = 2.5;
    let cu = floor(u / spacing);
    let lu = u - cu * spacing;
    let cell = vec2<f32>(cu, fl);
    let hs = h2(cell, seed);
    let upper = fl >= 1.0 && v < wall_h - 0.6 && u > 0.9;
    let ground_shop = fl < 1.0 && (shops || bakery) && u > 0.6;
    var wx = 0.0;
    var wy = 0.0;
    var ww = 0.0;
    var wh = 0.0;
    if (upper) {
        wx = 0.65; ww = 1.2; wy = 0.85; wh = 1.65;
    } else if (ground_shop) {
        wx = 0.25; ww = 2.0; wy = 0.55; wh = 2.35;
    } else if (fl < 1.0 && u > 0.9) {
        // A plain ground floor: a door now and then, else a window.
        if (hs > 0.75) { wx = 0.85; ww = 1.0; wy = 0.0; wh = 2.3; } else { wx = 0.65; ww = 1.2; wy = 1.0; wh = 1.5; }
    }
    let lx = (lu - wx) / max(ww, 0.01);
    let ly = (fy - wy) / max(wh, 0.01);
    let in_w = ww > 0.0 && lx > 0.0 && lx < 1.0 && ly > 0.0 && ly < 1.0;
    let fw = 0.07 / max(ww, 0.01);
    let fh = 0.07 / max(wh, 0.01);
    let frame = in_w && (lx < fw || lx > 1.0 - fw || ly < fh || ly > 1.0 - fh || abs(lx - 0.5) < fw * 0.5 || (abs(ly - 0.62) < fh * 0.5 && !ground_shop));
    // A sill below, shutters each side of some.
    let sill = ww > 0.0 && upper && lx > -0.08 && lx < 1.08 && ly < 0.0 && ly > -0.09;
    let shutter = upper && hs < dad_param(2u).w && ((lx > -0.48 && lx < -0.02) || (lx > 1.02 && lx < 1.48)) && ly > 0.0 && ly < 1.0;
    if (shutter) {
        let sc = select(vec3<f32>(0.12, 0.25, 0.2), vec3<f32>(0.15, 0.2, 0.32), h2(cell, seed + 3.0) > 0.5);
        col = sc * (0.8 + 0.2 * step(0.5, fract(ly * 9.0)));
        rough = 0.6;
    }
    if (sill) {
        col = vec3<f32>(0.55, 0.53, 0.5);
    }
    if (in_w) {
        // The recess's shadow along the top and one side.
        let recess = smoothstep(0.0, 0.12, ly) * smoothstep(0.0, 0.08, lx);
        let on = h2(cell, seed + 1.0) < select(lit, max(lit, 0.6), bakery && fl < 1.0) || (bakery && fl < 1.0);
        if (frame) {
            col = vec3<f32>(0.75, 0.73, 0.68) * select(1.0, 0.45, ground_shop);
            rough = 0.5;
        } else if (on) {
            // Warm light behind curtains: brighter at the top, the curtains
            // drawn back to each side, some cooler (a lamp, a television).
            let warm = select(dad_param(1u).rgb, vec3<f32>(0.6, 0.75, 1.0), h2(cell, seed + 5.0) > 0.88);
            let curtain = smoothstep(0.18, 0.08, lx) + smoothstep(0.82, 0.92, lx);
            var glow = warm * (0.5 + 0.5 * ly) * mix(1.0, 0.35, curtain);
            if (bakery && fl < 1.0) {
                // Shelves of bread in the bakery's window.
                let shelf = step(0.5, fract(ly * 4.0)) * step(0.2, fract(lx * 7.0 + floor(ly * 4.0) * 0.5));
                glow = mix(glow * 1.3, vec3<f32>(0.9, 0.55, 0.22), shelf * 0.6);
            }
            let strength = dad_param(1u).w * select(1.0, 1.5, ground_shop) * (0.7 + 0.6 * h2(cell, seed + 7.0));
            col = vec3<f32>(0.02);
            emit = glow * strength * mix(0.55, 1.0, recess);
            rough = 0.2;
        } else {
            // Dark glass mirroring the sky a little.
            col = dad_param(2u).rgb;
            emit = dad_param(4u).rgb * (0.25 + 0.3 * (1.0 - ly)) * recess;
            rough = 0.08;
            metal = 0.2;
        }
    }
    }
    if (bakery && !adobe && fl < 1.0 && fy > 3.0 && fy < 3.5) {
        // The bakery's sign band: dark wood with a gold line.
        col = vec3<f32>(0.12, 0.06, 0.03);
        let line = 1.0 - smoothstep(0.0, 0.03, abs(fy - 3.25));
        col = mix(col, vec3<f32>(0.9, 0.65, 0.25), line);
        emit = vec3<f32>(0.9, 0.6, 0.25) * line * 0.6 * lit_p.y;
    }
    // Gables and attics (above the walls): no windows, a little darker.
    if (v > wall_h) {
        col = f.color.rgb * (0.7 + 0.2 * nz);
        emit = vec3<f32>(0.0);
    }
    var s = dad_surface(f);
    s.base_color = vec4<f32>(col, 1.0);
    s.roughness = rough;
    s.metallic = metal;
    s.emissive = emit;
    var c = dad_lit(s, f).rgb + zp_lights(8u, 8u, f.world_position, s.normal, f.view_dir, s.base_color.rgb, s.roughness, s.metallic, s.reflectance);
    c = c + col * dad_param(3u).rgb;
    return vec4<f32>(c, 1.0);
}
"#
);

/// The interiors' walls and ceilings (scenes.rs `hall`): uv metres along
/// and up a wall (the ceiling: x and z); uv1.x 1 on the ceiling.
/// - The tomb (param 0 x 1): sandstone blocks in courses, a dark red
///   dado, a painted frieze of glyph-like signs in registers between
///   bands of colour (suns, eyes, water, birds, reeds, zigzags: made-up
///   signs, no real writing), a deep blue ceiling of gold stars.
/// - The ballroom (2): dark wood panelling below, damask above (burgundy
///   with a gold lattice), a gilded cornice, a coffered cream-and-gold
///   ceiling.
/// Params: 0 x the place, y the ceiling's height; 1 the fireworks' flash
/// (unused, kept dark), w the candles' warmth.
pub const WALLS: &str = concat!(
    lights_wgsl!(),
    r#"
fn h2(a: vec2<f32>) -> f32 {
    return dad_hash13(vec3<f32>(a, 11.0));
}

fn glyph(l: vec2<f32>, k: f32) -> f32 {
    // A made-up sign in a cell (l: -0.5..0.5): how much ink here.
    var ink = 0.0;
    if (k < 0.17) {
        // A sun: a ring and its dot.
        let r = length(l);
        ink = (1.0 - smoothstep(0.02, 0.05, abs(r - 0.28))) + (1.0 - smoothstep(0.06, 0.09, r));
    } else if (k < 0.34) {
        // An eye.
        let e = length(l * vec2<f32>(1.0, 2.4));
        ink = (1.0 - smoothstep(0.02, 0.05, abs(e - 0.34))) + (1.0 - smoothstep(0.07, 0.1, length(l)));
    } else if (k < 0.5) {
        // Water: three wavy lines.
        let w = abs(fract(l.y * 3.0 + 0.5 + 0.08 * sin(l.x * 22.0)) - 0.5);
        ink = (1.0 - smoothstep(0.06, 0.12, w)) * step(abs(l.x), 0.38) * step(abs(l.y), 0.4);
    } else if (k < 0.67) {
        // A bird: a body, a head, a tail.
        let b = length((l - vec2<f32>(0.0, -0.05)) * vec2<f32>(1.6, 2.6));
        let hd = length(l - vec2<f32>(0.18, 0.12));
        ink = (1.0 - smoothstep(0.3, 0.34, b)) + (1.0 - smoothstep(0.08, 0.1, hd)) + step(l.x, -0.2) * step(abs(l.y + 0.12), 0.06) * step(-0.4, l.x);
    } else if (k < 0.84) {
        // A reed: a tall leaf.
        ink = 1.0 - smoothstep(0.03, 0.06, abs(l.x - 0.12 * (l.y + 0.4) * (l.y + 0.4)) - 0.08 * (0.45 - abs(l.y)));
        ink = ink * step(abs(l.y), 0.42);
    } else {
        // A zigzag.
        let z = abs(fract(l.x * 2.5) - 0.5) * 0.5 - 0.06;
        ink = (1.0 - smoothstep(0.03, 0.06, abs(l.y - z))) * step(abs(l.x), 0.4);
    }
    return clamp(ink, 0.0, 1.0);
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let place = dad_param(0u);
    let u = f.uv.x;
    let v = f.uv.y;
    let ceiling = f.uv1.x > 0.5;
    let nz = dad_noise3(vec3<f32>(f.uv * 1.7, 3.0));
    var col = vec3<f32>(0.5);
    var rough = 0.85;
    var metal = 0.0;
    if (place.x < 1.5) {
        if (ceiling) {
            // Gold stars on deep blue.
            col = vec3<f32>(0.03, 0.06, 0.22) * (0.85 + 0.3 * nz);
            let q = f.uv / 1.1;
            let cell = floor(q);
            let l = fract(q) - vec2<f32>(0.5) - (vec2<f32>(h2(cell), h2(cell + 3.0)) - vec2<f32>(0.5)) * 0.4;
            let a = atan2(l.y, l.x);
            let r = length(l);
            let star = 1.0 - smoothstep(0.0, 0.02, r - (0.07 + 0.06 * pow(abs(cos(a * 2.5)), 3.0)));
            col = mix(col, vec3<f32>(0.95, 0.75, 0.3), star);
            metal = star * 0.8;
        } else {
            // Sandstone in courses.
            let row = floor(v / 0.55);
            let bu = (u + row * 0.6) / 1.2;
            let cell = vec2<f32>(floor(bu), row);
            col = vec3<f32>(0.74, 0.6, 0.42) * (0.82 + 0.3 * h2(cell)) * (0.9 + 0.2 * nz);
            let mortar = 1.0 - smoothstep(0.0, 0.03, fract(bu)) * smoothstep(0.0, 0.05, fract(v / 0.55));
            col = mix(col, col * 0.6, mortar);
            // The dado.
            if (v < 0.9) {
                col = vec3<f32>(0.42, 0.1, 0.06) * (0.85 + 0.2 * nz);
            }
            // The frieze: bands, then registers of signs.
            let top = place.y - 1.2;
            if (v > top - 3.0 && v < top) {
                let fv = v - (top - 3.0);
                col = vec3<f32>(0.88, 0.8, 0.62) * (0.9 + 0.15 * nz);
                let band = fv < 0.25 || fv > 2.75 || (fv > 1.4 && fv < 1.6);
                if (band) {
                    let b = floor(u / 0.3);
                    let k = fract(b / 3.0);
                    col = select(select(vec3<f32>(0.1, 0.25, 0.6), vec3<f32>(0.62, 0.15, 0.08), k > 0.3), vec3<f32>(0.85, 0.65, 0.2), k > 0.6);
                } else {
                    let rv = select(fv - 0.25, fv - 1.6, fv > 1.4) / 1.15;
                    let cu = floor(u / 0.6);
                    let l = vec2<f32>(fract(u / 0.6) - 0.5, rv - 0.5);
                    let k = h2(vec2<f32>(cu, floor(fv / 1.4)));
                    let ink = glyph(l * 1.1, k);
                    let paint = select(select(vec3<f32>(0.08, 0.2, 0.5), vec3<f32>(0.55, 0.12, 0.06), k > 0.5), vec3<f32>(0.08, 0.32, 0.22), k > 0.8);
                    col = mix(col, paint, ink);
                }
            }
        }
    } else {
        if (ceiling) {
            // Coffers: cream panels in gold-edged squares.
            let q = f.uv / 2.0;
            let l = fract(q) - vec2<f32>(0.5);
            let e = max(abs(l.x), abs(l.y));
            col = vec3<f32>(0.85, 0.8, 0.7) * (0.9 + 0.1 * nz);
            let edge = smoothstep(0.38, 0.42, e) * (1.0 - smoothstep(0.46, 0.5, e));
            col = mix(col * 0.75, vec3<f32>(0.9, 0.7, 0.3), edge);
            metal = edge * 0.7;
            rough = 0.5;
        } else if (v < 2.55) {
            // The wainscot: mahogany in raised panels 1.6 m wide, a dark
            // skirting, a gilded chair rail along the top.
            let pu = fract(u / 1.6);
            let pv = (v - 0.25) / 1.95;
            let wood = vec3<f32>(0.2, 0.08, 0.04) * (0.85 + 0.25 * dad_noise3(vec3<f32>(u * 5.0, v * 0.5, 1.0)));
            col = wood;
            if (v < 0.25) {
                col = wood * 0.55;
            } else if (v > 2.4) {
                col = vec3<f32>(0.9, 0.68, 0.28);
                metal = 0.6;
            } else {
                // The raised field, its bevel lit along the top and left.
                let fx = min(pu - 0.1, 0.9 - pu);
                let fy = min(pv - 0.1, 0.9 - pv);
                let field = min(fx, fy);
                if (field > 0.0) {
                    let bevel = 1.0 - smoothstep(0.0, 0.04, field);
                    let lit = select(0.7, 1.35, pu < 0.5 || pv > 0.5);
                    col = wood * mix(1.18, lit, bevel);
                    // A thin gilded bead round each field.
                    col = mix(col, vec3<f32>(0.85, 0.62, 0.25), (1.0 - smoothstep(0.0, 0.008, abs(field - 0.003))) * 0.8);
                } else {
                    col = wood * 0.9;
                }
            }
            rough = 0.4;
        } else if (v > place.y - 1.0) {
            // The cornice: gilded mouldings.
            let k = fract((v - (place.y - 1.0)) * 3.0);
            col = mix(vec3<f32>(0.85, 0.8, 0.7), vec3<f32>(0.9, 0.68, 0.28), step(0.5, k));
            metal = 0.5 * step(0.5, k);
            rough = 0.4;
        } else {
            // Silk damask in deep wine: soft medallions and leaf points a
            // shade lighter, with a satin sheen (no lines in a grid), in
            // tall gilded panels (boiserie) 4 m wide.
            let q = vec2<f32>(u / 1.2, v / 1.7);
            let row = floor(q.y);
            let c = vec2<f32>(fract(q.x + 0.5 * (row % 2.0)) - 0.5, fract(q.y) - 0.5);
            let a = atan2(c.y, c.x);
            let r = length(c * vec2<f32>(1.0, 0.72));
            let med = 1.0 - smoothstep(0.19, 0.22, r - 0.05 * cos(a * 6.0));
            let core = 1.0 - smoothstep(0.06, 0.08, r);
            let leaf = 1.0 - smoothstep(0.05, 0.07, length((abs(c) - vec2<f32>(0.42, 0.0)) * vec2<f32>(1.0, 0.45)));
            let motif = max(med * (1.0 - core * 0.6), leaf);
            col = mix(vec3<f32>(0.26, 0.025, 0.06), vec3<f32>(0.46, 0.08, 0.13), motif) * (0.92 + 0.12 * nz);
            rough = mix(0.65, 0.35, motif);
            // The boiserie frames.
            let bu = fract(u / 4.0) * 4.0;
            let top = place.y - 1.6;
            let inside = bu > 0.35 && bu < 3.65 && v > 3.0 && v < top;
            let edge = min(min(bu - 0.35, 3.65 - bu), min(v - 3.0, top - v));
            let frame = inside && edge < 0.07;
            if (frame) {
                col = vec3<f32>(0.9, 0.68, 0.28);
                metal = 0.6;
                rough = 0.35;
            } else if (!inside) {
                col = col * 0.82;
            }
        }
    }
    var s = dad_surface(f);
    s.base_color = vec4<f32>(col, 1.0);
    s.roughness = rough;
    s.metallic = metal;
    var c = dad_lit(s, f).rgb + zp_lights(8u, 8u, f.world_position, s.normal, f.view_dir, s.base_color.rgb, s.roughness, s.metallic, s.reflectance);
    c = c + col * dad_param(1u).rgb;
    return vec4<f32>(c, 1.0);
}
"#
);

/// Props, by class (art.rs): stone, painted iron, lamp glass (glowing),
/// wood, striped cloth (the awning) or party-coloured cloth (bunting:
/// its vertex colour), white paint, brass, slate, leaves, copper, still
/// water. Leaves and bunting sway by their wind weight (uv1.y).
/// Params: 0 the lamps' glass colour, w: its glow; 1 the fireworks' flash
/// (rgb); 2 the awning's stripe colours (x, y: a mix of red and cream,
/// unused), w: the wind's sway (m); 3 the sky (what water mirrors).
pub const PROPS: &str = concat!(
    lights_wgsl!(),
    r#"
fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let w = v.uv1.y;
    if (w > 0.0) {
        let t = dad_time() * 1.3 + dot(o.world_position.xz, vec2<f32>(0.37, 0.71));
        let gust = 0.7 + 0.3 * sin(dad_time() * 0.4 + o.world_position.x * 0.05);
        o.world_position = o.world_position + vec3<f32>(sin(t), 0.0, cos(t * 0.8)) * dad_param(2u).w * w * w * gust;
    }
    return o;
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    var s = dad_surface(f);
    let a = f.color.a;
    var col = f.color.rgb;
    var emit = vec3<f32>(0.0);
    s.roughness = 0.7;
    let nz = dad_noise3(f.world_position * 2.1);
    if (a > 0.95) {
        col = col * (0.8 + 0.35 * nz);
        s.roughness = 0.75;
    } else if (a > 0.85) {
        s.roughness = 0.35;
        s.metallic = 0.6;
    } else if (a > 0.75) {
        let g = dad_param(0u);
        col = vec3<f32>(0.05);
        emit = f.color.rgb * g.rgb * g.w * (0.75 + 0.25 * f.uv.y);
        s.roughness = 0.1;
    } else if (a > 0.65) {
        col = col * (0.75 + 0.4 * dad_noise3(f.world_position * vec3<f32>(9.0, 1.0, 9.0)));
        s.roughness = 0.65;
    } else if (a > 0.55) {
        // Cloth: the awning's stripes (white vertex colour), or bunting,
        // or papel picado (uv1.x 2): tissue paper cut in lace, a scalloped
        // foot, a flower in the middle.
        if (f.uv1.x > 2.5) {
            // A little bat: a round body, ears, wings scalloped below.
            let q = vec2<f32>(abs(f.uv.x - 0.5) * 2.0, f.uv.y * 2.0 - 0.45);
            let body = length(q * vec2<f32>(4.0, 2.6)) < 1.0;
            let ear = q.y < -0.18 && q.y > -0.42 && q.x > 0.05 && q.x < 0.22 - (q.y + 0.42) * 0.3;
            let wing_top = -0.1 - 0.35 * q.x;
            let wing_foot = 0.25 + 0.12 * q.x - 0.14 * abs(sin(q.x * 9.4));
            let wing = q.x < 0.95 && q.y > wing_top && q.y < wing_foot;
            if (!(body || ear || wing)) {
                discard;
            }
            s.roughness = 0.7;
        } else if (f.uv1.x > 1.5) {
            let u = f.uv.x;
            let v = f.uv.y;
            let edge = u < 0.06 || u > 0.94 || v < 0.1;
            let foot = v > 0.9 - 0.06 * abs(sin(u * 3.14159 * 5.0));
            let c = vec2<f32>(u - 0.5, (v - 0.5) * 1.3);
            let r = length(c);
            let ang = atan2(c.y, c.x);
            let petal = r < 0.2 + 0.07 * cos(ang * 6.0) && r > 0.08;
            let heart = r < 0.045;
            let g = fract(vec2<f32>(u * 6.0, v * 8.0)) - vec2<f32>(0.5);
            let lace = abs(g.x) + abs(g.y) < 0.24 && r > 0.3;
            if (foot || (!edge && (petal || lace) && !heart)) {
                discard;
            }
            s.roughness = 0.9;
        } else if (f.color.r > 0.99 && f.color.g > 0.99) {
            let stripe = step(0.5, fract(f.uv.x / 0.7));
            col = mix(vec3<f32>(0.75, 0.08, 0.1), vec3<f32>(0.92, 0.88, 0.78), stripe);
        }
        s.roughness = 0.8;
    } else if (a > 0.45) {
        col = col * (0.92 + 0.1 * nz);
        s.roughness = 0.45;
    } else if (a > 0.35) {
        s.metallic = 1.0;
        s.roughness = 0.28;
    } else if (a > 0.25) {
        // Slate: rows of tiles.
        let row = floor(f.uv.y / 0.28);
        let tile = floor(f.uv.x / 0.35 + row * 0.5);
        col = col * (0.7 + 0.5 * dad_hash13(vec3<f32>(tile, row, 1.0)));
        col = col * (0.75 + 0.25 * smoothstep(0.0, 0.25, fract(f.uv.y / 0.28)));
        s.roughness = 0.35;
    } else if (a > 0.15) {
        col = col * (0.8 + 0.4 * nz);
        s.roughness = 0.8;
    } else if (a > 0.05) {
        col = col * (0.8 + 0.4 * nz);
        s.roughness = 0.5;
        s.metallic = 0.3;
    } else {
        // Still water: dark, mirroring the sky.
        col = vec3<f32>(0.01, 0.015, 0.02);
        s.roughness = 0.04;
        let ndv = clamp(dot(f.world_normal, f.view_dir), 0.0, 1.0);
        emit = dad_param(3u).rgb * (0.03 + 0.97 * pow(1.0 - ndv, 5.0));
    }
    s.base_color = vec4<f32>(col, 1.0);
    s.emissive = emit;
    var c = dad_lit(s, f).rgb + zp_lights(8u, 8u, f.world_position, s.normal, f.view_dir, s.base_color.rgb, s.roughness, s.metallic, s.reflectance);
    c = c + col * dad_param(1u).rgb;
    return vec4<f32>(c, 1.0);
}
"#
);

/// The string lights' bulbs: each its own colour (from where it hangs),
/// lit or not by the spot's share (they come on one by one as the zombies
/// wake), a gentle twinkle. Unlit, dark glass with a glint.
/// Params: 0 x the share on, y brightness, z multicoloured (0: warm white
/// only), w twinkle.
pub const BULB: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p = dad_param(0u);
    let o = f.world_position;
    let id = floor(o * 4.0);
    let h = dad_hash13(id);
    var palette = array<vec3<f32>, 6>(vec3<f32>(1.0, 0.72, 0.35), vec3<f32>(1.0, 0.25, 0.2), vec3<f32>(1.0, 0.6, 0.12), vec3<f32>(0.35, 1.0, 0.45), vec3<f32>(0.35, 0.6, 1.0), vec3<f32>(1.0, 0.4, 0.8));
    let k = u32(fract(h * 17.0) * 5.99);
    let warm = vec3<f32>(1.0, 0.74, 0.4);
    let colour = mix(warm, palette[k], p.z);
    let on = smoothstep(h - 0.02, h + 0.02, p.x);
    let tw = 1.0 - p.w * 0.3 * (0.5 + 0.5 * sin(dad_time() * (1.5 + h * 2.0) + h * 40.0));
    let ndv = clamp(dot(f.world_normal, f.view_dir), 0.0, 1.0);
    let lit = colour * p.y * tw * (0.6 + 0.4 * ndv);
    let glint = vec3<f32>(0.08, 0.08, 0.1) * pow(1.0 - ndv, 2.0);
    return vec4<f32>(mix(glint + vec3<f32>(0.01), lit, on), 1.0);
}
"#;

/// The zombies: dressed by vertex class (art.rs), each in its own colours
/// (params). Sleepy, everything is grey-green and faded; as it wakes the
/// colour warms in, a golden glow sweeping up it, and its cheeks go rosy.
/// Soft light through the skin, a cool rim of moonlight (or its player's
/// colour while it asks them).
/// Params: 0 the awake skin, w: how awake 0..1; 1 the jacket, w: the rim;
/// 2 the shirt; 3 the trousers; 4 the hat; 5 the hat's stripes and trim;
/// 6 the bow tie; 7 the rim's colour, w: its player glow; 8 the
/// fireworks' flash (rgb), w: its feet's height (the glow's sweep).
pub const ZOMBIE: &str = concat!(
    lights_wgsl!(),
    r#"
fn faded(c: vec3<f32>, k: f32) -> vec3<f32> {
    let l = dot(c, vec3<f32>(0.3, 0.55, 0.15));
    let grey = mix(vec3<f32>(l), vec3<f32>(l * 0.85, l * 0.95, l * 0.9), 0.5);
    return mix(c, grey * 0.6, k);
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    var s = dad_surface(f);
    let a = f.color.a;
    let ao = f.color.r;
    let wake = dad_param(0u).w;
    let sleepy = 1.0 - wake;
    var col = vec3<f32>(1.0);
    var emit = vec3<f32>(0.0);
    var skin = false;
    s.roughness = 0.7;
    if (a > 0.96) {
        // Mossy green skin: grey and dull asleep, warm awake, with soft
        // darker mottles (moss, not anything sad) and rosy cheeks.
        let asleep = vec3<f32>(0.32, 0.4, 0.33);
        let m = dad_noise3(f.world_position * 9.0 + vec3<f32>(f.uv1.x * 3.0));
        col = mix(dad_param(0u).rgb, asleep, sleepy) * (0.88 + 0.2 * m);
        col = mix(col, vec3<f32>(0.95, 0.42, 0.4), f.color.g * wake * 0.55);
        s.roughness = 0.55;
        skin = true;
    } else if (a > 0.88) {
        col = mix(dad_param(0u).rgb, vec3<f32>(0.32, 0.4, 0.33), sleepy) * 0.82;
        s.roughness = 0.6;
        skin = true;
    } else if (a > 0.8) {
        col = faded(dad_param(1u).rgb, sleepy * 0.8);
        let weave = 0.95 + 0.05 * sin(f.world_position.y * 300.0);
        col = col * weave;
        s.roughness = 0.75;
    } else if (a > 0.72) {
        col = faded(dad_param(2u).rgb, sleepy * 0.6);
        s.roughness = 0.6;
    } else if (a > 0.64) {
        col = faded(dad_param(3u).rgb, sleepy * 0.8);
        s.roughness = 0.8;
    } else if (a > 0.56) {
        col = vec3<f32>(0.07, 0.05, 0.04);
        s.roughness = 0.35;
    } else if (a > 0.48) {
        col = vec3<f32>(0.85, 0.85, 0.75) * mix(0.7, 1.0, wake);
        s.roughness = 0.15;
    } else if (a > 0.4) {
        col = vec3<f32>(0.02, 0.02, 0.03);
        s.roughness = 0.05;
        s.reflectance = 0.9;
    } else if (a > 0.32) {
        col = vec3<f32>(0.18, 0.04, 0.06);
        s.roughness = 0.5;
    } else if (a > 0.24) {
        col = vec3<f32>(0.07, 0.06, 0.05);
        s.roughness = 0.9;
    } else if (a > 0.16) {
        // The party hat's stripes winding up it.
        let stripe = step(0.5, fract(f.uv.x * 3.0 + f.uv.y * 2.5));
        col = faded(mix(dad_param(4u).rgb, dad_param(5u).rgb, stripe), sleepy * 0.85);
        s.roughness = 0.45;
        s.reflectance = 0.6;
    } else if (a > 0.08) {
        col = faded(dad_param(5u).rgb, sleepy * 0.85);
        s.roughness = 0.9;
    } else {
        col = faded(dad_param(6u).rgb, sleepy * 0.85);
        s.roughness = 0.4;
    }
    col = col * ao;
    // The wake: a golden glow sweeping up from the feet.
    let fx = dad_param(8u);
    let up = f.world_position.y - fx.w;
    let sweep = (1.0 - smoothstep(0.0, 0.18, abs(up - wake * 2.1))) * step(0.02, wake) * step(wake, 0.97);
    emit = vec3<f32>(1.0, 0.75, 0.3) * sweep * 1.5;
    s.base_color = vec4<f32>(col, 1.0);
    s.emissive = emit;
    var c = dad_lit(s, f).rgb + zp_lights(13u, 3u, f.world_position, s.normal, f.view_dir, s.base_color.rgb, s.roughness, s.metallic, s.reflectance);
    // Light through the skin's edges, the rim, the fireworks' flash.
    let ndv = clamp(dot(f.world_normal, f.view_dir), 0.0, 1.0);
    if (skin) {
        c = c + col * vec3<f32>(0.25, 0.12, 0.08) * pow(1.0 - ndv, 2.0) * (0.3 + 0.7 * wake) * 0.6;
    }
    let rim = dad_param(7u);
    let up_n = clamp(f.world_normal.y * 0.5 + 0.6, 0.0, 1.0);
    c = c + rim.rgb * pow(1.0 - ndv, 3.0) * (dad_param(1u).w + rim.w) * up_n;
    c = c + col * fx.rgb;
    return vec4<f32>(c, 1.0);
}
"#
);

/// The zombies in the other looks (zlooks.rs): blotchy dead skin, dark
/// sunken sockets (bruise-dark rings, or black), cloudy eyes or small
/// glowing ones, yellowed teeth, and torn grimy clothes with holes,
/// frayed edges and their patterns (checks, knit, pinstripes). Asleep
/// the skin is the look's grey; waking, the colour warms in as in the
/// party look. The vertex colour: red baked shading, green the awake
/// blush, blue a mask (skin: the sockets' and hollows' dark; cloth:
/// grime; eyes: a tooth; trim: a dull button); alpha the class; uv1 (a
/// seed, the cloth's pattern). Drawn double-sided (open garments): the
/// insides are dark.
/// Params as ZOMBIE's, and: 2 w: the look (1..3); 3 w: where holes tear
/// (a noise level, higher fewer); 9 the hair, w: the eyes' glow; 10 the
/// asleep skin, w: how dark the sockets.
pub const ZOMBIE_RAGGED: &str = concat!(
    lights_wgsl!(),
    r#"
fn faded(c: vec3<f32>, k: f32) -> vec3<f32> {
    let l = dot(c, vec3<f32>(0.3, 0.55, 0.15));
    let grey = mix(vec3<f32>(l), vec3<f32>(l * 0.85, l * 0.95, l * 0.9), 0.5);
    return mix(c, grey * 0.6, k);
}

/// Cloth: its pattern, stains, grime towards the torn hems, holes torn
/// through to the dark beneath with frayed edges.
fn cloth(base: vec3<f32>, f: DadFragment, grime: f32, under: vec3<f32>) -> vec3<f32> {
    let uv = f.uv;
    let pattern = f.uv1.y;
    let seed = f.uv1.x * 13.0;
    var c = base;
    if (pattern > 0.5 && pattern < 1.5) {
        let ch = abs(step(0.5, fract(uv.x * 22.0)) - step(0.5, fract(uv.y * 14.0)));
        c = c * mix(0.62, 1.08, ch);
    } else if (pattern > 1.5 && pattern < 2.5) {
        c = c * (0.93 + 0.07 * sin(uv.x * 420.0)) * (0.96 + 0.04 * sin(uv.y * 500.0));
    } else if (pattern > 2.5 && pattern < 3.5) {
        let line = 1.0 - smoothstep(0.0, 0.07, abs(fract(uv.x * 36.0) - 0.5));
        c = c + vec3<f32>(0.05) * line;
    } else if (pattern > 5.5 && pattern < 6.5) {
        // Embroidered flowers in bands (near a hem, and round a yoke):
        // little rosettes of petals in the paint colours, with vines.
        let band = smoothstep(0.55, 0.6, uv.y) * (1.0 - smoothstep(0.9, 0.95, uv.y)) + (1.0 - smoothstep(0.25, 0.3, uv.y)) * step(0.02, uv.y);
        let cell = vec2<f32>(fract(uv.x * 26.0) - 0.5, fract(uv.y * 9.0) - 0.5);
        let id = floor(uv.x * 26.0);
        let r = length(cell * vec2<f32>(1.0, 1.6));
        let ang = atan2(cell.y, cell.x);
        let petal = 1.0 - smoothstep(0.0, 0.04, r - (0.2 + 0.12 * cos(ang * 5.0)));
        let heart = 1.0 - smoothstep(0.08, 0.1, r);
        let vine = (1.0 - smoothstep(0.0, 0.05, abs(cell.y - 0.3 * sin(cell.x * 6.28)))) * 0.6;
        let pc = select(dad_param(11u).rgb, dad_param(12u).rgb, fract(id * 0.5) > 0.25);
        c = mix(c, vec3<f32>(0.1, 0.45, 0.2), vine * band * (1.0 - petal));
        c = mix(c, pc, petal * band);
        c = mix(c, vec3<f32>(1.0, 0.85, 0.3), heart * band);
    } else if (pattern > 6.5 && pattern < 7.5) {
        // A rebozo's woven stripes: fine bands along it, a speckle.
        let k = fract(uv.y * 7.0);
        let stripe = step(0.82, k) + step(0.9, fract(uv.y * 21.0)) * 0.5;
        c = mix(c, dad_param(11u).rgb, clamp(stripe, 0.0, 1.0) * 0.8);
        c = c * (0.88 + 0.24 * step(0.5, fract(uv.x * 120.0 + uv.y * 40.0)));
    }
    let big = dad_noise3(vec3<f32>(uv * vec2<f32>(5.0, 3.0), seed + 4.0));
    let fine = dad_noise3(vec3<f32>(uv * vec2<f32>(60.0, 45.0), seed + 9.0));
    c = c * (0.9 + 0.14 * fine);
    // Stains, and grime towards the hem.
    c = c * (1.0 - 0.3 * smoothstep(0.55, 0.8, big));
    c = mix(c, vec3<f32>(0.07, 0.06, 0.045), grime * 0.55);
    // Holes, frayed round their edges.
    let t = dad_param(3u).w;
    let hn = dad_noise3(vec3<f32>(uv * vec2<f32>(16.0, 11.0), seed + 21.0));
    let hole = smoothstep(t, t + 0.015, hn);
    let fray = smoothstep(t - 0.05, t, hn) * (1.0 - hole);
    c = mix(c, vec3<f32>(dot(c, vec3<f32>(0.33))) * 1.1, fray * 0.35 * fine);
    c = mix(c, under, hole);
    return c;
}

/// A sugar skull's paint at face point `p` (metres, the face's own
/// coordinates): petals round the eye sockets, a flower on the brow, a
/// row of dots, swirls on the cheeks, a flower on the chin, stitches
/// across the teeth. `v` varies it (each skull its own). Returns the
/// colour and how much is painted.
fn sugar(p: vec2<f32>, v: f32, ca: vec3<f32>, cb: vec3<f32>, cc: vec3<f32>) -> vec4<f32> {
    let q = vec2<f32>(abs(p.x), p.y);
    var col = vec3<f32>(0.0);
    var k = 0.0;
    // Petals round each socket.
    let d = q - vec2<f32>(0.034, 0.006);
    let r = length(d);
    let ang = atan2(d.y, d.x);
    let n = 7.0 + floor(v * 4.0);
    let outer = 0.031 + 0.009 * (0.55 + 0.45 * cos(ang * n));
    let petal = smoothstep(0.0, 0.002, r - 0.026) * (1.0 - smoothstep(0.0, 0.002, r - outer));
    col = mix(col, ca, petal);
    k = max(k, petal);
    let rim = 1.0 - smoothstep(0.0007, 0.0016, abs(r - 0.0255));
    col = mix(col, cb, rim);
    k = max(k, rim);
    // A flower on the forehead, its heart, and a row of dots under it.
    let fp = p - vec2<f32>(0.0, 0.074 + 0.01 * v);
    let fr = length(fp);
    let fa = atan2(fp.y, fp.x);
    let fl = 1.0 - smoothstep(0.0, 0.002, fr - (0.011 + 0.007 * abs(cos(fa * (2.5 + floor(v * 2.0))))));
    col = mix(col, cb, fl);
    k = max(k, fl);
    let fh = 1.0 - smoothstep(0.0035, 0.0048, fr);
    col = mix(col, cc, fh);
    k = max(k, fh);
    let dot_x = fract(p.x / 0.012 + 0.5) - 0.5;
    let dots = (1.0 - smoothstep(0.17, 0.26, length(vec2<f32>(dot_x, (p.y - 0.05) / 0.012)))) * step(abs(p.x), 0.05);
    col = mix(col, cc, dots);
    k = max(k, dots);
    // Swirls on the cheeks.
    let cp = q - vec2<f32>(0.05, -0.047);
    let cr = length(cp);
    let ca2 = atan2(cp.y, cp.x) / 6.2831853;
    let sw = (1.0 - smoothstep(0.08, 0.16, abs(fract(ca2 + cr / 0.0065) - 0.5) * 2.0 - 0.6)) * (1.0 - smoothstep(0.014, 0.017, cr));
    col = mix(col, cc, sw * 0.9);
    k = max(k, sw * 0.9);
    // A small flower on the chin.
    let chp = p - vec2<f32>(0.0, -0.108);
    let chr = length(chp);
    let ch = 1.0 - smoothstep(0.0, 0.0015, chr - (0.006 + 0.004 * cos(atan2(chp.y, chp.x) * 5.0)));
    col = mix(col, ca, ch);
    k = max(k, ch);
    // Stitches across the mouth.
    let st = (1.0 - smoothstep(0.0006, 0.0012, abs(fract(p.x / 0.0082) - 0.5) * 0.0082)) * step(abs(p.x), 0.032) * step(abs(p.y + 0.074), 0.012);
    col = mix(col, vec3<f32>(0.02), st);
    k = max(k, st);
    return vec4<f32>(col, k);
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    var s = dad_surface(f);
    let a = f.color.a;
    let ao = f.color.r;
    let mask = f.color.b;
    let wake = dad_param(0u).w;
    let sleepy = 1.0 - wake;
    let look = dad_param(2u).w;
    let skel = look > 4.5 && look < 5.5;
    let fright = look > 2.5 && look < 3.5;
    let ghost = look > 5.5 && look < 6.5;
    let mummy = look > 6.5 && look < 7.5;
    let monster = look > 7.5;
    let pat = f.uv1.y;
    let hair = dad_param(9u);
    let extra = dad_param(10u);
    let seed = f.uv1.x * 7.0;
    var col = vec3<f32>(1.0);
    var emit = vec3<f32>(0.0);
    var skin = false;
    s.roughness = 0.7;
    if (!f.front_facing) {
        s.normal = -f.world_normal;
    }
    // The skin: the look's grey asleep, warming in awake; blotches of
    // darker, bluer dead skin, a fine grain; dark round the eyes.
    let n1 = dad_noise3(vec3<f32>(f.uv * vec2<f32>(9.0, 6.0), seed + 1.0));
    let n2 = dad_noise3(vec3<f32>(f.uv * vec2<f32>(34.0, 21.0), seed + 5.0));
    var sk = mix(dad_param(0u).rgb, extra.rgb, sleepy);
    let blot = smoothstep(0.5, 0.78, n1);
    sk = mix(sk, sk * vec3<f32>(0.45, 0.5, 0.62), blot * (0.35 + 0.5 * sleepy));
    sk = sk * (0.86 + 0.24 * n2);
    var hollow = vec3<f32>(0.006, 0.005, 0.006);
    if (look > 1.5 && look < 2.5) { hollow = vec3<f32>(0.035, 0.006, 0.03); }
    if (fright || skel || mummy) { hollow = vec3<f32>(0.008, 0.008, 0.012); }
    if (ghost) { hollow = vec3<f32>(0.08, 0.1, 0.16); }
    let under = sk * 0.12;
    if (a > 0.96) {
        col = mix(sk, hollow, clamp(mask * extra.w * (1.0 - 0.3 * wake), 0.0, 1.0));
        col = mix(col, vec3<f32>(0.9, 0.42, 0.4), f.color.g * wake * 0.4);
        s.roughness = 0.55 - 0.15 * blot;
        skin = true;
        if (pat > 7.5 && pat < 8.5) {
            // Fur: streaks along it, darker at the roots, a lighter muzzle.
            let streak = dad_noise3(vec3<f32>(f.uv.x * 70.0, f.uv.y * 8.0, seed + 3.0));
            col = sk * (0.55 + 0.75 * streak) * (0.8 + 0.3 * n1);
            s.roughness = 0.85;
            skin = false;
        } else if (pat > 8.5 && pat < 9.5) {
            // Linen bandages wound round and round: the bands, the dark
            // creases between them, old stains; the sockets dark.
            let band = fract(f.uv.y * 16.0 + f.uv.x * 2.0 + floor(f.uv.x * 3.0) * 0.37 + seed);
            let crease = 1.0 - smoothstep(0.0, 0.12, band) * (1.0 - smoothstep(0.88, 1.0, band));
            col = sk * (0.82 + 0.25 * n2) * (1.0 - 0.45 * crease);
            // Each strip its own shade of old linen: cream to tea-stained.
            col = col * mix(vec3<f32>(1.05, 1.02, 0.95), vec3<f32>(0.8, 0.66, 0.46), fract(f.uv1.x * 7.31));
            col = col * (1.0 - 0.25 * smoothstep(0.55, 0.8, n1));
            col = mix(col, hollow, clamp(mask * extra.w, 0.0, 1.0));
            s.roughness = 0.9;
            skin = false;
        } else if (pat > 9.5 && pat < 10.5) {
            // Patchwork: skin in patches of a few tones, stitched.
            let cell = floor(f.uv * vec2<f32>(5.0, 4.0) + vec2<f32>(seed));
            let tone = dad_hash13(vec3<f32>(cell, 3.0));
            col = col * mix(vec3<f32>(0.85, 0.95, 0.85), vec3<f32>(1.08, 1.0, 0.92), tone);
            let g = fract(f.uv * vec2<f32>(5.0, 4.0) + vec2<f32>(seed));
            let seam = min(min(g.x, 1.0 - g.x), min(g.y, 1.0 - g.y));
            let stitch = (1.0 - smoothstep(0.012, 0.025, seam)) * step(0.5, fract((g.x + g.y) * 18.0));
            col = mix(col, vec3<f32>(0.05, 0.04, 0.04), stitch * 0.85);
        }
        if (skel) {
            // Bone, smooth and warm; on the skull the sugar-skull paint,
            // soft asleep, lit up awake.
            col = mix(sk * (0.95 + 0.08 * n2), hollow, clamp(mask, 0.0, 1.0));
            s.roughness = 0.45;
            if (f.uv1.y > 4.5 && f.uv1.y < 5.5) {
                let paint = sugar(f.uv, fract(f.uv1.x * 3.7), dad_param(11u).rgb, dad_param(12u).rgb, dad_param(4u).rgb);
                let shown = paint.w * (1.0 - clamp(mask * 1.5, 0.0, 1.0) * 0.0);
                col = mix(col, faded(paint.rgb, sleepy * 0.35), shown);
                emit = emit + paint.rgb * shown * wake * 4.0;
            }
            skin = false;
        }
    } else if (a > 0.88) {
        col = mix(sk * 0.8, hollow, clamp(mask * extra.w * 0.9, 0.0, 1.0));
        s.roughness = 0.5;
        skin = true;
    } else if (a > 0.8) {
        col = cloth(faded(dad_param(1u).rgb, sleepy * 0.45), f, mask, under);
        s.roughness = 0.85;
    } else if (a > 0.72) {
        col = cloth(faded(dad_param(2u).rgb, sleepy * 0.35), f, mask, under);
        s.roughness = 0.8;
    } else if (a > 0.64) {
        col = cloth(faded(dad_param(3u).rgb, sleepy * 0.45), f, mask, under);
        s.roughness = 0.85;
    } else if (a > 0.56) {
        col = vec3<f32>(0.065, 0.048, 0.035) * (0.7 + 0.6 * n2);
        s.roughness = 0.55;
    } else if (a > 0.48) {
        if (mask > 0.5) {
            // Teeth, old and yellowed.
            col = vec3<f32>(0.6, 0.53, 0.36) * (0.8 + 0.3 * n2);
            s.roughness = 0.35;
        } else if (skel || mummy) {
            col = vec3<f32>(0.01);
            s.roughness = 0.6;
        } else if (monster || ghost) {
            // Bright eyes: a wolf's amber, a vampire's dark, a ghost's pale.
            col = select(vec3<f32>(0.9, 0.88, 0.82), vec3<f32>(0.85, 0.82, 0.75), ghost);
            s.roughness = 0.1;
        } else if (fright) {
            // Black, with a faint glow round the small bright eye.
            col = vec3<f32>(0.012, 0.01, 0.01);
            emit = mix(vec3<f32>(0.55, 0.95, 0.75), vec3<f32>(1.0, 0.72, 0.3), wake) * hair.w * 0.003;
            s.roughness = 0.2;
        } else if (look > 1.5) {
            col = vec3<f32>(0.68, 0.64, 0.5);
            s.roughness = 0.12;
        } else {
            col = vec3<f32>(0.6, 0.66, 0.66);
            s.roughness = 0.2;
        }
    } else if (a > 0.4) {
        if (mummy) {
            // A small amber glow deep in the wrapping.
            col = vec3<f32>(0.02);
            emit = vec3<f32>(1.0, 0.65, 0.2) * hair.w * (0.3 + 0.7 * wake);
        } else if (monster) {
            col = dad_param(12u).rgb;
            s.roughness = 0.05;
        } else if (ghost) {
            col = vec3<f32>(0.15, 0.2, 0.35);
        } else if (skel) {
            // A small warm glow deep in each socket, brighter awake.
            col = vec3<f32>(0.02);
            emit = vec3<f32>(1.0, 0.6, 0.2) * hair.w * (0.25 + 0.75 * wake);
        } else if (fright) {
            // Small eyes glowing deep in the dark: cold asleep, warm awake.
            col = vec3<f32>(0.02);
            emit = mix(vec3<f32>(0.55, 0.95, 0.75), vec3<f32>(1.0, 0.72, 0.3), wake) * hair.w;
        } else if (look > 1.5) {
            col = vec3<f32>(0.16, 0.13, 0.1);
            s.roughness = 0.05;
        } else {
            // Clouded over: a milky iris, no pupil.
            col = vec3<f32>(0.42, 0.5, 0.52) * mix(1.0, 0.6, wake);
            s.roughness = 0.1;
        }
    } else if (a > 0.32) {
        col = vec3<f32>(0.06, 0.018, 0.025);
        s.roughness = 0.5;
    } else if (a > 0.24) {
        // Lank strands: streaks along the hair, matte.
        let streak = dad_noise3(vec3<f32>(f.uv.x * 90.0, f.uv.y * 3.0, seed + 3.0));
        col = hair.rgb * (0.45 + 0.9 * streak) * (0.85 + 0.3 * n2);
        s.roughness = 0.85;
    } else if (a > 0.16) {
        let stripe = step(0.5, fract(f.uv.x * 3.0 + f.uv.y * 2.5));
        col = faded(mix(dad_param(4u).rgb, dad_param(5u).rgb, stripe), sleepy * 0.85);
        s.roughness = 0.45;
        s.reflectance = 0.6;
    } else if (a > 0.08) {
        if (mask > 0.7) {
            // Buttons and buckles: silver on the Day of the Dead, dull
            // brass on the zombies.
            col = select(vec3<f32>(0.32, 0.27, 0.17), vec3<f32>(0.85, 0.85, 0.88), skel);
            s.metallic = select(0.6, 1.0, skel);
            s.roughness = select(0.5, 0.25, skel);
        } else if (mask > 0.15) {
            // Flowers: marigold, magenta, red, yellow; leaves.
            var fc = vec3<f32>(1.0, 0.42, 0.02);
            if (mask > 0.25) { fc = vec3<f32>(0.85, 0.05, 0.45); }
            if (mask > 0.35) { fc = vec3<f32>(0.75, 0.04, 0.06); }
            if (mask > 0.425) { fc = vec3<f32>(1.0, 0.8, 0.1); }
            if (mask > 0.475) { fc = vec3<f32>(0.12, 0.4, 0.1); }
            col = faded(fc, sleepy * 0.3) * (0.8 + 0.4 * n2);
            s.roughness = 0.65;
        } else {
            col = faded(dad_param(5u).rgb, sleepy * 0.85);
            s.roughness = 0.9;
        }
    } else {
        col = cloth(faded(dad_param(6u).rgb, sleepy * 0.4), f, mask * 0.5, under);
        if (mummy) {
            // The headcloth's and the collar's gold stripes.
            col = mix(col, dad_param(11u).rgb, step(0.6, fract(f.uv.y * 9.0)));
        }
        s.roughness = 0.6;
    }
    col = col * ao;
    if (!f.front_facing) {
        col = col * 0.25;
        if (monster && a < 0.08) {
            col = vec3<f32>(0.32, 0.02, 0.04) * ao;
        }
    }
    if (ghost) {
        // A ghost: pale and see-through-looking, its colours a memory -
        // a cool glow from within, a bright rim; brighter as its player
        // waves to it (the rim's glow), and warm with colour awake.
        let lum = dot(col, vec3<f32>(0.3, 0.55, 0.15));
        // (M2d: a warm moonlit ivory, never a cold blue: friendly.)
        let pale = vec3<f32>(0.95, 0.86, 0.72) * (0.35 + 0.9 * lum);
        let warm = mix(pale, col * 1.2 + vec3<f32>(0.1), 0.55);
        col = mix(pale, warm, wake);
        let ndv0 = clamp(dot(s.normal, f.view_dir), 0.0, 1.0);
        let shy = dad_param(7u).w;
        // (Emissive is in physical units here: a glow that reads at
        // night needs a big number.)
        col = col * 0.5;
        emit = emit + col * (60.0 + 140.0 * shy + 90.0 * wake) + vec3<f32>(1.0, 0.86, 0.62) * pow(1.0 - ndv0, 1.6) * (90.0 + 180.0 * shy);
    }
    // The wake: a golden glow sweeping up from the feet.
    let fx = dad_param(8u);
    let up = f.world_position.y - fx.w;
    let sweep = (1.0 - smoothstep(0.0, 0.18, abs(up - wake * 2.1))) * step(0.02, wake) * step(wake, 0.97);
    emit = emit + vec3<f32>(1.0, 0.75, 0.3) * sweep * 1.5;
    s.base_color = vec4<f32>(col, 1.0);
    s.emissive = emit;
    var c = dad_lit(s, f).rgb + zp_lights(13u, 3u, f.world_position, s.normal, f.view_dir, s.base_color.rgb, s.roughness, s.metallic, s.reflectance);
    let ndv = clamp(dot(s.normal, f.view_dir), 0.0, 1.0);
    if (skin) {
        c = c + col * vec3<f32>(0.16, 0.12, 0.1) * pow(1.0 - ndv, 2.0) * (0.3 + 0.7 * wake) * 0.6;
    }
    let rim = dad_param(7u);
    let up_n = clamp(s.normal.y * 0.5 + 0.6, 0.0, 1.0);
    c = c + rim.rgb * pow(1.0 - ndv, 3.0) * (dad_param(1u).w + rim.w) * up_n;
    c = c + col * fx.rgb;
    return vec4<f32>(c, 1.0);
}
"#
);

/// A glyph tile on a tomb stele: a carved sandstone square with a painted
/// border and a figure striking a pose (arms out wide, or both hands up in
/// front), lit in turn: dim (carved), the one to strike now (glowing gold,
/// pulsing), done (glowing in its player's colour). uv: 0..1, y up.
/// Params: 0 x the pose (0 wide, 1 front), y the state (0 dim, 1 now, 2
/// done), z how bright (0..1, eased), w the glow's strength; 1 the
/// player's colour.
pub const TILE: &str = concat!(
    lights_wgsl!(),
    r#"
fn seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h) - r;
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let k = dad_param(0u);
    let q = f.uv;
    // The figure: head, body, kilt, legs; the arms by the pose.
    var d = length(q - vec2<f32>(0.5, 0.79)) - 0.065;
    d = min(d, seg(q, vec2<f32>(0.5, 0.69), vec2<f32>(0.5, 0.47), 0.06));
    d = min(d, seg(q, vec2<f32>(0.5, 0.46), vec2<f32>(0.5, 0.34), 0.085));
    d = min(d, seg(q, vec2<f32>(0.46, 0.34), vec2<f32>(0.44, 0.11), 0.03));
    d = min(d, seg(q, vec2<f32>(0.54, 0.34), vec2<f32>(0.56, 0.11), 0.03));
    let m = vec2<f32>(abs(q.x - 0.5) + 0.5, q.y);
    if (k.x < 0.5) {
        d = min(d, seg(m, vec2<f32>(0.57, 0.66), vec2<f32>(0.86, 0.68), 0.03));
        d = min(d, length(m - vec2<f32>(0.88, 0.68)) - 0.04);
    } else {
        d = min(d, seg(m, vec2<f32>(0.57, 0.66), vec2<f32>(0.71, 0.58), 0.03));
        d = min(d, seg(m, vec2<f32>(0.71, 0.58), vec2<f32>(0.71, 0.82), 0.028));
        d = min(d, length(m - vec2<f32>(0.71, 0.86)) - 0.045);
    }
    let fig = 1.0 - smoothstep(0.0, 0.012, d);
    let edge = min(min(q.x, 1.0 - q.x), min(q.y, 1.0 - q.y));
    let border = 1.0 - smoothstep(0.05, 0.06, edge);
    let nz = dad_noise3(f.world_position * 3.0);
    var col = vec3<f32>(0.74, 0.6, 0.4) * (0.85 + 0.25 * nz);
    col = mix(col, vec3<f32>(0.3, 0.22, 0.14), fig * 0.8);
    col = mix(col, vec3<f32>(0.85, 0.62, 0.18), border);
    // Lit: the one to strike now pulses gold; done, its player's colour.
    let now = select(0.0, 1.0, k.y > 0.5 && k.y < 1.5);
    let done = select(0.0, 1.0, k.y > 1.5);
    let pulse = 0.75 + 0.25 * sin(dad_time() * 5.0);
    let lit = mix(vec3<f32>(1.0, 0.78, 0.3) * pulse, dad_param(1u).rgb, done) * k.z * k.w;
    var s = dad_surface(f);
    s.base_color = vec4<f32>(col, 1.0);
    s.roughness = 0.8;
    s.emissive = lit * (fig + 0.25 * (now + done) * (1.0 - fig)) + vec3<f32>(1.0, 0.8, 0.4) * border * k.z * k.w * 0.15;
    let c = dad_lit(s, f).rgb + zp_lights(8u, 8u, f.world_position, s.normal, f.view_dir, s.base_color.rgb, s.roughness, s.metallic, s.reflectance);
    return vec4<f32>(c, 1.0);
}
"#
);

/// A soft camera-facing glow (the lamps' halos in the mist, the guide's
/// spark, the fireworks' aim), one instance each; with a ring (x of
/// param 1) it's a soft ring round the glow.
/// Params: 0 colour, w: strength; 1 x ring, y pulse speed.
pub const GLOW: &str = r#"
fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let size = length(o.world_position - v.instance_origin) / max(length(v.position.xy), 1e-4);
    let to = normalize(dad_camera_position() - v.instance_origin);
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to));
    let up = cross(to, right);
    o.world_position = v.instance_origin + (right * v.position.x + up * v.position.y) * size;
    o.world_normal = to;
    o.uv1 = vec2<f32>(dad_hash13(floor(v.instance_origin * 5.0)) * 6.28, 0.0);
    return o;
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let q = f.uv * 2.0 - 1.0;
    let r = length(q);
    let p = dad_param(1u);
    let pulse = 0.85 + 0.15 * sin(dad_time() * p.y + f.uv1.x);
    let core = pow(max(1.0 - r * 2.5, 0.0), 2.0);
    let glow = pow(max(1.0 - r, 0.0), 3.0);
    let ring = (1.0 - smoothstep(0.0, 0.08, abs(r - 0.72 - 0.06 * sin(dad_time() * 3.0)))) * p.x;
    let c = dad_param(0u);
    let k = mix(glow * 0.5 + core * 1.6, ring * 1.4 + glow * 0.25, p.x) * pulse;
    return vec4<f32>(c.rgb * c.w * k, 0.0);
}
"#;

/// Low mist drifting over the ground round the camera: big soft sprites,
/// stateless, each wandering on its own loop and wrapping round a box
/// about the camera; their bottoms fade to nothing at the ground.
/// Params: 0 the mist's colour, w: its strength; 1 the box's half size
/// (xyz), w: drift speed; 2 x size (m), y the ground's height.
pub const MIST: &str = r#"
fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let cam = dad_camera_position();
    let box = dad_param(1u);
    let k = dad_param(2u);
    let t = dad_time() * box.w;
    let seed = vec3<f32>(v.uv1.x, v.uv1.y, v.color.a);
    let span = box.xyz * 2.0;
    var p = vec3<f32>(seed.x * span.x + t * 0.6 + sin(t * 0.2 + seed.z * 9.0) * 2.0, 0.0, seed.z * span.z + cos(t * 0.17 + seed.x * 7.0) * 2.0);
    p.x = cam.x - box.x + fract((p.x - cam.x + box.x) / span.x) * span.x;
    p.z = cam.z - box.z * 1.6 + fract((p.z - cam.z + box.z * 1.6) / span.z) * span.z;
    let size = k.x * (0.7 + 0.6 * seed.y);
    p.y = k.y + size * 0.42;
    let to = normalize(vec3<f32>(cam.x - p.x, 0.0, cam.z - p.z));
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to));
    o.world_position = p + (right * (v.uv.x - 0.5) * 1.6 + vec3<f32>(0.0, 1.0, 0.0) * (0.5 - v.uv.y)) * size;
    o.uv1 = vec2<f32>(seed.x * 10.0, distance(p.xz, cam.xz));
    return o;
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let q = f.uv - vec2<f32>(0.5);
    let r = length(q * vec2<f32>(1.0, 1.4));
    let soft = pow(clamp(1.0 - r * 2.0, 0.0, 1.0), 2.0);
    // The bottom (uv.y 1) fades out where it meets the ground.
    let foot = smoothstep(1.0, 0.6, f.uv.y);
    let wisp = 0.6 + 0.4 * dad_noise3(vec3<f32>(f.uv * 3.0, f.uv1.x + dad_time() * 0.05));
    // Not right in front of the camera.
    let near = smoothstep(2.0, 5.0, f.uv1.y);
    let c = dad_param(0u);
    let a = soft * foot * wisp * near * c.w;
    return vec4<f32>(c.rgb * a, a);
}
"#;

/// Confetti: a burst of paper squares in party colours, popping up and
/// out, then fluttering down slowly (turning as they fall), coming to rest
/// on the ground. No state: each piece flies from the start by its seeds.
/// Params: 0 x start time, yzw where; 1 x speed, y life (s), z size (m),
/// w the ground's height; 2 the light on them (rgb), w: brightness; 3 x
/// 1: marigold petals (their colours, rounded) instead of paper.
pub const CONFETTI: &str = r#"
fn dad_vertex(v: DadVertex) -> DadVertexOut {
    var o = dad_vertex_default(v);
    let b = dad_param(0u);
    let k = dad_param(1u);
    let t = max(dad_time() - b.x, 0.0);
    let s = v.uv1;
    let a = s.x * 6.2831853;
    let upness = 0.5 + 0.5 * s.y;
    let dir = vec3<f32>(cos(a) * (1.0 - upness * 0.6), upness, sin(a) * (1.0 - upness * 0.6));
    let speed = k.x * (0.6 + 0.8 * fract(s.y * 13.1 + v.color.a));
    // Drag slows them fast; then they drift down, swaying.
    let drag = 3.0;
    let fly = (1.0 - exp(-drag * t)) / drag;
    var c = b.yzw + dir * speed * fly;
    c.y = c.y - 0.55 * t - 0.6 * (1.0 - exp(-2.0 * t)) * 0.3;
    // Lanterns (y: rising speed) float up instead, swaying.
    let rise = dad_param(3u).y;
    c.y = c.y + rise * t + 0.55 * t * step(0.01, rise);
    c.x = c.x + sin(t * 3.0 + s.x * 20.0) * 0.12 * min(t, 1.0);
    c.z = c.z + cos(t * 2.6 + s.y * 17.0) * 0.12 * min(t, 1.0);
    let rest = c.y < k.w + 0.01;
    c.y = max(c.y, k.w + 0.01);
    let life = clamp(1.0 - (t - k.y + 0.6) / 0.6, 0.0, 1.0) * step(0.001, b.x);
    // Each piece turns as it flutters: a quad spinning about its own axis.
    let spin = select(t * (4.0 + 6.0 * s.y) + s.x * 9.0, 1.2, rest);
    let ax = normalize(vec3<f32>(cos(a * 3.0), 0.4, sin(a * 3.0)));
    let side = normalize(cross(ax, vec3<f32>(0.0, 1.0, 0.0)) + vec3<f32>(0.0, 0.001, 0.0));
    let r1 = side * cos(spin) + cross(ax, side) * sin(spin);
    let r2 = select(ax, normalize(cross(r1, vec3<f32>(0.0, 1.0, 0.0)) + vec3<f32>(0.0, 0.001, 0.0)), rest);
    let size = k.z * life;
    o.world_position = c + (r1 * (v.uv.x - 0.5) + r2 * (v.uv.y - 0.5)) * size;
    o.world_normal = normalize(cross(r1, r2));
    var palette = array<vec3<f32>, 6>(vec3<f32>(0.95, 0.2, 0.25), vec3<f32>(1.0, 0.8, 0.15), vec3<f32>(0.2, 0.55, 1.0), vec3<f32>(0.25, 0.85, 0.4), vec3<f32>(0.85, 0.35, 0.95), vec3<f32>(1.0, 0.55, 0.2));
    var petals = array<vec3<f32>, 6>(vec3<f32>(1.0, 0.42, 0.02), vec3<f32>(1.0, 0.55, 0.04), vec3<f32>(1.0, 0.72, 0.08), vec3<f32>(0.9, 0.06, 0.45), vec3<f32>(1.0, 0.35, 0.02), vec3<f32>(1.0, 0.62, 0.06));
    var pc = palette[u32(fract(v.color.a * 7.3) * 5.99)];
    let mode = dad_param(3u).x;
    let h = fract(v.color.a * 7.3);
    if (mode > 0.5 && mode < 1.5) {
        pc = petals[u32(h * 5.99)];
    } else if (mode > 1.5 && mode < 2.5) {
        pc = mix(vec3<f32>(0.92, 0.85, 0.68), vec3<f32>(1.0, 0.78, 0.25), step(0.65, h));
    } else if (mode > 2.5 && mode < 3.5) {
        pc = mix(vec3<f32>(0.12, 0.05, 0.18), vec3<f32>(0.75, 0.3, 1.0), step(0.55, h));
    } else if (mode > 3.5) {
        pc = mix(vec3<f32>(0.6, 0.85, 1.0), vec3<f32>(1.0, 1.0, 1.0), h) * 1.5;
    }
    o.color = vec4<f32>(pc, life);
    return o;
}

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let l = dad_param(2u);
    let shine = 0.6 + 0.4 * abs(dot(f.world_normal, f.view_dir));
    let c = f.color.rgb * l.rgb * l.w * shine;
    // Petals: a rounded teardrop, not a square of paper.
    var a = f.color.a;
    let mode = dad_param(3u).x;
    let q = f.uv * 2.0 - vec2<f32>(1.0);
    if (mode > 0.5 && mode < 1.5) {
        // Petals: a rounded teardrop.
        let r = length(vec2<f32>(q.x * (1.4 - 0.5 * q.y), q.y));
        a = a * (1.0 - smoothstep(0.8, 0.95, r));
    } else if (mode > 1.5 && mode < 2.5) {
        // Linen ribbons: long thin strips.
        a = a * (1.0 - smoothstep(0.2, 0.3, abs(q.x)));
    } else if (mode > 2.5 && mode < 3.5) {
        // Little bats.
        let p = vec2<f32>(abs(q.x), q.y);
        let body = length(p * vec2<f32>(3.0, 2.0)) < 1.0;
        let wing = p.x < 0.95 && p.y > -0.1 - 0.3 * p.x && p.y < 0.35 - 0.2 * abs(sin(p.x * 9.0));
        a = a * select(0.0, 1.0, body || wing);
    } else if (mode > 3.5) {
        // Soft round lights.
        a = a * pow(max(1.0 - length(q), 0.0), 1.5);
    }
    return vec4<f32>(c * a, a);
}
"#;

/// The soft dark pool under each zombie (contact shadows).
/// Params: 0 w: darkness.
pub const SHADOW: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let q = f.uv * 2.0 - 1.0;
    let r = length(q);
    let a = pow(clamp(1.0 - r, 0.0, 1.0), 1.5) * dad_param(0u).w;
    return vec4<f32>(0.0, 0.0, 0.0, a);
}
"#;

/// The conga line's way: chevrons on the ground gliding towards the side
/// the line is on, in the player's colour. Params: 0 colour, w strength;
/// 1 x which way (-1, 1).
pub const CHEVRONS: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let dirn = dad_param(1u).x;
    let x = (f.uv.x - 0.5) * dirn;
    let y = abs(f.uv.y - 0.5);
    let w = fract(x * 3.0 - y * 1.6 - dad_time() * 1.2);
    let chev = smoothstep(0.0, 0.08, w) * (1.0 - smoothstep(0.3, 0.38, w));
    let edge = (1.0 - smoothstep(0.32, 0.5, y)) * smoothstep(0.0, 0.15, f.uv.x) * smoothstep(1.0, 0.85, f.uv.x);
    let c = dad_param(0u);
    return vec4<f32>(c.rgb * chev * edge * c.w, 0.0);
}
"#;

/// A player's lantern on the ground (wake.rs): its beam from their feet
/// to the sleeper it lights (a soft strip, brighter towards the far end,
/// a slow shimmer running out along it), and the disc under that sleeper
/// (a soft glow with a gently breathing ring). Additive, no lights.
/// Params: 0 colour, w strength; 1 x 0 the beam, 1 the disc; y which
/// end of the beam is the far one (1: +v).
pub const LANTERN: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let c = dad_param(0u);
    let m = dad_param(1u);
    let q = f.uv * 2.0 - 1.0;
    var k = 0.0;
    if (m.x < 0.5) {
        let v = select(1.0 - f.uv.y, f.uv.y, m.y > 0.0);
        let across = 1.0 - smoothstep(0.15, 1.0, abs(q.x));
        let along = smoothstep(0.0, 0.45, v) * (1.0 - smoothstep(0.92, 1.0, v));
        let shimmer = 0.7 + 0.3 * sin(v * 16.0 - dad_time() * 3.0);
        k = across * along * shimmer * (0.25 + 0.4 * v);
    } else {
        let r = length(q);
        let disc = 1.0 - smoothstep(0.35, 1.0, r);
        let ring = 1.0 - smoothstep(0.0, 0.09, abs(r - 0.74 - 0.04 * sin(dad_time() * 2.4)));
        k = disc * 0.5 + ring * 0.85;
    }
    return vec4<f32>(c.rgb * c.w * k, 0.0);
}
"#;

#[cfg(test)]
mod tests {
    //! The game's WGSL, checked the way the engine checks it before
    //! anything reaches the GPU: parsed and validated by naga against the
    //! engine's API stub (dadtainment src/scene3d/material.rs `check`).
    const STUB: &str = include_str!("../../../../dadtainment/src/scene3d/material_stub.wgsl");

    fn check(name: &str, code: &str) {
        let mut src = String::from(STUB);
        let offset = src.lines().count();
        src.push_str(code);
        src.push_str("\n@fragment fn dad_check_fragment() -> @location(0) vec4<f32> { var f: DadFragment; return dad_fragment(f); }\n");
        if code.contains("fn dad_vertex(") {
            src.push_str("@vertex fn dad_check_vertex() -> @builtin(position) vec4<f32> { var v: DadVertex; let o: DadVertexOut = dad_vertex(v); return vec4<f32>(o.world_position, 1.0); }\n");
        }
        let module = naga::front::wgsl::parse_str(&src).unwrap_or_else(|e| {
            panic!(
                "{name} (game code from line {}): {}",
                offset + 1,
                e.emit_to_string(&src)
            )
        });
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap_or_else(|e| {
            panic!(
                "{name} (game code from line {}): {}",
                offset + 1,
                e.emit_to_string(&src)
            )
        });
    }

    #[test]
    fn shaders_pass_the_engines_check() {
        for (name, code) in [
            ("sky", super::SKY),
            ("ground", super::GROUND),
            ("facade", super::FACADE),
            ("walls", super::WALLS),
            ("props", super::PROPS),
            ("bulb", super::BULB),
            ("zombie", super::ZOMBIE),
            ("zombie_ragged", super::ZOMBIE_RAGGED),
            ("tile", super::TILE),
            ("glow", super::GLOW),
            ("mist", super::MIST),
            ("confetti", super::CONFETTI),
            ("shadow", super::SHADOW),
            ("chevrons", super::CHEVRONS),
            ("lantern", super::LANTERN),
        ] {
            check(name, code);
        }
    }
}
