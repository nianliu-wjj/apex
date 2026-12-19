use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use apex::reactive::{Reactive, Signal};

use crate::components::element::AccessibilityData;
use crate::components::virtual_tree::build_source;
use crate::components::{AccessibilityState, ColorToken, Element, TreeEntry, UiError, VirtualTree};

/// A user action from the virtualized [`TreeView`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeViewEvent {
    /// The focused row was activated with Enter or by assistive technology.
    Activate(Rc<str>),
    /// Supply this request's children later through [`TreeView::complete_load`].
    Load {
        /// Stable key of the deferred branch.
        key: Rc<str>,
        /// Request identifier scoped to the tree model that emitted it.
        request: u64,
    },
}

type Selection = Rc<HashSet<Rc<str>>>;
type Pending = Rc<HashMap<Rc<str>, u64>>;

/// A selectable tree with stable keys, lazy children and virtualized rows.
///
/// Use the same reactive graph as the host. Mutations can occur between frames; they are
/// reflected in the next view. Deferred loaders need no executor in the UI thread.
#[derive(Clone)]
pub struct TreeView {
    tree: VirtualTree,
    multi_select: bool,
    selected: Signal<Selection>,
    pending: Signal<Pending>,
    revision: Rc<Cell<u64>>,
}

impl TreeView {
    /// Creates a collapsed, unselected tree. When `multi_select` is true, each selection toggles
    /// independently; otherwise selecting a row replaces the previous selection.
    /// # Errors
    /// Rejects invalid levels, duplicate keys and oversized forests as in [`VirtualTree::new`].
    pub fn new(
        graph: &Reactive,
        entries: Vec<TreeEntry>,
        multi_select: bool,
    ) -> Result<Self, UiError> {
        Ok(Self {
            tree: VirtualTree::from_source(graph, build_source(entries, true)?),
            multi_select,
            selected: graph.signal(Rc::default()),
            pending: graph.signal(Rc::default()),
            revision: Rc::default(),
        })
    }

    /// Replaces the forest, preserving selection and loaded expansion by stable key. All in-flight
    /// load requests are invalidated, including requests for keys present in the replacement.
    /// # Errors
    /// Rejects invalid forests without changing selection, expansion or pending requests.
    pub fn replace_entries(&self, entries: Vec<TreeEntry>) -> Result<(), UiError> {
        let source = build_source(entries, true)?;
        self.selected.update(|selected| {
            Rc::make_mut(selected)
                .retain(|key| source.keys.as_ref().is_some_and(|keys| keys.contains(key)));
        });
        self.tree.expanded.update(|open| {
            open.retain(|key| {
                source
                    .branches
                    .get(key)
                    .is_some_and(|&index| source.ends[index] > index + 1)
            });
        });
        self.pending.set(Rc::default());
        self.tree.replace_source(source);
        Ok(())
    }

    /// Whether this key has an open disclosure, including a deferred branch awaiting children.
    #[must_use]
    pub fn is_expanded(&self, key: &str) -> bool {
        self.tree.is_expanded(key)
    }

    /// Whether the stable key is selected, even when its parent is collapsed.
    #[must_use]
    pub fn is_selected(&self, key: &str) -> bool {
        self.selected.get().contains(key)
    }

    /// Sets or clears the selection of an existing key. Returns false for missing keys or a no-op.
    pub fn set_selected(&self, key: &str, selected: bool) -> bool {
        let source = self.tree.source.get();
        let Some(key) = source.keys.as_ref().and_then(|keys| keys.get(key)) else {
            return false;
        };
        if self.is_selected(key) == selected {
            return false;
        }
        self.selected.update(|selection| {
            let selection = Rc::make_mut(selection);
            if selected {
                if !self.multi_select {
                    selection.clear();
                }
                selection.insert(Rc::clone(key));
            } else {
                selection.remove(key);
            }
        });
        true
    }

