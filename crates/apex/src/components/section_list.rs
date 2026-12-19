use std::collections::HashSet;
use std::rc::Rc;

use apex::reactive::{Reactive, Signal};

use crate::components::virtual_list::MAX_ROWS;
use crate::components::virtual_tree::TreeItem;
use crate::components::{AccessibilityState, ColorToken, Element, Role, UiError};

/// A group identity, heading and source row count; its rows are built on demand.
#[derive(Clone)]
pub struct ListSection {
    key: Rc<str>,
    pub(crate) label: Rc<str>,
    count: usize,
}

impl ListSection {
    /// Describes a group with a stable unique key and an accessible heading.
    #[must_use]
    pub fn new(key: impl Into<Rc<str>>, label: impl Into<Rc<str>>, count: usize) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            count,
        }
    }
}

/// User actions; row indices are local to the group, not the visible projection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SectionListEvent {
    /// The group opened or closed.
    Toggle {
        /// Stable group key.
        section: Rc<str>,
        /// Whether the group's items are now hidden.
        collapsed: bool,
    },
    /// A row was activated and selected.
    Select {
        /// Stable group key.
        section: Rc<str>,
        /// Index within the unfiltered group.
        index: usize,
    },
}

/// A fixed-height virtual list with grouped rows, optional pinned headings and selection.
#[derive(Clone)]
pub struct SectionList {
    sections: Rc<[ListSection]>,
    collapsed: Signal<HashSet<Rc<str>>>,
    selected: Signal<Option<(Rc<str>, usize)>>,
}

pub(crate) struct SectionRows {
    pub(crate) sections: Rc<[ListSection]>,
    pub(crate) starts: Vec<usize>,
    pub(crate) sticky: bool,
}

impl SectionRows {
    pub(crate) fn new(
        sections: Rc<[ListSection]>,
        sticky: bool,
        is_collapsed: impl Fn(&str) -> bool,
    ) -> Self {
        let mut starts = Vec::with_capacity(sections.len() + 1);
        let mut count = 0_usize;
        for section in &*sections {
            starts.push(count);
            count = count.saturating_add(1);
            if !is_collapsed(&section.key) {
                count = count.saturating_add(section.count);
            }
        }
        starts.push(count);
        Self {
            sections,
            starts,
            sticky,
        }
    }

    pub(crate) fn view(
        self,
        row_height: f32,
        build: impl Fn(&ListSection, usize, usize, Option<usize>) -> Element + 'static,
    ) -> Result<Element, UiError> {
        let count = self.starts[self.sections.len()];
        let source = Rc::new(self);
        let builder = Rc::clone(&source);
        let mut view = Element::virtual_list(count, row_height, move |row| {
            let Some(group) = builder.group_at(row) else {
                return Element::text("");
            };
            let header = builder.starts[group];
            build(
                &builder.sections[group],
                group,
                header,
                (row - header).checked_sub(1),
            )
        })?;
        if let Some(rows) = &mut view.rows {
            rows.sections = Some(source);
        }
        Ok(view)
    }

    pub(crate) fn group_at(&self, row: usize) -> Option<usize> {
        self.starts[..self.sections.len()]
            .partition_point(|&start| start <= row)
            .checked_sub(1)
    }
}

impl SectionList {
    /// Starts with open groups and no selection. Use the UI's reactive graph.
    /// # Errors
    /// Rejects duplicate group keys or more than ten million rows including headings.
    pub fn new(graph: &Reactive, sections: Vec<ListSection>) -> Result<Self, UiError> {
        let mut keys = HashSet::with_capacity(sections.len());
        let mut count = 0_usize;
        for section in &sections {
            if !keys.insert(section.key.as_ref()) {
                return Err(UiError::DuplicateKey(section.key.to_string()));
            }
            count = count.saturating_add(section.count.saturating_add(1));
            if count > MAX_ROWS {
                return Err(UiError::VirtualDimensions {
                    count,
                    row_height: 0.0,
                });
            }
        }
        Ok(Self {
            sections: sections.into(),
            collapsed: graph.signal(HashSet::new()),
            selected: graph.signal(None),
        })
    }

    /// Returns whether an existing group is collapsed.
    #[must_use]
    pub fn is_collapsed(&self, key: &str) -> bool {
        self.collapsed.get().contains(key)
    }

