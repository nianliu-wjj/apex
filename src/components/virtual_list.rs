use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;

use apex::core::NodeId;
use apex::layout::Size;
use apex::layout::style::{Overflow, Position};
use apex::layout::style_helpers::length;
use apex::scene::Scene;
use apex::r#virtual::SizeTable;

use crate::components::section_list::SectionRows;
use crate::components::tree::validate;
use crate::components::{Element, Role, Ui, UiError};

use crate::components::widgets::code_editor::{CodeEditor, EditorLine, EditorView, LINE_HEIGHT};

pub(crate) const MAX_ROWS: usize = 10_000_000;
const MAX_MOUNTED: usize = 1024;
const MAX_CELLS: usize = 8192;
const OVERSCAN: usize = 4;
const LAYOUT_PASSES: usize = 16;

type BuildRow = dyn Fn(usize, Range<usize>) -> Element;

struct Window {
    id: NodeId,
    range: Range<usize>,
    pinned: Option<usize>,
    columns: Range<usize>,
    build: Rc<BuildRow>,
}

struct Columns {
    count: usize,
    width: f32,
    range: Range<usize>,
}

pub(crate) struct Rows {
    count: usize,
    height: f32,
    dynamic: bool,
    columns: Option<Columns>,
    // Static cells created per row by a projection that owns horizontal windowing.
    pub(crate) mounted_columns: usize,
    sizes: Option<SizeTable>,
    build: Rc<BuildRow>,
    range: Option<Range<usize>>,
    pub(crate) sections: Option<Rc<SectionRows>>,
    pub(crate) end_revision: Option<Rc<()>>,
    pub(crate) scroll_to_end: bool,
    pub(crate) editor: Option<EditorView>,
    pinned: Option<usize>,
    pinned_push: f32,
}

impl Rows {
    pub(crate) fn origin(&self) -> f64 {
        self.range
            .as_ref()
            .map_or(0.0, |range| self.edge(range.start))
    }

    pub(crate) fn horizontal_origin(&self) -> f64 {
        self.columns.as_ref().map_or(0.0, |columns| {
            columns.range.start as f64 * f64::from(columns.width)
        })
    }

    pub(crate) fn first_column(&self) -> Option<usize> {
        Some(self.columns.as_ref()?.range.start)
    }

    pub(crate) fn reuse_measurements(&mut self, previous: &mut Self) {
        if self.dynamic && self.count == previous.count && self.height == previous.height {
            self.sizes = previous.sizes.take();
        }
        if let (Some(new), Some(old)) = (&self.end_revision, &previous.end_revision)
            && Rc::ptr_eq(new, old)
        {
            self.scroll_to_end = previous.scroll_to_end;
        }
    }

    pub(crate) fn restore_section_anchor(&self, previous: &Self, offset: f64) -> f64 {
        if let (Some(new), Some(old)) = (&self.sections, &previous.sections)
            && Rc::ptr_eq(&new.sections, &old.sections)
            && let Some(group) = old.group_at((offset / f64::from(previous.height)) as usize)
        {
            let local = (offset - previous.edge(old.starts[group])) / f64::from(previous.height);
            let new_header = new.starts[group];
            let row = if local < (new.starts[group + 1] - new_header) as f64 {
                local
            } else {
                0.0
            };
            return self.edge(new_header) + row * f64::from(self.height);
        }
        offset
    }

    fn sticky_sections(&self, viewport: f64) -> Option<&SectionRows> {
        self.sections
            .as_deref()
            .filter(|sections| sections.sticky && viewport >= 2.0 * f64::from(self.height))
    }

    pub(crate) fn heading_reserve(&self, row: usize, viewport: f64) -> f64 {
        self.sticky_sections(viewport)
            .and_then(|s| s.group_at(row).map(|group| s.starts[group]))
            .filter(|header| *header != row)
            .map_or(0.0, |_| f64::from(self.height))
    }

    fn pinned_at(&self, offset: f64, viewport: f64) -> Option<(usize, f32)> {
        let sections = self.sticky_sections(viewport)?;
        let group = sections.group_at((offset / f64::from(self.height)) as usize)?;
        let header = sections.starts[group];
        (self.edge(header) < offset).then(|| {
            let push = if group + 1 < sections.sections.len() {
                (offset + f64::from(self.height) - self.edge(sections.starts[group + 1])).max(0.0)
            } else {
                0.0
            };
            (header, push as f32)
        })
    }

    pub(crate) fn pinned_translation(&self) -> Option<f32> {
        self.pinned.map(|_| self.pinned_push)
    }

