//! Pure transform modifiers constraining drag displacement (axis lock, grid snap, parent bounds).

use apex::core::{Point, Rect};

/// Transform constraint applied in order to raw drag displacement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DragModifier {
    /// Lock movement to the horizontal axis (`dy = 0`).
    AxisLockX,
    /// Lock movement to the vertical axis (`dx = 0`).
    AxisLockY,
    /// Quantize both displacement axes to multiples of `grid_px`.
    SnapGrid(f32),
    /// Clamp the translated source rectangle within `container` bounds.
    RestrictToBounds(Rect),
}

/// Applies all `modifiers` sequentially to `raw_delta` relative to `source_rect`.
#[must_use]
pub fn apply_modifiers(mut delta: Point, source_rect: Rect, modifiers: &[DragModifier]) -> Point {
    let [sl, st, sr, sb] = source_rect.edges();
    for &modifier in modifiers {
        match modifier {
            DragModifier::AxisLockX => delta.set_y(0.0),
            DragModifier::AxisLockY => delta.set_x(0.0),
            DragModifier::SnapGrid(step) if step.is_finite() && step > 0.0 => {
                let s = f64::from(step);
                delta.set_x((*delta.x() / s).round() * s);
                delta.set_y((*delta.y() / s).round() * s);
            }
            DragModifier::SnapGrid(_) => {}
            DragModifier::RestrictToBounds(bounds) => {
                let [bl, bt, br, bb] = bounds.edges();
                let min_dx = f64::from(bl - sl);
                let max_dx = f64::from(br - sr).max(min_dx);
                let min_dy = f64::from(bt - st);
                let max_dy = f64::from(bb - sb).max(min_dy);
                delta.set_x(delta.x().clamp(min_dx, max_dx));
                delta.set_y(delta.y().clamp(min_dy, max_dy));
            }
        }
    }
    delta
}
