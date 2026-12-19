use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use apex::core::NodeId;
use apex::layout::style_helpers::length;
use apex::reactive::{Reactive, Signal};

use crate::components::{Element, Role, Ui, UiError};

/// A labeled record in a virtual tree's preorder source.
#[derive(Clone)]
pub struct TreeEntry {
    pub(crate) key: Rc<str>,
    pub(crate) label: Rc<str>,
    pub(crate) level: u8,
    pub(crate) deferred: bool,
}

impl TreeEntry {
    /// Creates an entry with a persistent unique key and zero-based nesting level.
    /// An entry is a branch if the next entry is one level deeper.
    pub fn new(key: impl Into<Rc<str>>, label: impl Into<Rc<str>>, level: u8) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            level,
            deferred: false,
        }
    }

    /// Declares a branch whose children will be requested by [`crate::components::TreeView`] if none
    /// are present in the preorder source. [`VirtualTree`] ignores the deferred flag.
    #[must_use]
    pub const fn with_lazy_children(mut self) -> Self {
        self.deferred = true;
        self
    }
}

#[derive(Clone)]
pub(crate) struct Source {
    pub(crate) entries: Vec<TreeEntry>,
    pub(crate) ends: Vec<usize>,
    pub(crate) branches: HashMap<Rc<str>, usize>,
    pub(crate) keys: Option<HashSet<Rc<str>>>,
}

impl PartialEq for Source {
    fn eq(&self, _other: &Self) -> bool {
        // 每次显式 replace_entries 都触发信号更新，避免按全表逐项深度比较。
        false
    }
}

/// A reactive preorder tree source with key-stable expansion state across in-place refreshes.
#[derive(Clone)]
pub struct VirtualTree {
    pub(crate) source: Signal<Rc<Source>>,
    pub(crate) expanded: Signal<HashSet<Rc<str>>>,
}

pub(crate) struct TreeItem {
    pub(crate) label: Rc<str>,
    pub(crate) level: usize,
    pub(crate) parent: Option<usize>,
    pub(crate) expanded: Option<bool>,
    pub(crate) change: Option<Box<dyn Fn(bool) -> bool>>,
    pub(crate) select: Option<Box<dyn Fn() -> bool>>,
    pub(crate) loading: bool,
}

impl TreeItem {
    pub(crate) fn marker(expanded: Option<bool>) -> &'static str {
        match expanded {
            Some(true) => "▾ ",
            Some(false) => "▸ ",
            None => "",
        }
    }
}

/// Navigation within the open projection of a virtual tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeStep {
    /// Focus the preceding visible item.
    Previous,
    /// Focus the following visible item.
    Next,
    /// Collapse an open branch or focus the closed item's parent.
    Parent,
    /// Expand a closed branch or focus the open branch's first child.
    Child,
    /// Focus the first item.
    First,
    /// Focus the last item.
    Last,
}

impl VirtualTree {
    /// Validates a preorder forest and starts with every branch collapsed.
    /// Use the same graph as the UI that renders [`Self::view`].
    ///
    /// ```
    /// use apex::components::{TreeEntry, UiError, VirtualTree};
    /// use apex::reactive::Reactive;
    /// # fn main() -> Result<(), UiError> {
    /// let graph = Reactive::default();
    /// let tree = VirtualTree::new(&graph, vec![
    ///     TreeEntry::new("src", "Source", 0),
    ///     TreeEntry::new("lib", "lib.rs", 1),
    /// ])?;
    /// assert!(tree.set_expanded("src", true));
    /// let view = tree.view(28.0)?.height(240.0);
    /// # let _ = view;
    /// # Ok(())
    /// # }
    /// ```
    /// # Errors
    /// Rejects repeated keys, more than ten million entries, or an invalid level
    /// (roots are zero; depth increases by at most one and levels are below 64).
    pub fn new(graph: &Reactive, entries: Vec<TreeEntry>) -> Result<Self, UiError> {
        Ok(Self::from_source(graph, build_source(entries, false)?))
    }

    pub(crate) fn from_source(graph: &Reactive, source: Source) -> Self {
        Self {
            source: graph.signal(Rc::new(source)),
            expanded: graph.signal(HashSet::new()),
        }
    }

    /// Replaces or reorders the tree source in place while preserving expanded state for every
    /// branch whose stable string key still exists in the updated forest.
    ///
    /// # Errors
    /// Rejects invalid preorder levels, duplicate keys, or oversized sources without modifying state.
    pub fn replace_entries(&self, entries: Vec<TreeEntry>) -> Result<(), UiError> {
        self.replace_source(build_source(entries, false)?);
        Ok(())
    }

    pub(crate) fn replace_source(&self, next: Source) {
        self.expanded
            .update(|open| open.retain(|key| next.branches.contains_key(key)));
        self.source.set(Rc::new(next));
    }

