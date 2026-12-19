//! Analytic SDF `ShadowQuad` primitive, bounded `RenderGraph` / `LayerSpec` offscreen pass
//! compilation (max 8 offscreen layers, blur <= 32), and `SubsurfaceHost` hole/input routing.

use crate::core::{Point, Rect, Rgba};

use crate::scene::{BlendMode, Fill, Quad};

/// Maximum concurrent offscreen compositing layers allowed per frame before degrading to painted fallback.
pub const MAX_OFFSCREEN_LAYERS: usize = 8;

/// Maximum backdrop blur radius in logical pixels before clamping.
pub const MAX_BACKDROP_BLUR_RADIUS: f32 = 32.0;

/// Analytic signed-distance rounded-box drop shadow primitive supporting per-box or per-corner
/// radii (`[tl, tr, br, bl]`), outer or inner (`inset`) mode, blur (`0..=64`), positive/negative
/// spread, offset, and exact 3-sigma damage expansion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowQuad {
    rect: Rect,
    radius: f32,
    corners: Option<[f32; 4]>,
    blur: f32,
    spread: f32,
    offset: [f32; 2],
    color: Rgba,
    inset: bool,
}

impl ShadowQuad {
    /// Creates an unblurred, unspread outer shadow anchored directly behind `rect`.
    #[must_use]
    pub const fn new(rect: Rect, color: Rgba) -> Self {
        Self {
            rect,
            radius: 0.0,
            corners: None,
            blur: 0.0,
            spread: 0.0,
            offset: [0.0, 0.0],
            color,
            inset: false,
        }
    }

    /// Sets uniform logical corner radius clamped to half the shorter side.
    #[must_use]
    pub fn with_radius(mut self, radius: f32) -> Self {
        let [w, h] = self.rect.size();
        self.radius = if radius.is_finite() {
            radius.clamp(0.0, w.min(h) * 0.5)
        } else {
            0.0
        };
        self.corners = None;
        self
    }

    /// Sets per-corner logical radii `[top_left, top_right, bottom_right, bottom_left]`.
    #[must_use]
    pub fn with_corners(mut self, corners: [f32; 4]) -> Self {
        let [w, h] = self.rect.size();
        let limit = w.min(h) * 0.5;
        let sanitized = corners.map(|r| {
            if r.is_finite() {
                r.clamp(0.0, limit)
            } else {
                0.0
            }
        });
        self.corners = Some(sanitized);
        self.radius = sanitized[0];
        self
    }

    /// Enables or disables analytical inset (inner) shadow mode (`inset-shadow-*`).
    #[must_use]
    pub const fn with_inset(mut self, inset: bool) -> Self {
        self.inset = inset;
        self
    }

    /// Sets Gaussian-like analytic blur radius clamped to `0.0..=64.0`.
    #[must_use]
    pub fn with_blur(mut self, blur: f32) -> Self {
        self.blur = if blur.is_finite() {
            blur.clamp(0.0, 64.0)
        } else {
            0.0
        };
        self
    }

    /// Sets positive or negative spread expansion in logical pixels.
    #[must_use]
    pub fn with_spread(mut self, spread: f32) -> Self {
        self.spread = if spread.is_finite() {
            spread.clamp(-64.0, 64.0)
        } else {
            0.0
        };
        self
    }

    /// Sets `[dx, dy]` logical offset relative to the casting box.
    #[must_use]
    pub fn with_offset(mut self, offset: [f32; 2]) -> Self {
        let dx = if offset[0].is_finite() {
            offset[0]
        } else {
            0.0
        };
        let dy = if offset[1].is_finite() {
            offset[1]
        } else {
            0.0
        };
        self.offset = [dx, dy];
        self
    }

    /// Casting box rectangle.
    #[must_use]
    pub const fn rect(self) -> Rect {
        self.rect
    }

    /// Corner radius in logical pixels.
    #[must_use]
    pub const fn radius(self) -> f32 {
        self.radius
    }

    /// Blur radius (`0.0..=64.0`).
    #[must_use]
    pub const fn blur(self) -> f32 {
        self.blur
    }

    /// Spread expansion in logical pixels.
    #[must_use]
    pub const fn spread(self) -> f32 {
        self.spread
    }

    /// Shadow offset `[dx, dy]`.
    #[must_use]
    pub const fn offset(self) -> [f32; 2] {
        self.offset
    }

    /// Shadow RGBA color.
    #[must_use]
    pub const fn color(self) -> Rgba {
        self.color
    }

    /// Whether this shadow renders inside the casting box (inset shadow).
    #[must_use]
    pub const fn is_inset(self) -> bool {
        self.inset
    }

    /// Effective per-corner radii `[top_left, top_right, bottom_right, bottom_left]` adjusted for
    /// outer shadow spread.
    #[must_use]
    pub fn effective_corners(self) -> [f32; 4] {
        let base = self.corners.unwrap_or([self.radius; 4]);
        if self.inset {
            base
        } else {
            base.map(|r| (r + self.spread).max(0.0))
        }
    }