    /// Completes an active lazy request. Child entries start at level zero relative to the branch.
    /// `None` is a failed request: the branch closes and can be retried. An empty successful forest
    /// makes it a leaf. A request canceled by closing or replacing the source returns `Ok(false)`.
    /// # Errors
    /// Rejects invalid or conflicting child keys/levels without changing the tree or request.
    pub fn complete_load(
        &self,
        key: &str,
        request: u64,
        children: Option<Vec<TreeEntry>>,
    ) -> Result<bool, UiError> {
        if self.pending.get().get(key) != Some(&request) {
            return Ok(false);
        }
        let source = self.tree.source.get();
        let Some((key, &index)) = source.branches.get_key_value(key) else {
            return Ok(false);
        };
        if let Some(mut children) = children {
            let base = usize::from(source.entries[index].level) + 1;
            for (index, entry) in children.iter_mut().enumerate() {
                let level = usize::from(entry.level) + base;
                if level >= 64 || index == 0 && level != base {
                    return Err(UiError::TreeLevel { index, level });
                }
                entry.level = level as u8;
            }
            let len = source.entries.len().saturating_add(children.len());
            if len > crate::components::virtual_list::MAX_ROWS {
                return Err(UiError::TreeSize(len));
            }
            let mut entries = Vec::with_capacity(len);
            entries.extend_from_slice(&source.entries[..=index]);
            entries[index].deferred = false;
            entries.extend(children);
            entries.extend_from_slice(&source.entries[index + 1..]);
            self.tree.replace_source(build_source(entries, true)?);
        } else {
            self.tree.set_branch(Rc::clone(key), false);
        }
        self.pending.update(|loads| {
            Rc::make_mut(loads).remove(key);
        });
        Ok(true)
    }

    /// Builds the named tree viewport. Constrain its height and build in a reactive component.
    ///
    /// A pointer click toggles selection and opens/closes a branch. Tab treats the tree as one
    /// stop. Up/Down move between visible rows; Home/End go to the ends; Left/Right close/open a
    /// branch or move to its parent/first child. Space toggles selection and Enter activates.
    /// # Errors
    /// Rejects invalid row heights as in [`VirtualTree::view`].
    pub fn view(
        &self,
        label: impl Into<Rc<str>>,
        row_height: f32,
        on_event: impl Fn(TreeViewEvent) + 'static,
    ) -> Result<Element, UiError> {
        let selection = self.selected.get();
        let pending = self.pending.get();
        let model = self.clone();
        let on_event = Rc::new(on_event);
        let mut view = self
            .tree
            .projected_view(row_height, move |mut item, entry| {
                let selected = selection.contains(&entry.key);
                let loading = pending.contains_key(&entry.key);
                let model = model.clone();
                let event = Rc::clone(&on_event);
                let entry_key = || Rc::clone(&entry.key);
                if let Some(meta) = &mut item.tree_item {
                    meta.select = Some(Box::new({
                        let (key, model) = (entry_key(), model.clone());
                        move || model.set_selected(&key, !model.is_selected(&key))
                    }));
                    meta.loading = loading;
                    if entry.deferred && meta.expanded.is_some() {
                        let key = entry_key();
                        meta.change = Some(Box::new(move |open| {
                            model.set_deferred(&key, open, &*event)
                        }));
                    }
                }
                if loading {
                    item.label = Some(format!("… {}", entry.label).into());
                }
                if selected {
                    item = item
                        .background_token(ColorToken::Selected)
                        .foreground_token(ColorToken::OnSelected);
                }
                item.accessibility_state(AccessibilityState::Selected(selected))
                    .on_activate({
                        let (key, event) = (entry_key(), Rc::clone(&on_event));
                        move || event(TreeViewEvent::Activate(Rc::clone(&key)))
                    })
            })?;
        view.accessibility = Some(Box::new(AccessibilityData {
            label: Some(label.into()),
            multiselectable: self.multi_select,
            ..AccessibilityData::default()
        }));
        Ok(view)
    }

    fn set_deferred(&self, key: &str, open: bool, event: &impl Fn(TreeViewEvent)) -> bool {
        let source = self.tree.source.get();
        let Some((key, &index)) = source.branches.get_key_value(key) else {
            return false;
        };
        if !open {
            self.pending.update(|loads| {
                Rc::make_mut(loads).remove(key);
            });
            return self.tree.set_branch(Rc::clone(key), false);
        }
        if source.ends[index] > index + 1 {
            return self.tree.set_branch(Rc::clone(key), true);
        }
        if self.pending.get().contains_key(key) {
            return false;
        }
        let Some(request) = self.revision.get().checked_add(1) else {
            return false;
        };
        self.revision.set(request);
        self.tree.set_branch(Rc::clone(key), true);
        self.pending.update(|loads| {
            Rc::make_mut(loads).insert(Rc::clone(key), request);
        });
        event(TreeViewEvent::Load {
            key: Rc::clone(key),
            request,
        });
        true
    }
}
