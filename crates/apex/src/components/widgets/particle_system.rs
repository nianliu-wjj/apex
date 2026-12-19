use std::time::{Duration, Instant};

use apex::core::{NodeId, Rect, Rgba};
use apex::scene::{ParticleSystem as Simulation, Scene};

use crate::components::{ColorToken, Element, Role, Ui, UiError};

pub use apex::scene::ParticleEmitter;

const FRAME: Duration = Duration::from_nanos(16_666_667);

/// Opt-in, non-interactive particle view. Simulation is retained across keyed rebuilds with
/// identical settings. Reduced motion and clipping pause the effect without queueing missed frames.
///
/// ```
/// use apex::components::widgets::{ParticleEmitter, ParticleSystem};
///
/// let emitter = ParticleEmitter::new([100.0, 60.0], 30.0, 25.0, 35.0, 0.8);
/// let view = ParticleSystem::new(emitter, 128, 42).with_burst(20).view(200.0, 120.0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct ParticleSystem {
    emitter: ParticleEmitter,
    max_particles: u32,
    seed: u64,
    burst: u32,
}

impl ParticleSystem {
    /// Configures an emitter in view-local logical pixels and a deterministic seed.
    /// The simulation clamps the allocation budget to 100,000 particles.
    pub const fn new(emitter: ParticleEmitter, max_particles: u32, seed: u64) -> Self {
        Self {
            emitter,
            max_particles,
            seed,
            burst: 0,
        }
    }

    /// Emits `count` particles on first visible mount, limited by the simulation budget.
    pub const fn with_burst(mut self, count: u32) -> Self {
        self.burst = count;
        self
    }

    /// Mounts a clipped presentation layer with 4-logical-pixel dots using the current Action color.
    pub fn view(self, width: f32, height: f32) -> Element {
        let mut view = Element::column([])
            .width(width)
            .height(height)
            .with_role(Role::Presentation);
        view.particle_system = Some(Box::new(self));
        view
    }
}

pub(crate) struct ParticleTrack {
    spec: ParticleSystem,
    system: Simulation,
    started: bool,
    last: Option<Instant>,
    projected: Option<(Rect, Rgba)>,
}

impl ParticleTrack {
    fn new(spec: ParticleSystem) -> Self {
        Self {
            system: Simulation::new(spec.emitter, spec.max_particles, spec.seed),
            spec,
            started: false,
            last: None,
            projected: None,
        }
    }

    fn sample(
        &mut self,
        scene: &mut Scene,
        id: NodeId,
        now: Instant,
        projected: Option<(Rect, Rgba)>,
    ) -> Result<Option<Instant>, UiError> {
        let Some((bounds, color)) = projected else {
            self.last = None;
            if self.projected.take().is_some() {
                scene.set_quads(id, None, [])?;
            }
            return Ok(None);
        };
        let mut dirty = self.projected != projected;
        if !self.started {
            self.system.burst(self.spec.burst);
            self.started = true;
            dirty = true;
        }
        if self.system.is_active() {
            let last = self.last.get_or_insert(now);
            let elapsed = now.saturating_duration_since(*last);
            if elapsed >= FRAME {
                let had_particles = self.system.active_count() != 0;
                self.system.step(elapsed.as_secs_f32());
                dirty |= had_particles || self.system.active_count() != 0;
                *last = now;
            }
        }
        if dirty {
            let [x, y, ..] = bounds.edges();
            scene.set_quads(id, Some(bounds), self.system.quads([x, y], color, 4.0))?;
            self.projected = projected;
        }
        if !self.system.is_active() {
            self.last = None;
        }
        Ok(self.last.and_then(|last| last.checked_add(FRAME)))
    }
}

impl Ui {
    pub(crate) fn set_particle_system(
        &mut self,
        scene: &mut Scene,
        id: NodeId,
        spec: Option<ParticleSystem>,
    ) -> Result<(), UiError> {
        if self.particle_tracks.get(&id).map(|track| track.spec) == spec {
            return Ok(());
        }
        if self.particle_tracks.remove(&id).is_some() {
            scene.set_quads(id, None, [])?;
        }
        if let Some(spec) = spec {
            self.particle_tracks.insert(id, ParticleTrack::new(spec));
        }
        Ok(())
    }

    pub(crate) fn pause_particle_systems(&mut self) {
        self.particle_deadline = None;
        for track in self.particle_tracks.values_mut() {
            track.last = None;
        }
    }

    pub(crate) fn sample_particle_systems(
        &mut self,
        scene: &mut Scene,
        now: Instant,
    ) -> Result<(), UiError> {
        self.particle_deadline = None;
        let mut tracks = std::mem::take(&mut self.particle_tracks);
        let result = tracks.iter_mut().try_for_each(|(&id, track)| {
            let projection =
                if !self.preferences.reduced_motion() && self.visible_bounds(id).is_some() {
                    self.bounds(id)
                        .map(|bounds| (bounds, self.theme_for(id).color(ColorToken::Action).into()))
                } else {
                    None
                };
            if let Some(next) = track.sample(scene, id, now, projection)? {
                self.particle_deadline =
                    Some(self.particle_deadline.map_or(next, |at| at.min(next)));
            }
            Ok(())
        });
        self.particle_tracks = tracks;
        result
    }
}