    fn row_for_slot(&self, slot: usize) -> Option<usize> {
        let range = self.range.as_ref()?;
        let omitted = self.pinned.filter(|row| range.contains(row));
        let flowing = range.len() - usize::from(omitted.is_some());
        if slot < flowing {
            let index = range.start + slot;
            Some(index + usize::from(omitted.is_some_and(|row| row <= index)))
        } else {
            self.pinned.filter(|_| slot == flowing)
        }
    }

    pub(crate) fn slot_for_row(&self, row: usize) -> Option<usize> {
        let range = self.range.as_ref()?;
        let omitted = self.pinned.filter(|index| range.contains(index));
        if self.pinned == Some(row) {
            Some(range.len() - usize::from(omitted.is_some()))
        } else {
            range
                .contains(&row)
                .then(|| row - range.start - usize::from(omitted.is_some_and(|index| index < row)))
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
        fixed_window(self.count, f64::from(self.height), offset, viewport)
    }
}

fn fixed_window(count: usize, size: f64, offset: f64, viewport: f64) -> Range<usize> {
    if viewport <= 0.0 || count == 0 {
        return 0..0;
    }
    let first = (offset / size).floor() as usize;
    let end = ((offset + viewport) / size).ceil() as usize;
    first.saturating_sub(OVERSCAN)..end.saturating_add(OVERSCAN).min(count)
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
        Self::virtual_rows(count, row_height, false, None, move |index, _| row(index))
    }

    /// Creates a vertical virtual list that measures mounted rows after layout.
    /// Give it a definite viewport height. Unmeasured rows use `estimate`; a
    /// measurement keeps the leading visible row and its intra-row offset stable.
    /// Use a different list key when replacing or reordering the source so old
    /// measurements (indexed by source position) are not applied to new items.
    /// Put spacing inside the row rather than between mounted items.
    ///
    /// ```
    /// use apex::components::{Element, UiError};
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
        Self::virtual_rows(count, estimate, true, None, move |index, _| row(index))
    }

    /// Creates a two-axis virtual grid of equally sized cells. The builder receives
    /// zero-based row and column indices and only runs for the viewport plus overscan.
    /// Give the grid a definite width and height or constrain it with its parent.
    /// Keep persistent cell state in the data source, not in unmounted cells.
    ///
    /// ```
    /// use apex::components::{Element, UiError};
    /// # fn main() -> Result<(), UiError> {
    /// let grid = Element::virtual_grid(100_000, 40_000, 24.0, 80.0, |row, col| {
    ///     Element::text(format!("{row}:{col}"))
    /// })?.width(320.0).height(240.0);
    /// # let _ = grid;
    /// # Ok(())
    /// # }
    /// ```
    /// # Errors
    /// Rejects more than ten million rows or columns, zero columns, and cell sizes
    /// outside 1..=1,000,000 logical pixels. Layout can reject very dense viewports
    /// (over 1024 mounted rows or 8192 mounted cells, including overscan).
    pub fn virtual_grid(
        count: usize,
        columns: usize,
        row_height: f32,
        column_width: f32,
        cell: impl Fn(usize, usize) -> Self + 'static,
    ) -> Result<Self, UiError> {
        if !(1..=MAX_ROWS).contains(&columns) || !(1.0..=1_000_000.0).contains(&column_width) {
            return Err(UiError::GridColumns {
                columns,
                column_width,
            });
        }
        // shortcut: equal cell sizes, use a second size index when grid columns need measurement.
        let columns = Columns {
            count: columns,
            width: column_width,
            range: 0..0,
        };
        Self::virtual_rows(
            count,
            row_height,
            false,
            Some(columns),
            move |row, range| {
                let width = range.len() as f32 * column_width;
                Self::row(range.map(|column| {
                    let mut cell = Self::column([cell(row, column)])
                        .width(column_width)
                        .clip(true)
                        .key(format!("c:{column}"));
                    cell.style.flex_shrink = 0.0;
                    cell.role = Role::TableCell;
                    cell
                }))
                .width(width)
            },
        )
    }

    fn virtual_rows(
        count: usize,
        row_height: f32,
        dynamic: bool,
        columns: Option<Columns>,
        row: impl Fn(usize, Range<usize>) -> Element + 'static,
    ) -> Result<Self, UiError> {
        if count > MAX_ROWS || !(1.0..=1_000_000.0).contains(&row_height) {
            return Err(UiError::VirtualDimensions { count, row_height });
        }
        Ok(Self::windowed_rows(
            count, row_height, dynamic, columns, row,
        ))
    }

    pub(crate) fn code_editor_view(model: CodeEditor, label: Rc<str>, read_only: bool) -> Self {
        let for_row = model.clone();
        let mut view = Self::windowed_rows(
            model.line_count(),
            LINE_HEIGHT,
            false,
            None,
            move |index, _| {
                let mut row = Self::column([]);
                row.editor_line = Some(Box::new(EditorLine {
                    model: for_row.clone(),
                    index,
                    candidate: None,
                }));
                row
            },
        );
        view.role = Role::CodeEditor;
        view.label = Some(label);
        if let Some(rows) = &mut view.rows {
            rows.editor = Some(EditorView {
                model,
                read_only,
                reveal: true,
            });
        }
        view
    }

    fn windowed_rows(
        count: usize,
        row_height: f32,
        dynamic: bool,
        columns: Option<Columns>,
        row: impl Fn(usize, Range<usize>) -> Element + 'static,
    ) -> Self {
        let mut viewport = Self::column([]);
        viewport.role = if columns.is_some() {
            viewport.style.overflow.x = Overflow::Scroll;
            Role::VirtualGrid
        } else {
            Role::VirtualList
        };
        viewport.style.overflow.y = Overflow::Scroll;
        viewport.rows = Some(Box::new(Rows {
            count,
            height: row_height,
            dynamic,
            columns,
            mounted_columns: 0,
            sizes: None,
            build: Rc::new(row),
            range: None,
            sections: None,
            end_revision: None,
            scroll_to_end: false,
            editor: None,
            pinned: None,
            pinned_push: 0.0,
        }));
        viewport
    }
}

