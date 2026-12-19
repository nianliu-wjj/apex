use std::rc::Rc;

use apex::scene::Bitmap;

use crate::components::{ColorToken, Element, Role};

/// A passive display for one already-decoded frame from a host, canvas or decoder.
/// Frames share immutable storage; use a reactive signal to publish replacements.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Surface {
    frame: Option<Bitmap>,
}

impl Surface {
    /// Replaces the current frame, or restores the themed placeholder with `None`.
    pub fn set_frame(&mut self, frame: Option<Bitmap>) {
        self.frame = frame;
    }

    /// Creates a fixed-size image slot with a caller-supplied accessible description.
    /// The frame is stretched to the content box. Transparent pixels show the placeholder.
    /// Choose dimensions matching the source aspect ratio to preserve it.
    pub fn view(&self, label: impl Into<Rc<str>>, [width, height]: [f32; 2]) -> Element {
        let mut element = Element::column([])
            .with_role(Role::Image)
            .accessibility_label(label)
            .width(width)
            .height(height)
            .background_token(ColorToken::Disabled)
            .clip(true);
        element.bitmap = self.frame.clone();
        element
    }
}
