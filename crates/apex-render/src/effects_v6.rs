//! V6 Optional Effects Layer (`GAP-ANALYSIS-V2 §18.8`):
//! - [`ShaderEffect`] with validated WGSL hot-reload, byte-packed [`UniformBlock`], and CPU twin
//!   [`EffectFallback`] for deterministic software rasterization;
//! - [`ParticleSystem`] supporting 10,000+ active particles with pre-allocated storage and zero
//!   per-frame Vec reallocations;
//! - [`SpatialView`] + [`Camera3D`] perspective projection & depth-sorted 3D scene cards with
//!   automatic 2D software fallback.

use std::collections::BTreeMap;

use apex_core::{NodeId, Rect, Rgba};
use apex_scene::{Fill, PaintItem, Primitive, Quad};

/// Degradation strategy when GPU shader execution is unavailable or disabled.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum EffectFallback {
    /// Render a flat painted material approximation.
    #[default]
    Paint,
    /// Skip the effect cleanly without visual corruption.
    Skip,
    /// Execute the deterministic CPU twin evaluator pixel-by-pixel.
    Cpu,
}

/// Typed uniform parameter stored inside [`UniformBlock`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UniformValue {
    /// 32-bit float scalar.
    Scalar(f32),
    /// 2-component vector.
    Vec2([f32; 2]),
    /// 4-component RGBA/XYZW vector.
    Vec4([f32; 4]),
}

/// Deterministic ordered uniform block serializable directly to a GPU uniform buffer.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct UniformBlock {
    fields: BTreeMap<String, UniformValue>,
}

impl UniformBlock {
    /// Creates an empty uniform block.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets uniform parameter `name`.
    pub fn set(&mut self, name: impl Into<String>, value: UniformValue) {
        self.fields.insert(name.into(), value);
    }

    /// Reads uniform parameter `name`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<UniformValue> {
        self.fields.get(name).copied()
    }

    /// Packs all uniforms into 16-byte aligned little-endian bytes for GPU upload.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.fields.len() * 16);
        for val in self.fields.values() {
            let slot: [f32; 4] = match *val {
                UniformValue::Scalar(v) => [v, 0.0, 0.0, 0.0],
                UniformValue::Vec2([x, y]) => [x, y, 0.0, 0.0],
                UniformValue::Vec4(v) => v,
            };
            for f in slot {
                out.extend_from_slice(&f.to_le_bytes());
            }
        }
        out
    }
}

/// Hot-reloadable custom WGSL layer/fullscreen shader effect with CPU twin software fallback.
#[derive(Debug, Clone)]
pub struct ShaderEffect {
    wgsl: String,
    uniforms: UniformBlock,
    fallback: EffectFallback,
    revision: u64,
}

impl ShaderEffect {
    /// Creates a validated custom WGSL shader effect.
    ///
    /// # Errors
    /// Returns an error if `wgsl` lacks a fragment/compute entry point or has unbalanced braces.
    pub fn new(
        wgsl: impl Into<String>,
        uniforms: UniformBlock,
        fallback: EffectFallback,
    ) -> Result<Self, String> {
        let src = wgsl.into();
        validate_wgsl(&src)?;
        Ok(Self {
            wgsl: src,
            uniforms,
            fallback,
            revision: 1,
        })
    }

    /// Hot-reloads WGSL source at runtime; rejects invalid shaders without discarding the active one.
    ///
    /// # Errors
    /// Returns a validation message while keeping the previous working shader intact.
    pub fn hot_reload_wgsl(&mut self, next_wgsl: impl Into<String>) -> Result<u64, String> {
        let src = next_wgsl.into();
        validate_wgsl(&src)?;
        self.wgsl = src;
        self.revision = self.revision.saturating_add(1);
        Ok(self.revision)
    }

    /// Active WGSL source code.
    #[must_use]
    pub fn wgsl(&self) -> &str {
        &self.wgsl
    }

    /// Uniform parameter block.
    #[must_use]
    pub const fn uniforms(&self) -> &UniformBlock {
        &self.uniforms
    }

    /// Mutable uniform parameter block.
    pub fn uniforms_mut(&mut self) -> &mut UniformBlock {
        &mut self.uniforms
    }

    /// Configured software fallback policy.
    #[must_use]
    pub const fn fallback(&self) -> EffectFallback {
        self.fallback
    }