impl Ui {
    /// Total number of source rows in a mounted virtual list.
    #[must_use]
    pub fn list_size(&self, id: NodeId) -> Option<usize> {
        Some(self.nodes.get(&id)?.rows.as_ref()?.count)
    }

    /// Returns the total logical rows and columns of a mounted virtual grid.
    #[must_use]
    pub fn grid_dimensions(&self, id: NodeId) -> Option<(usize, usize)> {
        let rows = self.nodes.get(&id)?.rows.as_ref()?;
        Some((rows.count, rows.columns.as_ref()?.count))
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
        Some((rows.row_for_slot(slot)? + 1, rows.count))
    }

    pub(crate) fn layout_virtual_lists(
        &mut self,
        scene: &mut Scene,
        extent: Size<f32>,
        mut reflow: bool,
    ) -> Result<(), UiError> {
        let mut windows = Vec::new();
        let mut ids = Vec::new();
        for _ in 0..LAYOUT_PASSES {
            // Reconciliation invalidates layout for every list, not just the changed one.
            ids.clear();
            ids.extend(self.virtual_lists.iter().copied());
            for id in ids.iter().copied() {
                let window = self.virtual_window(id, reflow)?;
                if let Some(window) = window {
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
        let [width, viewport] = self.layout.content_size(id).map_or([0.0; 2], |size| {
            [f64::from(size.width), f64::from(size.height)]
        });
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
        if let Some(editor) = &mut rows.editor {
            rows.count = editor.model.line_count();
            if viewport > 0.0 && width > 0.0 && std::mem::take(&mut editor.reveal) {
                let line_top = editor.model.caret_line() as f64 * f64::from(LINE_HEIGHT);
                let line_bottom = line_top + f64::from(LINE_HEIGHT);
                if line_top < node.scroll.offset {
                    node.scroll.offset = line_top;
                } else if line_bottom > node.scroll.offset + viewport {
                    node.scroll.offset = (line_bottom - viewport).min(line_top);
                }
                editor.model.reveal_horizontal(width, &mut self.text)?;
            }
        }
        node.scroll.max = (rows.edge(rows.count) - viewport).max(0.0);
        let follow = viewport > 0.0 && std::mem::take(&mut rows.scroll_to_end);
        node.scroll.offset = if follow || at_end && rows.dynamic {
            node.scroll.max
        } else {
            node.scroll.offset.min(node.scroll.max)
        };
        let columns = rows.columns.as_ref().map_or(0..0, |columns| {
            let size = f64::from(columns.width);
            node.scroll.x_max = if rows.count == 0 {
                0.0
            } else {
                (columns.count as f64 * size - width).max(0.0)
            };
            node.scroll.x = node.scroll.x.min(node.scroll.x_max);
            fixed_window(columns.count, size, node.scroll.x, width)
        });
        let range = if rows.columns.is_some() && columns.is_empty() {
            0..0
        } else {
            rows.visible(node.scroll.offset, viewport)
        };
        let (pinned, push) = rows
            .pinned_at(node.scroll.offset, viewport)
            .map_or((None, 0.0), |(row, push)| (Some(row), push));
        rows.pinned_push = push;
        if rows.range.as_ref() == Some(&range)
            && rows.pinned == pinned
            && rows.columns.as_ref().is_none_or(|old| old.range == columns)
        {
            return Ok(None);
        }
        let extra = usize::from(pinned.is_some_and(|row| !range.contains(&row)));
        if range.len() + extra > MAX_MOUNTED
            || range
                .len()
                .saturating_mul(columns.len().max(rows.mounted_columns))
                > MAX_CELLS
        {
            return Err(UiError::VirtualWindowLimit);
        }
        Ok(Some(Window {
            id,
            range,
            pinned,
            columns,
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
        let Window {
            id,
            range,
            pinned,
            columns,
            build,
        } = window;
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
            Role::TableBody | Role::VirtualGrid => Role::TableRow,
            Role::VirtualTree => Role::TreeItem,
            Role::CodeEditor => Role::Presentation,
            _ => Role::ListItem,
        };
        let grouped = rows.sections.is_some();
        let absolute = rows
            .sections
            .as_ref()
            .is_some_and(|sections| sections.sticky);
        let capacity = range.len() + usize::from(pinned.is_some_and(|row| !range.contains(&row)));
        // Incremental slide: fixed-height keyless rows with an unchanged source closure and
        // column window keep every retained row node; only entering rows are built and mounted.
        let old_range = rows.range.clone();
        let old_columns = rows.columns.as_ref().map(|columns| columns.range.clone());
        let new_columns = rows.columns.as_ref().map(|_| columns.clone());
        let previous_children = node.children.clone();
        let incremental = pinned.is_none()
            && !grouped
            && !dynamic
            && old_columns == new_columns
            && old_range.as_ref().is_some_and(|old| {
                old.len() == previous_children.len()
                    && previous_children.iter().enumerate().all(|(slot, child)| {
                        self.nodes
                            .get(child)
                            .and_then(|node| node.key.as_deref())
                            .is_some_and(|key| {
                                key.strip_prefix("i:")
                                    .and_then(|rest| rest.parse::<usize>().ok())
                                    == Some(old.start + slot)
                            })
                    })
            });
        if incremental && let Some(old) = old_range.clone() {
            let mut fresh = Vec::new();
            let mut keyless = true;
            for index in range.clone() {
                if old.contains(&index) {
                    continue;
                }
                let row = build(index, columns.clone());
                if row.key.is_some() {
                    keyless = false;
                    break;
                }
                let key = format!("i:{index}");
                let mut wrapper = if role != Role::ListItem || grouped {
                    row
                } else {
                    Element::column([row])
                }
                .clip(true)
                .key(key);
                wrapper = wrapper.height(height);
                if !grouped {
                    wrapper.role = role;
                }
                wrapper.style.flex_shrink = 0.0;
                validate(&wrapper, depth)?;
                fresh.push((index, wrapper));
            }
            if keyless {
                self.replace_virtual_window(
                    scene,
                    id,
                    old,
                    range.clone(),
                    &previous_children,
                    fresh,
                )?;
                if let Some(rows) = self.nodes.get_mut(&id).and_then(|node| node.rows.as_mut()) {
                    rows.range = Some(range);
                    rows.pinned = pinned;
                    if let Some(state) = &mut rows.columns {
                        state.range = columns;
                    }
                }
                return Ok(());
            }
        }
        let mut children = Vec::with_capacity(capacity);
        let mut keys = HashSet::with_capacity(capacity);
        // The same keyed heading is relocated above the flowing rows for paint and input.
        for index in range
            .clone()
            .filter(|row| Some(*row) != pinned)
            .chain(pinned)
        {
            let mut row = build(index, columns.clone());
            let key = row
                .key
                .take()
                .map_or_else(|| format!("i:{index}"), |key| format!("k:{key}"));
            if !keys.insert(key.clone()) {
                return Err(UiError::DuplicateKey(key));
            }
            let mut wrapper = if role != Role::ListItem || grouped {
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
            if !grouped {
                wrapper.role = role;
            }
            if absolute {
                wrapper.style.position = Position::Absolute;
                wrapper.style.inset.left = length(0.0);
                wrapper.style.inset.right = length(0.0);
                wrapper.style.inset.top = length(if pinned == Some(index) {
                    0.0
                } else {
                    (index - range.start) as f32 * height
                });
            }
            wrapper.style.flex_shrink = 0.0;
            validate(&wrapper, depth)?;
            children.push(wrapper);
        }
        self.reconcile(scene, id, children)?;
        if let Some(rows) = self.nodes.get_mut(&id).and_then(|node| node.rows.as_mut()) {
            rows.range = Some(range);
            rows.pinned = pinned;
            if let Some(state) = &mut rows.columns {
                state.range = columns;
            }
        }
        Ok(())
    }
}
