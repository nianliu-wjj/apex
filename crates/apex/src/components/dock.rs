//! Rectangle-only Dock contracts, based on Viva 0.6.12 `components/dock.go`.
//! The workspace owns panels; callers own painting, input, and undocked-panel fallbacks.

use apex::core::{Point, Rect};

use crate::components::{DockArea, DockPanel};

/// Per-panel constraints used when a bounded workspace runs out of room.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct DockFit {
    minimum: f32,
    span: f32,
    keep: f32,
    rank: u8,
}

impl DockFit {
    /// Zero minimum fixes the preferred extent; lower ranks fit first, ties retain source order.
    /// Span is the minimum width requested by a panel in a top/bottom band. Keep reserves content
    /// width for a side panel or content height for a band panel. Invalid sizes become zero.
    #[must_use]
    pub fn new(minimum: f32, span: f32, keep: f32, rank: u8) -> Self {
        Self {
            minimum: nonnegative(minimum),
            span: nonnegative(span),
            keep: nonnegative(keep),
            rank,
        }
    }

    /// Least allowed extent; zero means the preferred extent.
    #[must_use]
    pub const fn minimum(self) -> f32 {
        self.minimum
    }
    /// Least requested width within a top/bottom band.
    #[must_use]
    pub const fn span(self) -> f32 {
        self.span
    }
    /// Minimum room to leave for the central content beside this panel.
    #[must_use]
    pub const fn keep(self) -> f32 {
        self.keep
    }
    /// Fitting priority: lower values win before higher values.
    #[must_use]
    pub const fn rank(self) -> u8 {
        self.rank
    }
}

/// One output slot, corresponding to a panel at the same workspace index.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct DockPlacement {
    docked: bool,
    panel: Option<Rect>,
    divider: Option<Rect>,
}

impl DockPlacement {
    /// Whether the panel fitted at its minimum. Floating panels are never docked.
    #[must_use]
    pub const fn docked(self) -> bool {
        self.docked
    }
    /// Positive-area panel rectangle. Zero-area geometry has no `Rect`.
    #[must_use]
    pub const fn panel(self) -> Option<Rect> {
        self.panel
    }
    /// Positive-area divider rectangle. A zero gap has no divider.
    #[must_use]
    pub const fn divider(self) -> Option<Rect> {
        self.divider
    }
}

/// Invalid caller storage or a workspace exceeding the fixed scratch capacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockLayoutError {
    /// The output slice must contain at least one slot per panel.
    OutputTooShort,
    /// One bounded layout supports up to sixteen registered panels.
    TooManyPanels,
}

impl std::fmt::Display for DockLayoutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::OutputTooShort => "Dock needs one output slot per panel",
            Self::TooManyPanels => "Dock supports at most sixteen panels",
        })
    }
}
impl std::error::Error for DockLayoutError {}