    /// Returns whether the branch identified by `key` is currently expanded.
    #[must_use]
    pub fn is_expanded(&self, key: &str) -> bool {
        let source = self.source.get();
        source.branches.contains_key(key) && self.expanded.get().contains(key)
    }

    /// Opens or closes a branch by key, returning whether it changed.
    /// Hidden descendant branches retain their expansion state.
    pub fn set_expanded(&self, key: &str, expanded: bool) -> bool {
        let source = self.source.get();
        let Some((branch_key, _)) = source.branches.get_key_value(key) else {
            return false;
        };
        self.set_branch(Rc::clone(branch_key), expanded)
    }

    pub(crate) fn set_branch(&self, key: Rc<str>, expanded: bool) -> bool {
        let mut changed = false;
        self.expanded.update(|open| {
            changed = if expanded {
                open.insert(key)
            } else {
                open.remove(&key)
            };
        });
        changed
    }

    /// Builds the projected viewport; call inside a component to subscribe to expansion.
    /// Specify a definite viewport height with [`Element::height`].
    /// # Errors
    /// Returns an error for invalid row heights, as in [`Element::virtual_list`].
    pub fn view(&self, height: f32) -> Result<Element, UiError> {
        self.projected_view(height, |item, _| item)
    }

    pub(crate) fn projected_view(
        &self,
        height: f32,
        present: impl Fn(Element, &TreeEntry) -> Element + 'static,
    ) -> Result<Element, UiError> {
        let source = self.source.get();
        let expanded = self.expanded.get();
        let mut visible = Vec::new();
        let mut parents = [0; 64];
        let mut index = 0;
        // 仅在展开集合或数据源变更时重算可见投影，滚动本身不重建投影。
        while let Some(entry) = source.entries.get(index) {
            let level = usize::from(entry.level);
            let parent = level.checked_sub(1).map(|level| parents[level]);
            parents[level] = visible.len();
            let end = source.ends[index];
            let branch = end > index + 1 || source.keys.is_some() && entry.deferred;
            let open = branch.then(|| expanded.contains(&entry.key));
            visible.push((index, parent, open));
            index = if open == Some(false) { end } else { index + 1 };
        }
        let model = self.clone();
        let mut tree = Element::virtual_list(visible.len(), height, move |row| {
            let (index, parent, expanded) = visible[row];
            let entry = &source.entries[index];
            let level = usize::from(entry.level);
            let marker = TreeItem::marker(expanded);
            let mut item =
                Element::text(format!("{marker}{}", entry.label)).key(Rc::clone(&entry.key));
            item.style.padding.left = length(8.0 + 16.0 * level as f32);
            item.tree_item = Some(Box::new(TreeItem {
                label: Rc::clone(&entry.label),
                level,
                parent,
                expanded,
                change: expanded.map(|_| -> Box<dyn Fn(bool) -> bool> {
                    let (model, key) = (model.clone(), Rc::clone(&entry.key));
                    Box::new(move |open| model.set_branch(Rc::clone(&key), open))
                }),
                select: None,
                loading: false,
            }));
            present(item, entry)
        })?;
        tree.role = Role::VirtualTree;
        Ok(tree)
    }
}

pub(crate) fn build_source(entries: Vec<TreeEntry>, tree_view: bool) -> Result<Source, UiError> {
    let len = entries.len();
    if len > crate::components::virtual_list::MAX_ROWS {
        return Err(UiError::TreeSize(len));
    }
    let mut ends = vec![len; len];
    let mut parents = Vec::<usize>::new();
    let mut keys = HashSet::with_capacity(len);
    let mut branches = HashMap::new();
    for (index, entry) in entries.iter().enumerate() {
        let level = usize::from(entry.level);
        if level > parents.len() || level >= 64 {
            return Err(UiError::TreeLevel { index, level });
        }
        if !keys.insert(Rc::clone(&entry.key)) {
            return Err(UiError::DuplicateKey(entry.key.to_string()));
        }
        while parents.len() > level {
            if let Some(previous) = parents.pop() {
                ends[previous] = index;
            }
        }
        if tree_view && entry.deferred
            || entries
                .get(index + 1)
                .is_some_and(|next| next.level == entry.level + 1)
        {
            branches.insert(Rc::clone(&entry.key), index);
        }
        parents.push(index);
    }
    Ok(Source {
        entries,
        ends,
        branches,
        keys: tree_view.then_some(keys),
    })
}

impl Ui {
    /// The zero-based level of a mounted item and its expansion state (`None` for leaves).
    #[must_use]
    pub fn tree_item(&self, id: NodeId) -> Option<(usize, Option<bool>)> {
        let item = self.nodes.get(&id)?.tree_item.as_ref()?;
        Some((item.level, item.expanded))
    }