    /// Updates a nonempty group by key without emitting a user action.
    pub fn set_collapsed(&self, key: &str, collapsed: bool) -> bool {
        self.sections
            .iter()
            .find(|section| section.count != 0 && section.key.as_ref() == key)
            .is_some_and(|section| self.collapse(Rc::clone(&section.key), collapsed))
    }

    fn collapse(&self, key: Rc<str>, collapsed: bool) -> bool {
        let mut changed = false;
        self.collapsed.update(|state| {
            changed = if collapsed {
                state.insert(key)
            } else {
                state.remove(&key)
            };
        });
        changed
    }

    /// Returns the stable group key and local index of the selection.
    #[must_use]
    pub fn selected(&self) -> Option<(Rc<str>, usize)> {
        self.selected.get()
    }

    /// Selects an existing local row or clears selection without emitting a user action.
    /// Folding a group does not clear its selection.
    pub fn set_selected(&self, selection: Option<(&str, usize)>) -> bool {
        let next = if let Some((key, index)) = selection {
            let Some(section) = self
                .sections
                .iter()
                .find(|s| s.key.as_ref() == key && index < s.count)
            else {
                return false;
            };
            Some((Rc::clone(&section.key), index))
        } else {
            None
        };
        if self.selected.get() == next {
            return false;
        }
        self.selected.set(next);
        true
    }

    /// Renders a lazy grouped list. `row_label` takes (section index, local row index).
    /// Constrain the viewport height; headings pin only when two rows fit.
    /// Call inside a reactive component or view so state changes update the projection.
    /// # Errors
    /// Rejects row heights outside 1..=1,000,000 logical pixels.
    pub fn view<Label: Into<Rc<str>>>(
        &self,
        row_height: f32,
        sticky: bool,
        row_label: impl Fn(usize, usize) -> Label + 'static,
        on_event: impl Fn(SectionListEvent) + 'static,
    ) -> Result<Element, UiError> {
        let collapsed = self.collapsed.get();
        let selected = self.selected();
        let rows = SectionRows::new(Rc::clone(&self.sections), sticky, |key| {
            collapsed.contains(key)
        });
        let event = Rc::new(on_event);
        let model = self.clone();
        rows.view(row_height, move |section, group, header, index| {
            let key = Rc::clone(&section.key);
            let event = Rc::clone(&event);
            match index {
                None => {
                    let expanded = (section.count != 0).then(|| !collapsed.contains(&key));
                    let model = model.clone();
                    let mut heading =
                        Element::text(format!("{}{}", TreeItem::marker(expanded), section.label))
                            .key(format!("heading:{key}"))
                            .background_token(ColorToken::Layer);
                    heading.role = Role::Group;
                    heading.tree_item = Some(Box::new(TreeItem {
                        label: Rc::clone(&section.label),
                        level: 0,
                        parent: None,
                        expanded,
                        change: expanded.map(|_| -> Box<dyn Fn(bool) -> bool> {
                            Box::new(move |open| {
                                if !model.collapse(Rc::clone(&key), !open) {
                                    return false;
                                }
                                event(SectionListEvent::Toggle {
                                    section: Rc::clone(&key),
                                    collapsed: !open,
                                });
                                true
                            })
                        }),
                        select: None,
                        loading: false,
                    }));
                    heading
                }
                Some(index) => {
                    let is_selected = selected
                        .as_ref()
                        .is_some_and(|(section, current)| *section == key && *current == index);
                    let label = row_label(group, index).into();
                    let selection = model.selected.clone();
                    let mut item = Element::text(Rc::clone(&label))
                        .key(format!("row:{index}:{key}"))
                        .padding(2.0)
                        .accessibility_state(AccessibilityState::Selected(is_selected))
                        .on_activate(move || {
                            selection.set(Some((Rc::clone(&key), index)));
                            event(SectionListEvent::Select {
                                section: Rc::clone(&key),
                                index,
                            });
                        });
                    if is_selected {
                        item = item.background_token(ColorToken::Selected);
                    }
                    item.role = Role::ListItem;
                    item.tree_item = Some(Box::new(TreeItem {
                        label,
                        level: 1,
                        parent: Some(header),
                        expanded: None,
                        change: None,
                        select: None,
                        loading: false,
                    }));
                    item
                }
            }
        })
    }
}