/// Fits left/right panels at full height, outermost first in source order. Bottom panels share
/// an equal-width band of their tallest fitted extent between the sides. Ranking only controls
/// fitting, never visual order. Extents shrink toward their minimum, then the panel is undocked.
///
/// Apex also preserves top panels in a separate equal-width band before fitting the bottom band.
/// Floating panels reserve no central space. `None` bounds clears placements and returns `None`.
/// Zero gaps/empty central space are represented by absent rectangles. This function allocates
/// nothing and leaves output unchanged on errors; unused trailing output slots are unchanged.
///
/// # Errors
/// Returns an error for insufficient output slots or more than sixteen registered panels.
pub fn layout_dock(
    bounds: Option<Rect>,
    min_content: [f32; 2],
    gap: f32,
    panels: &[DockPanel],
    out: &mut [DockPlacement],
) -> Result<Option<Rect>, DockLayoutError> {
    if out.len() < panels.len() {
        return Err(DockLayoutError::OutputTooShort);
    }
    if panels.len() > 16 {
        return Err(DockLayoutError::TooManyPanels);
    }
    let out = &mut out[..panels.len()];
    out.fill(DockPlacement::default());
    let Some(bounds) = bounds else {
        return Ok(None);
    };
    let [bx, by, br, bb] = bounds.edges();
    let [bw, bh] = bounds.size();
    let [min_width, min_height] = min_content.map(nonnegative);
    let gap = nonnegative(gap);
    let mut selected = [false; 16];
    let mut extents = [0.0; 16];
    let (mut left, mut right) = (0.0, 0.0);
    for _ in panels {
        let next = panels
            .iter()
            .enumerate()
            .filter(|(i, panel)| {
                !selected[*i] && matches!(panel.area(), DockArea::Left | DockArea::Right)
            })
            .min_by_key(|(i, panel)| (panel.fit().rank(), *i));
        let Some((i, panel)) = next else {
            break;
        };
        selected[i] = true;
        let room = bw - left - right - min_width.max(panel.fit().keep()) - gap;
        let extent = panel.extent().min(room);
        if extent <= 0.0 || extent < minimum(panel) {
            continue;
        }
        extents[i] = extent;
        out[i].docked = true;
        if *panel.area() == DockArea::Left {
            left += extent + gap;
        } else {
            right += extent + gap;
        }
    }
    let middle_width = (bw - left - right).max(0.0);
    let band_bounds = BandBounds {
        width: middle_width,
        height: bh,
        min_height,
        gap,
    };
    let (top_band, top_count) = fit_band(band_bounds, DockArea::Top, panels, out, &mut extents);
    let (bottom_band, bottom_count) = fit_band(
        BandBounds {
            height: bh - top_band,
            ..band_bounds
        },
        DockArea::Bottom,
        panels,
        out,
        &mut extents,
    );
    let mut x = bx;
    for (i, panel) in panels.iter().enumerate() {
        if !out[i].docked || *panel.area() != DockArea::Left {
            continue;
        }
        out[i].panel = Rect::from_xywh(x, by, extents[i], bh);
        out[i].divider = Rect::from_xywh(x + extents[i], by, gap, bh);
        x += extents[i] + gap;
    }
    x = br;
    for (i, panel) in panels.iter().enumerate() {
        if !out[i].docked || *panel.area() != DockArea::Right {
            continue;
        }
        out[i].panel = Rect::from_xywh(x - extents[i], by, extents[i], bh);
        out[i].divider = Rect::from_xywh(x - extents[i] - gap, by, gap, bh);
        x -= extents[i] + gap;
    }
    for (area, band, count) in [
        (DockArea::Top, top_band, top_count),
        (DockArea::Bottom, bottom_band, bottom_count),
    ] {
        if count == 0 {
            continue;
        }
        let height = band - gap;
        let share = (middle_width - (count - 1) as f32 * gap) / count as f32;
        x = bx + left;
        let (y, divider_y) = if area == DockArea::Top {
            (by, by + height)
        } else {
            (bb - height, bb - band)
        };
        for (i, panel) in panels.iter().enumerate() {
            if !out[i].docked || *panel.area() != area {
                continue;
            }
            out[i].panel = Rect::from_xywh(x, y, share, height);
            out[i].divider = Rect::from_xywh(x, divider_y, share, gap);
            x += share + gap;
        }
    }
    Ok(Rect::from_xywh(
        bx + left,
        by + top_band,
        middle_width,
        (bh - top_band - bottom_band).max(0.0),
    ))
}

#[derive(Clone, Copy)]
struct BandBounds {
    width: f32,
    height: f32,
    min_height: f32,
    gap: f32,
}