    /// Whether an open tree item is awaiting its deferred children.
    #[must_use]
    pub fn is_tree_item_loading(&self, id: NodeId) -> bool {
        self.nodes
            .get(&id)
            .and_then(|node| node.tree_item.as_ref())
            .is_some_and(|item| item.loading)
    }

    /// Toggles selection on a mounted TreeView row; `None` leaves other controls untouched.
    pub fn toggle_tree_item_selection(&self, id: NodeId) -> Option<bool> {
        let select = self.nodes.get(&id)?.tree_item.as_ref()?.select.as_ref()?;
        Some(self.can_focus(id) && select())
    }

    /// Opens or closes a visible branch through the same route as pointer and keyboard input.
    pub fn set_tree_item_expanded(&self, id: NodeId, expanded: bool) -> bool {
        self.can_focus(id)
            && self
                .nodes
                .get(&id)
                .and_then(|node| node.tree_item.as_ref())
                .and_then(|item| item.change.as_ref())
                .is_some_and(|change| change(expanded))
    }

    /// Returns the keyboard navigation viewport for a virtual tree or section list row.
    #[must_use]
    pub fn tree_viewport(&self, id: NodeId) -> Option<NodeId> {
        let node = self.nodes.get(&id)?;
        match node.role {
            Role::VirtualTree => Some(id),
            Role::VirtualList if node.rows.as_ref()?.sections.is_some() => Some(id),
            Role::TreeItem => node.parent,
            Role::Group | Role::Heading | Role::ListItem => node.parent.filter(|parent| {
                self.nodes
                    .get(parent)
                    .and_then(|node| node.rows.as_ref())
                    .is_some_and(|rows| rows.sections.is_some())
            }),
            _ => None,
        }
    }

    /// Navigates the focused tree; offscreen destinations take focus after [`Self::sync`].
    pub fn tree_step(&mut self, step: TreeStep) -> bool {
        let Some(focused) = self.focused else {
            return false;
        };
        let Some(tree) = self.tree_viewport(focused).filter(|&id| self.can_focus(id)) else {
            return false;
        };
        let Some(rows) = self.nodes.get(&tree).and_then(|node| node.rows.as_ref()) else {
            return false;
        };
        let Some(last) = self.list_size(tree).and_then(|size| size.checked_sub(1)) else {
            return false;
        };
        let current = self
            .virtual_row_position(focused)
            .map(|(position, _)| position - 1);
        let index = match (step, current) {
            (TreeStep::First, _) | (TreeStep::Next | TreeStep::Child, None) => 0,
            (TreeStep::Last, _) | (TreeStep::Previous, None) => last,
            (TreeStep::Previous, Some(index)) => index.saturating_sub(1),
            (TreeStep::Next, Some(index)) => (index + 1).min(last),
            (TreeStep::Parent | TreeStep::Child, Some(index)) => {
                let Some(item) = self
                    .nodes
                    .get(&focused)
                    .and_then(|node| node.tree_item.as_ref())
                else {
                    return false;
                };
                match (step, item.expanded) {
                    (TreeStep::Parent, Some(true)) => {
                        return self.set_tree_item_expanded(focused, false);
                    }
                    (TreeStep::Child, Some(false)) => {
                        return self.set_tree_item_expanded(focused, true);
                    }
                    (TreeStep::Child, Some(true)) if !item.loading => (index + 1).min(last),
                    (TreeStep::Parent, _) => item.parent.unwrap_or(index),
                    _ => return false,
                }
            }
            _ => return false,
        };
        let Some((offset, _)) = self.scroll_position(tree) else {
            return false;
        };
        let start = rows.edge(index);
        let end = rows.edge(index + 1);
        let window = self
            .layout
            .content_rect(tree)
            .map_or(0.0, |rect| f64::from(rect.size()[1]));
        let next_offset = offset
            .max(end - window)
            .min(start - rows.heading_reserve(index, window));
        if self.scroll_to(tree, next_offset) {
            self.pending_tree_focus = Some((tree, index));
            true
        } else {
            self.focus_tree_row(tree, index)
        }
    }

    pub(crate) fn finish_tree_focus(&mut self) {
        if let Some((tree, index)) = self.pending_tree_focus.take()
            && self.focused.and_then(|id| self.tree_viewport(id)) == Some(tree)
        {
            self.focus_tree_row(tree, index);
        }
    }

    fn focus_tree_row(&mut self, tree: NodeId, index: usize) -> bool {
        self.nodes
            .get(&tree)
            .and_then(|node| {
                let slot = node.rows.as_ref()?.slot_for_row(index)?;
                node.children.get(slot).copied()
            })
            .is_some_and(|row| self.focus(Some(row)))
    }
}
