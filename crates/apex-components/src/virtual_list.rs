use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;

use apex_core::NodeId;
use apex_layout::Size;
use apex_layout::style::Overflow;
use apex_layout::style_helpers::length;
use apex_scene::Scene;
use apex_virtual::SizeTable;

use crate::tree::validate;
use crate::{Element, Role, Ui, UiError};

pub(crate) const MAX_ROWS: usize = 10_000_000;
const MAX_MOUNTED: usize = 1024;
const OVERSCAN: usize = 4;
const LAYOUT_PASSES: usize = 16;

type BuildRow = dyn Fn(usize) -> Element;

struct Window {
    id: NodeId,
    range: Range<usize>,
    build: Rc<BuildRow>,
}

pub(crate) struct Rows {
    count: usize,
    height: f32,
    dynamic: bool,
    sizes: Option<SizeTable>,
    build: Rc<BuildRow>,
    pub(crate) range: Option<Range<usize>>,
}

impl Rows {
    pub(crate) fn origin(&self) -> f64 {
        self.range
            .as_ref()
            .map_or(0.0, |range| self.edge(range.start))
    }

    pub(crate) fn reuse_measurements(&mut self, previous: &mut Self) {
        if self.dynamic && self.count == previous.count && self.height == previous.height {
            self.sizes = previous.sizes.take();
        }
    }

    pub(crate) fn edge(&self, row: usize) -> f64 {
        self.sizes
            .as_ref()
            .and_then(|sizes| sizes.offset_of(row))
            .unwrap_or_else(|| row as f64 * f64::from(self.height))
    }

    fn visible(&self, offset: f64, viewport: f64) -> Range<usize> {
        if let Some(sizes) = &self.sizes {
            return sizes.visible_range(offset, viewport, OVERSCAN);
        }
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
        Self::virtual_rows(count, row_height, false, row)
    }

    /// Creates a vertical virtual list that measures mounted rows after layout.
    /// Give it a definite viewport height. Unmeasured rows use `estimate`; a
    /// measurement keeps the leading visible row and its intra-row offset stable.
    /// Use a different list key when replacing or reordering the source so old
    /// measurements (indexed by source position) are not applied to new items.
    /// Put spacing inside the row rather than between mounted items.
    ///
    /// ```
    /// use apex_components::{Element, UiError};
    /// # fn main() -> Result<(), UiError> {
    /// let list = Element::virtual_list_dynamic(100_000, 24.0, |row| {
    ///     Element::text(format!("Record {}", row + 1)).padding((row % 3) as f32 * 4.0)
    /// })?.height(120.0);
    /// # let _ = list;
    /// # Ok(())
    /// # }
    /// ```
    /// # Errors
    /// Rejects invalid dimensions just like [`Self::virtual_list`]. The height index
    /// is allocated on layout, which can also reject rows larger than 1,000,000 px.
    pub fn virtual_list_dynamic(
        count: usize,
        estimate: f32,
        row: impl Fn(usize) -> Element + 'static,
    ) -> Result<Self, UiError> {
        Self::virtual_rows(count, estimate, true, row)
    }

    fn virtual_rows(
        count: usize,
        row_height: f32,
        dynamic: bool,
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
            dynamic,
            sizes: None,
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
        self.virtual_row_position(id)
    }

    pub(crate) fn virtual_row_position(&self, id: NodeId) -> Option<(usize, usize)> {
        let list = self.nodes.get(&self.nodes.get(&id)?.parent?)?;
        let rows = list.rows.as_ref()?;
        let slot = list.children.iter().position(|child| *child == id)?;
        Some((rows.range.as_ref()?.start + slot + 1, rows.count))
    }

    pub(crate) fn layout_virtual_lists(
        &mut self,
        scene: &mut Scene,
        extent: Size<f32>,
        mut reflow: bool,
    ) -> Result<(), UiError> {
        let mut windows = Vec::new();
        for _ in 0..LAYOUT_PASSES {
            // Reconciliation invalidates layout for every list, not just the changed one.
            for id in self.virtual_lists.iter().copied().collect::<Vec<_>>() {
                if let Some(window) = self.virtual_window(id, reflow)? {
                    windows.push(window);
                }
            }
            if windows.is_empty() {
                return Ok(());
            }
            for window in windows.drain(..) {
                self.mount_window(scene, window)?;
            }
            reflow = self.layout_dirty;
            if reflow {
                self.layout(scene, extent)?;
            }
        }
        Err(UiError::VirtualLayoutBudget)
    }