    /// Core spread-adjusted shadow box before outward blur falloff.
    #[must_use]
    pub fn core_bounds(self) -> Rect {
        let [l, t, r, b] = self.rect.edges();
        let [dx, dy] = self.offset;
        Rect::from_edges(
            l + dx - self.spread,
            t + dy - self.spread,
            r + dx + self.spread,
            b + dy + self.spread,
        )
        .unwrap_or(self.rect)
    }

    /// Full 3-sigma expanded damage/visibility bounds covering offset, spread, and `blur * 3.0`.
    #[must_use]
    pub fn expanded_bounds(self) -> Rect {
        let [l, t, r, b] = self.rect.edges();
        let [dx, dy] = self.offset;
        let pad = (self.spread + self.blur * 3.0).max(0.0);
        Rect::from_edges(l + dx - pad, t + dy - pad, r + dx + pad, b + dy + pad)
            .unwrap_or(self.rect)
    }

    /// Lowers this shadow into an equivalent analytic feathered [`Quad`] for single-draw GPU batching.
    #[must_use]
    pub fn to_analytic_quad(self) -> Quad {
        let core = self.core_bounds();
        let eff_radius = (self.radius + self.spread).max(0.0);
        Quad::new(core, Fill::Solid(self.color))
            .rounded(eff_radius)
            .feathered(self.blur.max(0.0))
    }
}

/// Compositing specification for one isolated offscreen render pass.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerSpec {
    opacity: f32,
    blend: BlendMode,
    backdrop_blur: f32,
    clip: Option<Rect>,
}

impl Default for LayerSpec {
    fn default() -> Self {
        Self::new()
    }
}

impl LayerSpec {
    /// Creates an opaque normal-blend layer specification.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            opacity: 1.0,
            blend: BlendMode::Normal,
            backdrop_blur: 0.0,
            clip: None,
        }
    }

    /// Sets group opacity clamped to `0.0..=1.0`.
    #[must_use]
    pub fn with_opacity(mut self, opacity: f32) -> Self {
        self.opacity = if opacity.is_finite() {
            opacity.clamp(0.0, 1.0)
        } else {
            1.0
        };
        self
    }

    /// Sets the [`BlendMode`].
    #[must_use]
    pub const fn with_blend(mut self, blend: BlendMode) -> Self {
        self.blend = blend;
        self
    }

    /// Sets backdrop blur radius clamped to `0.0..=MAX_BACKDROP_BLUR_RADIUS` (32px).
    #[must_use]
    pub fn with_backdrop_blur(mut self, radius: f32) -> Self {
        self.backdrop_blur = if radius.is_finite() {
            radius.clamp(0.0, MAX_BACKDROP_BLUR_RADIUS)
        } else {
            0.0
        };
        self
    }

    /// Sets optional layer clip rectangle.
    #[must_use]
    pub const fn with_clip(mut self, clip: Option<Rect>) -> Self {
        self.clip = clip;
        self
    }

    /// Effective group opacity.
    #[must_use]
    pub const fn opacity(self) -> f32 {
        self.opacity
    }

    /// Effective blend mode.
    #[must_use]
    pub const fn blend(self) -> BlendMode {
        self.blend
    }

    /// Effective clamped backdrop blur radius (`<= 32.0`).
    #[must_use]
    pub const fn backdrop_blur(self) -> f32 {
        self.backdrop_blur
    }

    /// Effective layer clip rectangle.
    #[must_use]
    pub const fn clip(self) -> Option<Rect> {
        self.clip
    }
}

/// Ordered render pass operation compiled into a [`RenderGraph`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RenderPassOp {
    /// Main inline scene pass.
    Scene,
    /// Isolated offscreen compositing layer pass.
    Layer {
        /// Stable layer identifier.
        id: u64,
        /// Layer compositing spec.
        spec: LayerSpec,
    },
    /// Half-resolution Kawase/Gaussian backdrop blur pass.
    Blur {
        /// Stable layer identifier.
        id: u64,
        /// Clamped blur radius (`<= 32.0`).
        radius: f32,
    },
}

/// Per-frame compositing pass graph enforcing hard caps (<= 8 offscreen layers, blur <= 32px)
/// and recording automatic fallbacks to painted material when exceeded.
#[derive(Debug, Default, Clone)]
pub struct RenderGraph {
    passes: Vec<RenderPassOp>,
    active_offscreen: usize,
    degraded: usize,
    max_blur_seen: f32,
}

impl RenderGraph {
    /// Creates a new render graph starting with the root scene pass.
    #[must_use]
    pub fn new() -> Self {
        Self {
            passes: vec![RenderPassOp::Scene],
            active_offscreen: 0,
            degraded: 0,
            max_blur_seen: 0.0,
        }
    }

