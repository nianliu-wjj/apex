use crate::core::{NodeId, Rect, Rgba};

use crate::scene::{Fill, PaintItem, Primitive, Quad};

/// Particle emission configuration for [`ParticleSystem`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParticleEmitter {
    origin: [f32; 2],
    rate_per_sec: f32,
    speed: f32,
    gravity_y: f32,
    lifetime_secs: f32,
}

impl ParticleEmitter {
    /// Creates a 2D particle emitter at `origin`, replacing non-finite inputs with zero.
    #[must_use]
    pub const fn new(
        origin: [f32; 2],
        rate_per_sec: f32,
        speed: f32,
        gravity_y: f32,
        lifetime_secs: f32,
    ) -> Self {
        Self {
            origin: [finite(origin[0]), finite(origin[1])],
            rate_per_sec: finite(rate_per_sec),
            speed: finite(speed),
            gravity_y: finite(gravity_y),
            lifetime_secs: finite(lifetime_secs),
        }
    }
}

const fn finite(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

/// Single simulated particle inside [`ParticleSystem`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Particle {
    position: [f32; 2],
    velocity: [f32; 2],
    age: f32,
    lifetime: f32,
}

impl Particle {
    /// Current logical `[x, y]` coordinates.
    #[must_use]
    pub const fn position(self) -> [f32; 2] {
        self.position
    }

    /// Normalized life fraction `0.0..=1.0`.
    #[must_use]
    pub fn life_ratio(self) -> f32 {
        if self.lifetime <= f32::EPSILON {
            1.0
        } else {
            (self.age / self.lifetime).clamp(0.0, 1.0)
        }
    }
}

/// Opt-in 2D GPU/CPU particle system supporting 10,000+ particles with pre-allocated storage
/// (zero per-frame allocations during steady simulation).
#[derive(Debug, Clone)]
pub struct ParticleSystem {
    emitter: ParticleEmitter,
    max_particles: u32,
    particles: Vec<Particle>,
    spawn_accum: f32,
    rng_state: u64,
}

impl ParticleSystem {
    /// Creates a pre-allocated particle system capped at the smaller of `max_particles` and 100,000.
    #[must_use]
    pub fn new(emitter: ParticleEmitter, max_particles: u32, seed: u64) -> Self {
        let max_particles = max_particles.min(100_000);
        Self {
            emitter,
            max_particles,
            particles: Vec::with_capacity(max_particles as usize),
            spawn_accum: 0.0,
            rng_state: seed.max(1),
        }
    }

    /// Emits up to `count` particles immediately (clamped by `max_particles`).
    pub fn burst(&mut self, count: u32) {
        let room = (self.max_particles as usize).saturating_sub(self.particles.len());
        let to_spawn = (count as usize).min(room);
        for _ in 0..to_spawn {
            let angle = self.next_unit_f32() * std::f32::consts::TAU;
            let spd = self.emitter.speed * (0.5 + 0.5 * self.next_unit_f32());
            self.particles.push(Particle {
                position: self.emitter.origin,
                velocity: [angle.cos() * spd, angle.sin() * spd],
                age: 0.0,
                lifetime: self.emitter.lifetime_secs.max(0.05),
            });
        }
    }

    /// Advances particles and continuous emission, clamping each step to 100 ms.
    pub fn step(&mut self, dt_secs: f32) {
        if !dt_secs.is_finite() || dt_secs <= 0.0 {
            return;
        }
        let dt = dt_secs.min(0.1);
        let gy = self.emitter.gravity_y;
        let mut i = 0;
        while i < self.particles.len() {
            let p = &mut self.particles[i];
            p.age += dt;
            if p.age >= p.lifetime {
                self.particles.swap_remove(i);
            } else {
                p.velocity[1] += gy * dt;
                p.position[0] += p.velocity[0] * dt;
                p.position[1] += p.velocity[1] * dt;
                i += 1;
            }
        }
        self.spawn_accum += self.emitter.rate_per_sec.max(0.0) * dt;
        let to_emit = self.spawn_accum as u32;
        self.spawn_accum = self.spawn_accum.fract();
        self.burst(to_emit);
    }

    /// Whether another step can move, expire, or emit particles.
    #[must_use]
    pub fn is_active(&self) -> bool {
        !self.particles.is_empty() || (self.max_particles != 0 && self.emitter.rate_per_sec > 0.0)
    }

    /// Currently active particle count.
    #[must_use]
    pub fn active_count(&self) -> usize {
        self.particles.len()
    }

    /// Pre-allocated particle buffer capacity.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.particles.capacity()
    }

    /// Active particle slice for batched instanced rendering or software fallback drawing.
    #[must_use]
    pub fn particles(&self) -> &[Particle] {
        &self.particles
    }

    /// Projects active particles into batched [`PaintItem`] quads ready for `QuadRenderer` or software draw.
    #[must_use]
    pub fn to_paint_items(
        &self,
        node_id: NodeId,
        base_color: Rgba,
        size_px: f32,
    ) -> Vec<PaintItem> {
        self.quads([0.0; 2], base_color, size_px)
            .map(|quad| PaintItem::with_all(node_id, 0, None, Primitive::Quad(quad)))
            .collect()
    }

    /// Projects life-faded disc quads into window space without allocating an output buffer.
    pub fn quads(
        &self,
        offset: [f32; 2],
        color: Rgba,
        diameter: f32,
    ) -> impl Iterator<Item = Quad> + '_ {
        let size = if diameter.is_finite() && diameter > 0.0 {
            diameter
        } else {
            4.0
        };
        let half = size * 0.5;
        self.particles.iter().filter_map(move |&particle| {
            let alpha = (f32::from(*color.alpha()) * (1.0 - particle.life_ratio())).round() as u8;
            if alpha == 0 {
                return None;
            }
            let [x, y] = particle.position();
            let bounds =
                Rect::from_xywh((offset[0] + x) - half, (offset[1] + y) - half, size, size)?;
            Some(Quad::new(bounds, Fill::Solid(Rgba::new(*color.color(), alpha))).rounded(half))
        })
    }

    fn next_unit_f32(&mut self) -> f32 {
        // xorshift64* deterministic PRNG
        let mut x = self.rng_state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng_state = x;
        let v = x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40;
        (v as f32) / ((1_u32 << 24) as f32)
    }
}
