//! Smoke and spray: soft puffs in one instanced group (capped by the
//! quality tier). The launch's short tyre smoke, a challenger's lock-up,
//! and on a wet track the spray behind every kart.

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{Alpha, Mesh3, ShaderMat, ShaderSrc, Tf3, Vec3};
use dadtainment_sdk::{Ctx, Node};

/// A soft puff: opaque only where the sphere faces the camera, fading to
/// nothing at its rim, broken up by noise; lit by the sun and the sky
/// (Steel Showdown's smoke). Param 0: colour, strength.
const SMOKE: &str = r#"
fn dad_fragment(f: DadFragment) -> vec4<f32> {
    let p = dad_param(0u);
    let ndv = clamp(dot(f.world_normal, f.view_dir), 0.0, 1.0);
    let n = dad_noise3(f.world_position * 2.5);
    let a = clamp(pow(ndv, 2.2) * (0.5 + 0.7 * n) - 0.12, 0.0, 1.0) * p.a;
    let sunw = 0.55 + 0.45 * clamp(dot(f.world_normal, dad_sun_direction()), 0.0, 1.0);
    let lit = p.rgb * (dad_ambient() * 0.6 + dad_sun_color() * 0.25 * sunw);
    return vec4<f32>(lit, a);
}
"#;

#[derive(Clone, Copy)]
struct Puff {
    pos: Vec3,
    vel: Vec3,
    age: f32,
    life: f32,
    size: f32,
}

pub struct Puffs {
    node: Node,
    cap: usize,
    live: Vec<Puff>,
    seed: u32,
    spray_t: f32,
}

impl Puffs {
    pub fn new(ctx: &mut Ctx, cap: usize, wet: bool) -> Puffs {
        // (Lighter puffs below the desktop tier.)
        let mut m = if cap >= 96 {
            Mesh3::sphere(0.5, 10, 7)
        } else {
            Mesh3::sphere(0.5, 7, 5)
        };
        m.compute_normals();
        let mesh = ctx.mesh3d(&m);
        let p = if wet {
            [0.86, 0.89, 0.93, 0.32]
        } else {
            [0.8, 0.8, 0.8, 0.3]
        };
        let mat = ctx.shader_material(&ShaderMat {
            alpha: Alpha::Blend,
            depth_write: false,
            params: &[p],
            ..ShaderMat::new(ShaderSrc::Inline(SMOKE))
        });
        let hidden = vec![Tf3::IDENTITY.scaled(0.0); cap];
        let node = ctx.instances3d(
            mesh,
            mat,
            None,
            &hidden,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        Puffs {
            node,
            cap,
            live: Vec::new(),
            seed: 99,
            spray_t: 0.0,
        }
    }

    fn rnd(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed % 10_000) as f32 / 10_000.0 - 0.5
    }

    pub fn burst(&mut self, at: Vec3, count: usize, life: f32) {
        for _ in 0..count {
            if self.live.len() >= self.cap {
                break;
            }
            let vel = Vec3::new(self.rnd() * 1.2, 0.6 + self.rnd() * 0.4, self.rnd() * 1.2);
            let jitter = Vec3::new(self.rnd() * 0.4, 0.0, self.rnd() * 0.4);
            let life = life * (2.4 + self.rnd());
            self.live.push(Puff {
                pos: at + jitter,
                vel,
                age: 0.0,
                life,
                size: 0.3,
            });
        }
    }

    /// Spray thrown up behind a kart on a wet road.
    pub fn spray(&mut self, at: Vec3, speed: f32, dt: f32) {
        self.spray_t += dt * (speed / 20.0).min(1.2) * 6.0;
        while self.spray_t >= 1.0 {
            self.spray_t -= 1.0;
            if self.live.len() >= self.cap {
                return;
            }
            let p = at + Vec3::new(self.rnd() * 0.8, self.rnd() * 0.1, self.rnd() * 0.3);
            let vel = Vec3::new(self.rnd() * 0.8, 0.7 + self.rnd() * 0.3, self.rnd() * 0.8);
            self.live.push(Puff {
                pos: p,
                vel,
                age: 0.0,
                life: 0.9,
                size: 0.6,
            });
        }
    }

    pub fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        for p in self.live.iter_mut() {
            p.age += dt;
            p.pos += p.vel * dt;
            p.vel *= 1.0 - dt * 1.2;
        }
        self.live.retain(|p| p.age < p.life);
        let mut items = Vec::with_capacity(self.cap);
        for p in &self.live {
            let k = p.age / p.life;
            let s = p.size * (0.5 + 2.2 * k.sqrt()) * (1.0 - k * k).max(0.05);
            items.push(Tf3::at_v(p.pos).scaled(s));
        }
        items.resize(self.cap, Tf3::IDENTITY.scaled(0.0));
        ctx.set_instances3d(self.node, 0, &items);
    }

    pub fn despawn(self, ctx: &mut Ctx) {
        ctx.despawn(self.node);
    }
}
