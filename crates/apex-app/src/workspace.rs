//! Multi-window and multi-tab [`WorkspaceManager`] with resident inactive document tabs and unsaved guards.

use std::collections::BTreeMap;

/// Descriptor of an open application window tracked by [`WorkspaceManager`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowRecord {
    id: String,
    title: String,
    active_tab: Option<String>,
}

impl WindowRecord {
    /// Window identifier.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Window title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Active document tab id displayed in this window.
    #[must_use]
    pub fn active_tab(&self) -> Option<&str> {
        self.active_tab.as_deref()
    }
}

/// Document tab kept resident when inactive (matching LiveMD / motty multi-tab architecture).
#[derive(
    Debug, Clone, PartialEq, Eq, apex_macros::Builder, apex_macros::Validate, apex_macros::ToString,
)]
pub struct WorkspaceTab {
    #[validate(not_empty)]
    id: String,
    #[validate(not_empty)]
    title: String,
    #[validate(not_empty)]
    route: String,
    #[apex(default)]
    dirty: bool,
    #[validate(not_empty)]
    window_id: String,
}

impl WorkspaceTab {
    /// Tab identifier.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Tab display title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Bound route path.
    #[must_use]
    pub fn route(&self) -> &str {
        &self.route
    }

    /// True if the tab has unsaved modifications.
    #[must_use]
    pub const fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Owning window id.
    #[must_use]
    pub fn window_id(&self) -> &str {
        &self.window_id
    }
}

/// Manages multiple windows, isolated per-window active tabs, resident inactive tabs, and unsaved close protection.
#[derive(Debug, Default, Clone)]
pub struct WorkspaceManager {
    windows: BTreeMap<String, WindowRecord>,
    tabs: BTreeMap<String, WorkspaceTab>,
}

impl WorkspaceManager {
    /// Creates an empty workspace manager.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Opens or updates a window entry.
    pub fn open_window(&mut self, id: impl Into<String>, title: impl Into<String>) {
        let id_str = id.into();
        let window = self
            .windows
            .entry(id_str.clone())
            .or_insert_with(|| WindowRecord {
                id: id_str,
                title: String::new(),
                active_tab: None,
            });
        window.title = title.into();
    }

    /// Opens a tab in `window_id` and activates it while keeping previous tabs resident.
    /// Reopening a resident tab preserves its state. Returns false if its ID belongs to another
    /// window or the requested window does not exist.
    pub fn open_tab(
        &mut self,
        window_id: &str,
        tab_id: impl Into<String>,
        title: impl Into<String>,
        route: impl Into<String>,
    ) -> bool {
        let Some(window) = self.windows.get_mut(window_id) else {
            return false;
        };
        let id = tab_id.into();
        if let Some(tab) = self.tabs.get(&id) {
            if tab.window_id != window_id {
                return false;
            }
            window.active_tab = Some(id);
            return true;
        }
        self.tabs.insert(
            id.clone(),
            WorkspaceTab {
                id: id.clone(),
                title: title.into(),
                route: route.into(),
                dirty: false,
                window_id: window_id.to_owned(),
            },
        );
        window.active_tab = Some(id);
        true
    }

    /// Marks whether `tab_id` has unsaved edits.
    pub fn set_tab_dirty(&mut self, tab_id: &str, dirty: bool) {
        if let Some(tab) = self.tabs.get_mut(tab_id) {
            tab.dirty = dirty;
        }
    }

    /// Switches active tab in `window_id` without destroying other resident tabs.
    pub fn activate_tab(&mut self, window_id: &str, tab_id: &str) -> bool {
        let belongs = self
            .tabs
            .get(tab_id)
            .is_some_and(|t| t.window_id == window_id);
        if belongs && let Some(win) = self.windows.get_mut(window_id) {
            win.active_tab = Some(tab_id.to_owned());
            return true;
        }
        false
    }

    /// Attempts to close `tab_id`; returns `Err` when `dirty && !force` to protect unsaved edits.
    ///
    /// # Errors
    /// Returns the tab title when unsaved confirmation is required.
    pub fn close_tab(&mut self, tab_id: &str, force: bool) -> Result<(), String> {
        let Some(tab) = self.tabs.get(tab_id) else {
            return Ok(());
        };
        if tab.dirty && !force {
            return Err(format!("unsaved changes in '{}'", tab.title));
        }
        let win_id = tab.window_id.clone();
        self.tabs.remove(tab_id);
        if let Some(win) = self.windows.get_mut(&win_id)
            && win.active_tab.as_deref() == Some(tab_id)
        {
            win.active_tab = self
                .tabs
                .values()
                .find(|t| t.window_id == win_id)
                .map(|t| t.id.clone());
        }
        Ok(())
    }

    /// Returns true if any resident tab across all windows has unsaved edits.
    #[must_use]
    pub fn has_unsaved_changes(&self) -> bool {
        self.tabs.values().any(|t| t.dirty)
    }

    /// Looks up a window record.
    #[must_use]
    pub fn window(&self, window_id: &str) -> Option<&WindowRecord> {
        self.windows.get(window_id)
    }

    /// Looks up a resident tab.
    #[must_use]
    pub fn tab(&self, tab_id: &str) -> Option<&WorkspaceTab> {
        self.tabs.get(tab_id)
    }

    /// Returns total open window count.
    #[must_use]
    pub fn window_count(&self) -> usize {
        self.windows.len()
    }

    /// Returns total resident tab count across all windows.
    #[must_use]
    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }
}