    fn virtual_window(&mut self, id: NodeId, reflow: bool) -> Result<Option<Window>, UiError> {
        let Some(node) = self.nodes.get(&id) else {
            return Ok(None);
        };
        let Some(rows) = node.rows.as_ref() else {
            return Ok(None);
        };
        let viewport = self
            .layout
            .content_rect(id)
            .map_or(0.0, |rect| f64::from(rect.size()[1]));
        let mut measured = Vec::new();
        if reflow
            && viewport > 0.0
            && rows.dynamic
            && let Some(range) = &rows.range
        {
            for (index, child) in range.clone().zip(&node.children) {
                if self.row_ready(*child)
                    && let Some(size) = self.layout.size(*child)
                {
                    measured.push((index, f64::from(size.height)));
                }
            }
        }
        let node = self.nodes.get_mut(&id).ok_or(UiError::Missing(id))?;
        let Some(rows) = node.rows.as_mut() else {
            return Ok(None);
        };
        if rows.dynamic && rows.sizes.is_none() {
            rows.sizes = Some(SizeTable::new(rows.count, f64::from(rows.height))?);
        }
        let at_end = node.scroll.max > 0.0 && node.scroll.offset == node.scroll.max;
        if let Some(sizes) = &mut rows.sizes
            && !measured.is_empty()
        {
            let anchor = sizes.anchor_at(node.scroll.offset);
            // shortcut: offscreen measurements remain estimates after a width change,
            // refresh them when mounted (invalidate by width if scrollbars need exact lengths).
            for (index, height) in measured {
                sizes.measure(index, height)?;
            }
            if let Some(offset) = anchor.and_then(|anchor| sizes.offset_for(anchor)) {
                node.scroll.offset = offset;
            }
        }
        node.scroll.max = (rows.edge(rows.count) - viewport).max(0.0);
        node.scroll.offset = if at_end && rows.dynamic {
            node.scroll.max
        } else {
            node.scroll.offset.min(node.scroll.max)
        };
        let range = rows.visible(node.scroll.offset, viewport);
        if rows.range.as_ref() == Some(&range) {
            return Ok(None);
        }
        if range.len() > MAX_MOUNTED {
            return Err(UiError::VirtualWindowLimit);
        }
        Ok(Some(Window {
            id,
            range,
            build: Rc::clone(&rows.build),
        }))
    }

    fn row_ready(&self, id: NodeId) -> bool {
        // A (possibly wrapped) component can be mounted before its first reactive build.
        let mut content = self.children(id).and_then(|children| children.first());
        while let Some(node) = content.and_then(|id| self.nodes.get(id)) {
            if node.scope.is_none() {
                return true;
            }
            content = node.children.first();
        }
        false
    }

    fn mount_window(&mut self, scene: &mut Scene, window: Window) -> Result<(), UiError> {
        let Window { id, range, build } = window;
        let Some(node) = self.nodes.get(&id) else {
            return Ok(());
        };
        let Some(rows) = node.rows.as_ref() else {
            return Ok(());
        };
        if !Rc::ptr_eq(&build, &rows.build) {
            // An earlier plan replaced the nested list's source during this pass.
            return Ok(());
        }
        let (height, dynamic, depth) = (rows.height, rows.dynamic, node.depth + 1);
        let role = match node.role {
            Role::TableBody => Role::TableRow,
            Role::VirtualTree => Role::TreeItem,
            _ => Role::ListItem,
        };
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
            let mut wrapper = if role != Role::ListItem {
                row
            } else {
                Element::column([row])
            }
            .clip(true)
            .key(key);
            if dynamic {
                wrapper.style.min_size.height = length(1.0);
            } else {
                wrapper = wrapper.height(height);
            }
            wrapper.role = role;
            wrapper.style.flex_shrink = 0.0;
            validate(&wrapper, depth)?;
            children.push(wrapper);
        }
        self.reconcile(scene, id, children)?;
        if let Some(rows) = self.nodes.get_mut(&id).and_then(|node| node.rows.as_mut()) {
            rows.range = Some(range);
        }
        Ok(())
    }
}
