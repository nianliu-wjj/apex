use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;

use apex_core::NodeId;
use apex_layout::Size;
use apex_layout::style::Overflow;
use apex_scene::Scene;

use crate::tree::validate;
use crate::{Element, Role, Ui, UiError};

const MAX_ROWS: usize = 10_000_000;
const MAX_MOUNTED: usize = 1024;
const OVERSCAN: usize = 4;
const LAYOUT_PASSES: usize = 16;

type BuildRow = dyn Fn(usize) -> Element;

pub(crate) struct Rows {
    count: usize,
    height: f32,
    build: Rc<BuildRow>,
    range: Option<Range<usize>>,
}

impl Rows {
    pub(crate) fn origin(&self) -> f64 {
        self.range
            .as_ref()
            .map_or(0.0, |range| self.edge(range.start))
    }

    fn edge(&self, row: usize) -> f64 {
        row as f64 * f64::from(self.height)
    }

    fn visible(&self, offset: f64, viewport: f64) -> Range<usize> {
        if viewport <= 0.0 || self.count == 0 {
            return 0..0;
        }
        let height = f64::from(self.height);
        let first = (offset / height).floor() as usize;
        let end = ((offset + viewport) / height).ceil() as usize;
        first.saturating_sub(OVERSCAN)..end.saturating_add(OVERSCAN).min(self.count)
    }
}

impl Element {
    /// Creates a vertical virtual list with a fixed row height and a lazy row builder.
    /// Give it a definite viewport height via [`Self::height`] or a constrained layout.
    /// Rows keep identity by explicit key, falling back to their source index. Rows
    /// outside the overscan window are unmounted, so persist important state above them.
    /// # Errors
    /// Returns an error for more than ten million rows or heights outside 1..=1,000,000 logical pixels.
    pub fn virtual_list(
        count: usize,
        row_height: f32,
        row: impl Fn(usize) -> Element + 'static,
    ) -> Result<Self, UiError> {
        if count > MAX_ROWS || !(1.0..=1_000_000.0).contains(&row_height) {
            return Err(UiError::VirtualDimensions { count, row_height });
        }
        let mut viewport = Self::column([]);
        viewport.role = Role::VirtualList;
        viewport.style.overflow.y = Overflow::Scroll;
        viewport.rows = Some(Box::new(Rows {
            count,
            height: row_height,
            build: Rc::new(row),
            range: None,
        }));
        Ok(viewport)
    }
}

impl Ui {
    /// Total number of source rows in a mounted virtual list.
    #[must_use]
    pub fn list_size(&self, id: NodeId) -> Option<usize> {
        Some(self.nodes.get(&id)?.rows.as_ref()?.count)
    }

    /// A mounted virtual row's one-based source position and the total list length.
    #[must_use]
    pub fn list_item_position(&self, id: NodeId) -> Option<(usize, usize)> {
        let row = self.nodes.get(&id)?;
        if row.role != Role::ListItem {
            return None;
        }
        let list = self.nodes.get(&row.parent?)?;
        let rows = list.rows.as_ref()?;
        let slot = list.children.iter().position(|child| *child == id)?;
        Some((rows.range.as_ref()?.start + slot + 1, rows.count))
    }

    pub(crate) fn layout_virtual_lists(
        &mut self,
        scene: &mut Scene,
        extent: Size<f32>,
    ) -> Result<(), UiError> {
        for _ in 0..LAYOUT_PASSES {
            let mut rebuilt = false;
            for id in self.virtual_lists.iter().copied().collect::<Vec<_>>() {
                if self.virtual_window(scene, id)? {
                    rebuilt = true;
                }
            }
            if !rebuilt {
                return Ok(());
            }
            if self.layout_dirty {
                self.layout(scene, extent)?;
            }
        }
        Err(UiError::VirtualLayoutBudget)
    }

    fn virtual_window(&mut self, scene: &mut Scene, id: NodeId) -> Result<bool, UiError> {
        let Some(node) = self.nodes.get_mut(&id) else {
            return Ok(false);
        };
        let Some(rows) = node.rows.as_mut() else {
            return Ok(false);
        };
        let viewport = self
            .layout
            .content_rect(id)
            .map_or(0.0, |rect| f64::from(rect.size()[1]));
        node.scroll.max = (rows.edge(rows.count) - viewport).max(0.0);
        node.scroll.offset = node.scroll.offset.min(node.scroll.max);
        let range = rows.visible(node.scroll.offset, viewport);
        if rows.range.as_ref() == Some(&range) {
            return Ok(false);
        }
        if range.len() > MAX_MOUNTED {
            return Err(UiError::VirtualWindowLimit);
        }
        let build = Rc::clone(&rows.build);
        let (height, depth) = (rows.height, node.depth + 1);
        let mut children = Vec::with_capacity(range.len());
        let mut keys = HashSet::with_capacity(range.len());
        for index in range.clone() {
            let mut row = build(index);
            let key = row
                .key
                .take()
                .map_or_else(|| format!("i:{index}"), |key| format!("k:{key}"));
            if !keys.insert(key.clone()) {
                return Err(UiError::DuplicateKey(key));
            }
            let mut wrapper = Element::column([row]).height(height).clip(true).key(key);
            wrapper.role = Role::ListItem;
            wrapper.style.flex_shrink = 0.0;
            validate(&wrapper, depth)?;
            children.push(wrapper);
        }
        self.reconcile(scene, id, children)?;
        if let Some(rows) = self.nodes.get_mut(&id).and_then(|node| node.rows.as_mut()) {
            rows.range = Some(range);
        }
        Ok(true)
    }
}