    /// Schedules an offscreen layer pass; layers beyond [`MAX_OFFSCREEN_LAYERS`] degrade cleanly to
    /// inline painted material without failing the frame.
    pub fn push_layer(&mut self, id: u64, spec: LayerSpec) -> bool {
        let clamped_blur = spec.backdrop_blur.clamp(0.0, MAX_BACKDROP_BLUR_RADIUS);
        let safe_spec = spec.with_backdrop_blur(clamped_blur);
        if self.active_offscreen >= MAX_OFFSCREEN_LAYERS {
            self.degraded += 1;
            return false;
        }
        self.active_offscreen += 1;
        if clamped_blur > 0.0 {
            self.max_blur_seen = self.max_blur_seen.max(clamped_blur);
            self.passes.push(RenderPassOp::Blur {
                id,
                radius: clamped_blur,
            });
        }
        self.passes.push(RenderPassOp::Layer {
            id,
            spec: safe_spec,
        });
        true
    }

    /// Scheduled pass sequence.
    #[must_use]
    pub fn passes(&self) -> &[RenderPassOp] {
        &self.passes
    }

    /// Count of admitted offscreen layers (`<= 8`).
    #[must_use]
    pub const fn active_offscreen_layers(&self) -> usize {
        self.active_offscreen
    }

    /// Count of layers automatically degraded due to budget saturation.
    #[must_use]
    pub const fn degraded_layer_count(&self) -> usize {
        self.degraded
    }

    /// Maximum clamped blur radius recorded across all blur passes (`<= 32.0`).
    #[must_use]
    pub const fn max_blur_radius_seen(&self) -> f32 {
        self.max_blur_seen
    }
}

/// Kind of native platform child surface hosted inside an Apex GPU window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubsurfaceKind {
    /// Embedded platform WebView surface.
    WebView,
    /// Hardware video playback layer.
    Video,
    /// Native PDF view layer.
    Pdf,
    /// Arbitrary platform native view.
    NativeView,
}

/// Event arbitration policy when pointer/keyboard events hit a [`Subsurface`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubsurfaceInputPolicy {
    /// Native child surface receives input first.
    NativeFirst,
    /// Apex host UI receives input first (e.g., overlay menus on top).
    HostFirst,
}

/// Native child surface descriptor carrying bounds, clip, kind, and input policy.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Subsurface {
    id: u64,
    rect: Rect,
    clip: Rect,
    kind: SubsurfaceKind,
    input: SubsurfaceInputPolicy,
}

impl Subsurface {
    /// Creates a subsurface descriptor.
    #[must_use]
    pub const fn new(
        id: u64,
        rect: Rect,
        clip: Rect,
        kind: SubsurfaceKind,
        input: SubsurfaceInputPolicy,
    ) -> Self {
        Self {
            id,
            rect,
            clip,
            kind,
            input,
        }
    }

    /// Stable surface identifier.
    #[must_use]
    pub const fn id(self) -> u64 {
        self.id
    }

    /// Visible clipped hole rectangle punched out of GPU scene rendering.
    #[must_use]
    pub fn visible_hole(self) -> Option<Rect> {
        self.rect.intersect(self.clip)
    }

    /// Input routing priority.
    #[must_use]
    pub const fn input_policy(self) -> SubsurfaceInputPolicy {
        self.input
    }

    /// Subsurface kind.
    #[must_use]
    pub const fn kind(self) -> SubsurfaceKind {
        self.kind
    }
}

/// Manages z-ordered native child subsurfaces, transparent scene cutout holes, and topmost hit routing.
#[derive(Debug, Default, Clone)]
pub struct SubsurfaceHost {
    surfaces: Vec<Subsurface>,
}

impl SubsurfaceHost {
    /// Creates an empty subsurface host.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Mounts or updates `surface` on top of existing z-order and returns its id.
    pub fn mount(&mut self, surface: Subsurface) -> u64 {
        let id = surface.id;
        self.surfaces.retain(|s| s.id != id);
        self.surfaces.push(surface);
        id
    }

    /// Unmounts `id`.
    pub fn unmount(&mut self, id: u64) -> bool {
        let before = self.surfaces.len();
        self.surfaces.retain(|s| s.id != id);
        self.surfaces.len() != before
    }

    /// Returns transparent hole rectangles that the main GPU renderer must skip/punch out.
    #[must_use]
    pub fn hole_rects(&self) -> Vec<Rect> {
        self.surfaces
            .iter()
            .filter_map(|s| s.visible_hole())
            .collect()
    }

    /// Hit-tests `point` from topmost z-order downward and returns the winning surface id.
    #[must_use]
    pub fn hit_test(&self, point: Point) -> Option<u64> {
        self.surfaces.iter().rev().find_map(|s| {
            let hole = s.visible_hole()?;
            hole.contains(point).then_some(s.id)
        })
    }
}