    /// Monotonic shader reload revision.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// Deterministic CPU twin evaluator sampling `[r, g, b, a]` at normalized UV `(u, v)` and `time`.
    #[must_use]
    pub fn evaluate_cpu_twin(&self, u: f32, v: f32, time_secs: f32) -> [u8; 4] {
        match self.fallback {
            EffectFallback::Skip => [0, 0, 0, 0],
            EffectFallback::Paint | EffectFallback::Cpu => {
                let tint = match self.uniforms.get("tint") {
                    Some(UniformValue::Vec4(c)) => c,
                    _ => [0.35, 0.58, 0.95, 1.0],
                };
                let wave = 0.5
                    + 0.5
                        * ((u * std::f32::consts::TAU + time_secs).sin()
                            * (v * std::f32::consts::TAU).cos());
                let to_u8 = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
                [
                    to_u8(tint[0] * (0.4 + 0.6 * wave)),
                    to_u8(tint[1] * (0.4 + 0.6 * wave)),
                    to_u8(tint[2] * (0.4 + 0.6 * wave)),
                    to_u8(tint[3]),
                ]
            }
        }
    }
}

fn validate_wgsl(src: &str) -> Result<(), String> {
    let trimmed = src.trim();
    if trimmed.is_empty() {
        return Err(String::from("WGSL shader source is empty"));
    }
    if !trimmed.contains("@fragment")
        && !trimmed.contains("@compute")
        && !trimmed.contains("@vertex")
    {
        return Err(String::from(
            "WGSL shader must declare at least one @vertex, @fragment, or @compute entry point",
        ));
    }
    let mut depth = 0_i32;
    for ch in trimmed.chars() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth < 0 {
                    return Err(String::from("WGSL shader has unbalanced '}'"));
                }
            }
            _ => {}
        }
    }
    if depth != 0 {
        return Err(String::from("WGSL shader has unclosed '{'"));
    }
    Ok(())
}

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
    /// Creates a 2D particle emitter at `origin`.
    #[must_use]
    pub const fn new(
        origin: [f32; 2],
        rate_per_sec: f32,
        speed: f32,
        gravity_y: f32,
        lifetime_secs: f32,
    ) -> Self {
        Self {
            origin,
            rate_per_sec,
            speed,
            gravity_y,
            lifetime_secs,
        }
    }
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
    /// Creates a pre-allocated particle system capped at `max_particles`.
    #[must_use]
    pub fn new(emitter: ParticleEmitter, max_particles: u32, seed: u64) -> Self {
        let cap = (max_particles as usize).min(100_000);
        Self {
            emitter,
            max_particles,
            particles: Vec::with_capacity(cap),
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

    /// Advances all active particles and continuous emission by `dt_secs`.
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
        let to_emit = self.spawn_accum.floor() as u32;
        if to_emit > 0 {
            self.spawn_accum -= to_emit as f32;
            self.burst(to_emit);
        }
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
        let sz = if size_px.is_finite() && size_px > 0.0 {
            size_px
        } else {
            4.0
        };
        let half = sz * 0.5;
        let mut out = Vec::with_capacity(self.particles.len());
        for p in &self.particles {
            let fade = (1.0 - p.life_ratio()).clamp(0.0, 1.0);
            let alpha = (f32::from(*base_color.alpha()) * fade).round() as u8;
            if alpha == 0 {
                continue;
            }
            if let Some(bounds) =
                Rect::from_xywh(p.position[0] - half, p.position[1] - half, sz, sz)
            {
                let quad = Quad::new(bounds, Fill::Solid(Rgba::new(*base_color.color(), alpha)))
                    .rounded(half);
                out.push(PaintItem::with_all(node_id, 0, None, Primitive::Quad(quad)));
            }
        }
        out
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

/// Simple pinhole perspective 3D camera for [`SpatialView`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera3D {
    position: [f32; 3],
    fov_y_deg: f32,
    near: f32,
    far: f32,
}

impl Camera3D {
    /// Creates a perspective camera looking down the `-Z` axis from `position`.
    #[must_use]
    pub fn new(position: [f32; 3], fov_y_deg: f32, near: f32, far: f32) -> Self {
        Self {
            position,
            fov_y_deg: fov_y_deg.clamp(15.0, 140.0),
            near: near.max(0.01),
            far: far.max(near + 1.0),
        }
    }

    /// Projects a world-space 3D point onto viewport `[width, height]`, returning `([sx, sy], depth)`.
    #[must_use]
    pub fn project(&self, world: [f32; 3], viewport: [f32; 2]) -> Option<([f32; 2], f32)> {
        let dx = world[0] - self.position[0];
        let dy = world[1] - self.position[1];
        let depth = self.position[2] - world[2];
        if depth < self.near || depth > self.far || viewport[0] <= 0.0 || viewport[1] <= 0.0 {
            return None;
        }
        let half_rad = (self.fov_y_deg * 0.5).to_radians();
        let f = 1.0 / half_rad.tan();
        let aspect = viewport[0] / viewport[1];
        let ndc_x = (dx * f / aspect) / depth;
        let ndc_y = (dy * f) / depth;
        let sx = (ndc_x * 0.5 + 0.5) * viewport[0];
        let sy = (0.5 - ndc_y * 0.5) * viewport[1];
        Some(([sx, sy], depth))
    }
}

/// Positioned 3D child item hosted inside [`SpatialView`].
#[derive(Debug, Clone, PartialEq)]
pub struct Scene3DNode {
    id: String,
    position: [f32; 3],
    scale: f32,
}

impl Scene3DNode {
    /// Creates a 3D scene node.
    #[must_use]
    pub fn new(id: impl Into<String>, position: [f32; 3], scale: f32) -> Self {
        Self {
            id: id.into(),
            position,
            scale: scale.max(0.01),
        }
    }

    /// Node identifier.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }
}

/// Projected 2D screen-space proxy for one [`Scene3DNode`], sorted back-to-front for painter order.
#[derive(Debug, Clone, PartialEq)]
pub struct Projected3DNode {
    id: String,
    screen_pos: [f32; 2],
    depth: f32,
    projected_scale: f32,
}

impl Projected3DNode {
    /// Node identifier.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Projected screen `[x, y]` position.
    #[must_use]
    pub const fn screen_pos(&self) -> [f32; 2] {
        self.screen_pos
    }

    /// Positive camera distance (`depth`).
    #[must_use]
    pub const fn depth(&self) -> f32 {
        self.depth
    }

    /// Perspective-foreshortened visual scale.
    #[must_use]
    pub const fn projected_scale(&self) -> f32 {
        self.projected_scale
    }
}

/// Opt-in 3D spatial view container projecting children with [`Camera3D`] in back-to-front order.
#[derive(Debug, Clone)]
pub struct SpatialView {
    camera: Camera3D,
    children: Vec<Scene3DNode>,
}

impl SpatialView {
    /// Creates a spatial 3D container backed by `camera`.
    #[must_use]
    pub const fn new(camera: Camera3D, children: Vec<Scene3DNode>) -> Self {
        Self { camera, children }
    }

    /// Projects all visible 3D children into back-to-front painter order (`farthest` first).
    #[must_use]
    pub fn project_sorted(&self, viewport: [f32; 2]) -> Vec<Projected3DNode> {
        let mut out = Vec::with_capacity(self.children.len());
        for child in &self.children {
            if let Some((screen_pos, depth)) = self.camera.project(child.position, viewport) {
                out.push(Projected3DNode {
                    id: child.id.clone(),
                    screen_pos,
                    depth,
                    projected_scale: child.scale / depth.max(0.01),
                });
            }
        }
        out.sort_by(|a, b| b.depth.total_cmp(&a.depth));
        out
    }

    /// Projects depth-sorted 3D children into 2D screen-space [`PaintItem`] cards for GPU/CPU rendering.
    #[must_use]
    pub fn to_paint_items(
        &self,
        node_id: NodeId,
        viewport: [f32; 2],
        card_base_size: [f32; 2],
        color: Rgba,
    ) -> Vec<PaintItem> {
        self.project_sorted(viewport)
            .into_iter()
            .filter_map(|p| {
                let w = (card_base_size[0] * p.projected_scale).max(1.0);
                let h = (card_base_size[1] * p.projected_scale).max(1.0);
                let rect =
                    Rect::from_xywh(p.screen_pos[0] - w * 0.5, p.screen_pos[1] - h * 0.5, w, h)?;
                let quad = Quad::new(rect, Fill::Solid(color)).rounded(6.0);
                Some(PaintItem::with_all(node_id, 0, None, Primitive::Quad(quad)))
            })
            .collect()
    }
}
