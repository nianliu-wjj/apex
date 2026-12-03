use std::collections::HashMap;

use apex_core::{NodeId, PhysicalSize, Point, Rect};
use apex_layout::{AvailableSpace, Measurement, Size};
use apex_scene::{Node, Quad, Scene};
use apex_text::{TextStyle, TextSystem};

use crate::tree::Mounted;
use crate::{Ui, UiError};

#[derive(Default, Clone, Copy, PartialEq)]
pub(crate) struct Geometry {
    pub(crate) bounds: Option<Rect>,
    content: Option<Rect>,
}

impl Ui {
    /// Projects dirty layout and paint to the existing scene at the specified monitor scale.
    /// An unchanged view and viewport do not mutate the scene.
    /// # Errors
    /// Returns an error on invalid scale, layout failure or unavailable glyph resources.
    pub fn sync(
        &mut self,
        scene: &mut Scene,
        size: PhysicalSize,
        scale: f64,
    ) -> Result<(), UiError> {
        if !scale.is_finite() || scale <= 0.0 || !(scale as f32).is_normal() {
            return Err(UiError::Scale(scale));
        }
        if !size.is_drawable() {
            self.viewport = None;
            return Ok(());
        }
        let extent = logical_size(size, scale);
        let previous = self.viewport;
        let resized = previous.is_none_or(|(size, scale)| logical_size(size, scale) != extent);
        let scaled = previous.is_none_or(|(_, old_scale)| old_scale != scale);
        if resized || self.layout_dirty {
            self.layout(scene, extent)?;
        }
        if resized || scaled || self.layout_dirty || self.geometry_dirty {
            self.refresh_geometry(scale as f32, scaled)?;
            self.layout_dirty = false;
            self.geometry_dirty = false;
        }
        while let Some(id) = self.paint_dirty.first().copied() {
            let node = self.nodes.get_mut(&id).ok_or(UiError::Missing(id))?;
            paint(scene, &mut self.text, id, node, scale)?;
            self.paint_dirty.remove(&id);
            self.stats.painted += 1;
        }
        self.viewport = Some((size, scale));
        Ok(())
    }

    fn refresh_geometry(&mut self, scale: f32, scaled: bool) -> Result<(), UiError> {
        let mut stack = vec![(self.root, false)];
        while let Some((id, hidden)) = stack.pop() {
            let node = self.nodes.get_mut(&id).ok_or(UiError::Missing(id))?;
            let bounds = (!hidden)
                .then(|| self.layout.snapped_rect(id, scale))
                .flatten();
            let content = if bounds.is_some() && node.label.is_some() {
                self.layout.content_rect(id)
            } else {
                None
            };
            let geometry = Geometry { bounds, content };
            let visual = node.label.is_some() || node.paint.background.is_some() || node.paint.clip;
            if visual && (node.geometry != geometry || scaled && content.is_some()) {
                self.paint_dirty.insert(id);
            }
            node.geometry = geometry;
            let hide_children = hidden || node.paint.clip && bounds.is_none();
            stack.extend(node.children.iter().rev().map(|id| (*id, hide_children)));
        }
        Ok(())
    }

    fn layout(&mut self, scene: &Scene, extent: Size<f32>) -> Result<(), UiError> {
        if scene.get(self.root).is_none() {
            return Err(UiError::Missing(self.root));
        }
        let mut failed = None;
        let (nodes, text) = (&self.nodes, &mut self.text);
        self.layout.compute(
            extent.map(AvailableSpace::Definite),
            |id, known, available| match measure(nodes, text, id, known, available) {
                Ok(value) => value,
                Err(error) => {
                    if failed.is_none() {
                        failed = Some((id, error));
                    }
                    None
                }
            },
        )?;
        if let Some((id, error)) = failed {
            self.layout.invalidate(id)?;
            self.layout_dirty = true;
            return Err(error);
        }
        self.stats.layouts += 1;
        Ok(())
    }
}

fn logical_size(size: PhysicalSize, scale: f64) -> Size<f32> {
    Size {
        width: (f64::from(size.width) / scale) as f32,
        height: (f64::from(size.height) / scale) as f32,
    }
}

fn measure(
    nodes: &HashMap<NodeId, Mounted>,
    text: &mut TextSystem,
    id: NodeId,
    known: Size<Option<f32>>,
    available: Size<AvailableSpace>,
) -> Result<Option<Measurement>, UiError> {
    let node = nodes.get(&id).ok_or(UiError::Missing(id))?;
    let Some(label) = &node.label else {
        return Ok(None);
    };
    let wrap = known.width.or(match available.width {
        AvailableSpace::Definite(width) => Some(width.max(0.0)),
        AvailableSpace::MinContent => Some(0.0),
        AvailableSpace::MaxContent => None,
    });
    let shaped = text.shape(label, style(node), wrap)?;
    let [width, height] = shaped.size();
    Ok(Some(Measurement {
        size: Size {
            width: known.width.unwrap_or(width),
            height: known.height.unwrap_or(height),
        },
        baseline: shaped.first_baseline(),
    }))
}

fn paint(
    scene: &mut Scene,
    text: &mut TextSystem,
    id: NodeId,
    node: &mut Mounted,
    scale: f64,
) -> Result<(), UiError> {
    let geometry = node.geometry;
    let draw = geometry
        .bounds
        .zip(node.paint.background)
        .map(|(bounds, fill)| Quad::new(bounds, fill).rounded(node.paint.radius).into());
    let glyphs = match (geometry.content, &node.label) {
        (Some(content), Some(label)) => {
            let [left, top, ..] = content.edges();
            let [width, _] = content.size();
            let shaped = text.shape(label, style(node), Some(width))?;
            text.paint(
                &shaped,
                Point {
                    x: left.into(),
                    y: top.into(),
                },
                scale,
                node.paint.foreground,
            )?
        }
        _ => Vec::new(),
    };
    scene.update(
        id,
        Node {
            draw,
            clip: geometry
                .bounds
                .filter(|_| node.paint.clip || node.label.is_some()),
            ..Node::default()
        },
    )?;
    while node.glyphs.len() > glyphs.len() {
        if let Some(glyph) = node.glyphs.pop() {
            scene.remove(glyph)?;
        }
    }
    for (index, glyph) in glyphs.into_iter().enumerate() {
        let item = Node {
            draw: Some(glyph.into()),
            ..Node::default()
        };
        if let Some(&id) = node.glyphs.get(index) {
            scene.update(id, item)?;
        } else {
            node.glyphs.push(scene.insert(Some(id), item)?);
        }
    }
    Ok(())
}

fn style(node: &Mounted) -> TextStyle<'_> {
    TextStyle {
        size: node.font_size,
        family: node.font_family.as_deref(),
        ..TextStyle::default()
    }
}
