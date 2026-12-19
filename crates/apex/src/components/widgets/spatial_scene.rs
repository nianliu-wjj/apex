use std::rc::Rc;

use apex::core::{Camera3D, Rect};
use apex::layout::style::Position;
use apex::layout::style_helpers::{auto, length, zero};

use crate::components::{ColorToken, Element, UiConfig};

/// A named viewport that projects live Apex elements as depth-sorted cards.
///
/// Projection runs on the CPU; both render backends paint the same clipped 2D view.
/// Rebuild with a new camera or positions to update the scene while keeping visible keyed children.
///
/// ```
/// use apex::components::{Element, UiConfig, widgets::SpatialScene};
/// use apex::core::Camera3D;
///
/// let camera = Camera3D::new([0.0, 0.0, 5.0], 60.0, 0.1, 100.0);
/// let view = SpatialScene::new("Workspace", camera, [240.0, 160.0])
///     .with_item("open", [0.0, 0.0, 1.0], [360.0, 160.0], Element::button("Open", || {}))
///     .view(&UiConfig::default());
/// ```
#[must_use]
pub struct SpatialScene {
    name: Rc<str>,
    camera: Camera3D,
    viewport: Option<Rect>,
    cards: Vec<(f32, Element)>,
}

impl SpatialScene {
    /// Creates a scene with a fixed viewport in logical pixels. Invalid extents yield an empty scene.
    pub fn new(name: impl Into<Rc<str>>, camera: Camera3D, viewport: [f32; 2]) -> Self {
        Self {
            name: name.into(),
            camera,
            viewport: Rect::from_xywh(0.0, 0.0, viewport[0], viewport[1]),
            cards: Vec::new(),
        }
    }

    /// Projects the card center and scales its logical size by inverse depth.
    /// The key must be unique in the scene. The card takes its outer size and position from the
    /// scene, and cards outside the viewport or the camera's depth range are not mounted.
    pub fn with_item(
        mut self,
        key: impl Into<Rc<str>>,
        position: [f32; 3],
        size_at_unit_depth: [f32; 2],
        element: Element,
    ) -> Self {
        let Some(viewport) = self.viewport else {
            return self;
        };
        let Some(([x, y], depth)) = self.camera.project(position, viewport.size()) else {
            return self;
        };
        let [width, height] = size_at_unit_depth.map(|extent| extent / depth);
        let Some(bounds) = Rect::from_xywh(x - width * 0.5, y - height * 0.5, width, height) else {
            return self;
        };
        if bounds.intersect(viewport).is_none() {
            return self;
        }
        let [left, top, ..] = bounds.edges();
        let mut card = element.key(key).width(width).height(height).clip(true);
        card.style.position = Position::Absolute;
        card.style.inset.left = length(left);
        card.style.inset.top = length(top);
        card.style.inset.right = auto();
        card.style.inset.bottom = auto();
        card.style.margin = zero();
        self.cards.push((depth, card));
        self
    }

    /// Produces a clipped semantic group with the nearest card painted and hit-tested on top.
    pub fn view(mut self, config: &UiConfig) -> Element {
        self.cards.sort_by(|a, b| b.0.total_cmp(&a.0));
        let [width, height] = self.viewport.map_or([0.0; 2], Rect::size);
        let mut view = Element::column(self.cards.into_iter().map(|(_, card)| card))
            .width(width)
            .height(height)
            .clip(true)
            .background_token(ColorToken::Canvas)
            .theme(config.theme());
        view.style.flex_shrink = 0.0;
        view.accessibility.get_or_insert_with(Box::default).label = Some(self.name);
        view
    }
}