fn fit_band(
    bounds: BandBounds,
    area: DockArea,
    panels: &[DockPanel],
    out: &mut [DockPlacement],
    extents: &mut [f32; 16],
) -> (f32, usize) {
    let mut selected = [false; 16];
    let (mut band, mut count) = (0.0_f32, 0);
    for _ in panels {
        let next = panels
            .iter()
            .enumerate()
            .filter(|(i, panel)| !selected[*i] && *panel.area() == area)
            .min_by_key(|(i, panel)| (panel.fit().rank(), *i));
        let Some((i, panel)) = next else {
            break;
        };
        selected[i] = true;
        let extent = panel
            .extent()
            .min(bounds.height - bounds.min_height.max(panel.fit().keep()) - bounds.gap);
        if extent <= 0.0 || extent < minimum(panel) {
            continue;
        }
        let mut need = panel.fit().span();
        for (j, existing) in panels.iter().enumerate() {
            if out[j].docked && *existing.area() == area {
                need += existing.fit().span() + bounds.gap;
            }
        }
        if need > bounds.width {
            continue;
        }
        extents[i] = extent;
        out[i].docked = true;
        count += 1;
        band = band.max(extent + bounds.gap);
    }
    (band, count)
}

fn minimum(panel: &DockPanel) -> f32 {
    if panel.fit().minimum() > 0.0 {
        panel.fit().minimum().min(*panel.extent())
    } else {
        *panel.extent()
    }
}

fn nonnegative(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

/// Nearest left/right/bottom edge within `zone`, using half-open bounds. Side edges win ties.
/// Top remains an Apex layout extension and is not a Viva drop target. Invalid zones return none.
#[must_use]
pub fn dock_drop_at(bounds: Rect, pointer: Point, zone: f32) -> Option<DockArea> {
    if !bounds.contains(pointer) || !zone.is_finite() || zone < 0.0 {
        return None;
    }
    let [left, _, right, bottom] = bounds.edges();
    let (mut edge, mut nearest) = (DockArea::Left, *pointer.x() - f64::from(left));
    for (candidate, distance) in [
        (DockArea::Right, f64::from(right) - *pointer.x()),
        (DockArea::Bottom, f64::from(bottom) - *pointer.y()),
    ] {
        if distance < nearest {
            edge = candidate;
            nearest = distance;
        }
    }
    (nearest <= f64::from(zone)).then_some(edge)
}

/// 扩展版停靠投放区命中测试：支持全部四边（`Left`/`Right`/`Top`/`Bottom`）及中心浮动区（`Floating`）。
#[must_use]
pub fn dock_drop_at_all_edges(bounds: Rect, pointer: Point, zone: f32) -> Option<DockArea> {
    if !bounds.contains(pointer) || !zone.is_finite() || zone < 0.0 {
        return None;
    }
    let [left, top, right, bottom] = bounds.edges();
    let (mut edge, mut nearest) = (DockArea::Left, *pointer.x() - f64::from(left));
    for (candidate, distance) in [
        (DockArea::Right, f64::from(right) - *pointer.x()),
        (DockArea::Top, *pointer.y() - f64::from(top)),
        (DockArea::Bottom, f64::from(bottom) - *pointer.y()),
    ] {
        if distance < nearest {
            edge = candidate;
            nearest = distance;
        }
    }
    if nearest <= f64::from(zone) {
        Some(edge)
    } else {
        Some(DockArea::Floating)
    }
}

/// Preview of one panel docked alone, clamped to bounds. Nonpositive/invalid extents return none.
/// Top previews preserve the existing Apex edge; floating has no edge preview.
#[must_use]
pub fn dock_preview(bounds: Rect, edge: DockArea, extent: f32) -> Option<Rect> {
    if !extent.is_finite() || extent <= 0.0 {
        return None;
    }
    let [left, top, right, bottom] = bounds.edges();
    let [width, height] = bounds.size();
    match edge {
        DockArea::Left => Rect::from_xywh(left, top, extent.min(width), height),
        DockArea::Right => {
            Rect::from_xywh(right - extent.min(width), top, extent.min(width), height)
        }
        DockArea::Top => Rect::from_xywh(left, top, width, extent.min(height)),
        DockArea::Bottom => {
            Rect::from_xywh(left, bottom - extent.min(height), width, extent.min(height))
        }
        DockArea::Floating => None,
    }
}
