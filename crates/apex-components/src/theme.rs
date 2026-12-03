use apex_core::{Color, NodeId, Point, Rgba};

use crate::{Role, Ui};

/// Semantic colors resolved against the nearest theme in the mounted tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ColorToken {
    /// Window or grouping background.
    Canvas,
    /// Input surface.
    Surface,
    /// Ordinary text and input foreground.
    Text,
    /// Enabled action surface.
    Action,
    /// Action surface under the pointer.
    Hover,
    /// Action surface during a pointer press.
    Pressed,
    /// Foreground on an action surface.
    OnAction,
    /// Disabled control surface.
    Disabled,
    /// Disabled control foreground.
    OnDisabled,
    /// Focus and input-method decoration.
    Focus,
    /// Text selection background.
    Selection,
}

/// Inheritable color palette. Changing it invalidates paint, not layout or component state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub struct Theme([Color; ColorToken::Selection as usize + 1]);

impl Theme {
    /// Default light palette.
    pub const LIGHT: Self = Self([
        Color::rgb(235, 241, 248),
        Color::rgb(255, 255, 255),
        Color::rgb(28, 35, 47),
        Color::rgb(35, 88, 178),
        Color::rgb(28, 73, 155),
        Color::rgb(19, 52, 120),
        Color::rgb(255, 255, 255),
        Color::rgb(218, 225, 234),
        Color::rgb(75, 85, 100),
        Color::rgb(38, 104, 207),
        Color::rgb(176, 210, 247),
    ]);

    /// Dark palette with paired text and surface colors.
    pub const DARK: Self = Self([
        Color::rgb(22, 26, 34),
        Color::rgb(34, 40, 51),
        Color::rgb(233, 238, 247),
        Color::rgb(130, 180, 252),
        Color::rgb(160, 199, 253),
        Color::rgb(107, 158, 232),
        Color::rgb(16, 25, 43),
        Color::rgb(55, 63, 77),
        Color::rgb(168, 179, 194),
        Color::rgb(177, 212, 255),
        Color::rgb(53, 86, 140),
    ]);

    /// Returns a palette with one color replaced.
    pub const fn with(mut self, token: ColorToken, color: Color) -> Self {
        self.0[token as usize] = color;
        self
    }

    /// Resolves a token to its opaque sRGB color.
    #[must_use]
    pub const fn color(self, token: ColorToken) -> Color {
        self.0[token as usize]
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::LIGHT
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum ColorSource {
    Literal(Rgba),
    Token(ColorToken),
}

impl ColorSource {
    pub(crate) fn resolve(self, theme: Theme) -> Rgba {
        match self {
            Self::Literal(color) => color,
            Self::Token(token) => theme.color(token).into(),
        }
    }
}

#[derive(Default)]
pub(crate) struct PointerStyle {
    position: Option<Point>,
    pub(crate) capture: Option<NodeId>,
    pub(crate) hovered: Option<NodeId>,
    pub(crate) pressed: Option<NodeId>,
}

impl Ui {
    /// Changes the fallback palette for nodes without a subtree theme. Does not rerun builders.
    pub fn set_theme(&mut self, theme: Theme) {
        if self.theme != theme {
            self.theme = theme;
            self.invalidate_theme(self.root);
        }
    }

    /// Tracks the pointer and the original target of a held press. Returns whether a
    /// hover or pressed target changed. A pressed surface appears only over its origin.
    pub fn pointer_style(&mut self, position: Option<Point>, capture: Option<NodeId>) -> bool {
        self.pointer.position = position;
        self.pointer.capture = capture;
        self.refresh_pointer_style()
    }

    pub(crate) fn refresh_pointer_style(&mut self) -> bool {
        let hovered = self
            .pointer
            .position
            .and_then(|point| self.hit_test(point))
            .filter(|id| {
                self.nodes.get(id).is_some_and(|node| {
                    !node.disabled
                        && (node.role == Role::Button
                            || self
                                .tree_item(*id)
                                .is_some_and(|(_, expanded)| expanded.is_some()))
                })
            });
        let pressed = hovered.filter(|id| self.pointer.capture == Some(*id));
        if (self.pointer.hovered, self.pointer.pressed) == (hovered, pressed) {
            return false;
        }
        self.paint_dirty.extend(
            [self.pointer.hovered, self.pointer.pressed, hovered, pressed]
                .into_iter()
                .flatten()
                .filter(|id| self.nodes.contains_key(id)),
        );
        self.pointer.hovered = hovered;
        self.pointer.pressed = pressed;
        true
    }

    pub(crate) fn invalidate_theme(&mut self, root: NodeId) {
        let mut pending = vec![root];
        while let Some(id) = pending.pop() {
            let Some(node) = self.nodes.get(&id) else {
                continue;
            };
            if id != root && node.theme.is_some() {
                continue;
            }
            if node.label.is_some() || node.paint.background.is_some() {
                self.paint_dirty.insert(id);
            }
            pending.extend(node.children.iter().copied());
        }
    }

    pub(crate) fn theme_for(&self, id: NodeId) -> Theme {
        // shortcut: walk ancestors only when painting; cache effective themes if deep trees make it hot.
        let mut current = Some(id);
        while let Some(node) = current.and_then(|id| self.nodes.get(&id)) {
            if let Some(theme) = node.theme {
                return theme;
            }
            current = node.parent;
        }
        self.theme
    }
}
