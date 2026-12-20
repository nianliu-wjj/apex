//! Unified [`CommandRegistry`] powering Command Palette, menus, toolbars, and shortcut conflict detection.

use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use thiserror::Error;

/// Errors raised when registering or executing application commands.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum CommandError {
    /// Duplicate command identifier.
    #[error("command '{0}' is already registered")]
    DuplicateId(String),
    /// Conflicting shortcut binding within the same context.
    #[error("shortcut '{shortcut}' in context '{context}' conflicts with command '{existing}'")]
    ShortcutConflict {
        /// Shortcut chord string (e.g., `"Ctrl+S"`).
        shortcut: String,
        /// Context predicate tag (e.g., `"global"` or `"editor"`).
        context: String,
        /// Already bound command id.
        existing: String,
    },
    /// Attempted to execute an unknown command.
    #[error("unknown command '{0}'")]
    UnknownCommand(String),
}

/// Command metadata shared identically by Command Palette, menus, and toolbars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandEntry {
    id: String,
    title: String,
    category: String,
    description: String,
    shortcut: Option<String>,
    context: String,
}

impl CommandEntry {
    /// Creates a new command descriptor.
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        category: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            category: category.into(),
            description: description.into(),
            shortcut: None,
            context: String::from("global"),
        }
    }

    /// Attaches a shortcut binding in `context`.
    #[must_use]
    pub fn with_shortcut(
        mut self,
        shortcut: impl Into<String>,
        context: impl Into<String>,
    ) -> Self {
        self.shortcut = Some(shortcut.into());
        self.context = context.into();
        self
    }

    /// Command identifier.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Display title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Category label.
    #[must_use]
    pub fn category(&self) -> &str {
        &self.category
    }

    /// Description text.
    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }

    /// Optional bound shortcut chord.
    #[must_use]
    pub fn shortcut(&self) -> Option<&str> {
        self.shortcut.as_deref()
    }

    /// Active context name.
    #[must_use]
    pub fn context(&self) -> &str {
        &self.context
    }
}

type CommandHandler = Rc<dyn Fn()>;

/// Single source of truth for application actions, shortcut conflict detection, and fuzzy Command Palette search.
#[derive(Default)]
pub struct CommandRegistry {
    entries: BTreeMap<String, CommandEntry>,
    handlers: HashMap<String, CommandHandler>,
    bindings: HashMap<(String, String), String>,
}

impl CommandRegistry {
    /// Creates an empty command registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a command and handler, rejecting duplicate ids and conflicting shortcuts in the same context.
    ///
    /// # Errors
    /// Returns [`CommandError`] on duplicate id or conflicting shortcut.
    pub fn register(
        &mut self,
        entry: CommandEntry,
        handler: impl Fn() + 'static,
    ) -> Result<(), CommandError> {
        if self.entries.contains_key(&entry.id) {
            return Err(CommandError::DuplicateId(entry.id));
        }
        if let Some(shortcut) = &entry.shortcut {
            let key = (entry.context.clone(), shortcut.to_ascii_lowercase());
            if let Some(existing) = self.bindings.get(&key) {
                return Err(CommandError::ShortcutConflict {
                    shortcut: shortcut.clone(),
                    context: entry.context.clone(),
                    existing: existing.clone(),
                });
            }
            self.bindings.insert(key, entry.id.clone());
        }
        let id = entry.id.clone();
        self.entries.insert(id.clone(), entry);
        self.handlers.insert(id, Rc::new(handler));
        Ok(())
    }

    /// Rebinds a command's shortcut immediately, rejecting conflicts.
    ///
    /// # Errors
    /// Returns [`CommandError`] if the command is unknown or the new shortcut conflicts.
    pub fn rebind(
        &mut self,
        id: &str,
        new_shortcut: impl Into<String>,
    ) -> Result<(), CommandError> {
        let new_sc = new_shortcut.into();
        let entry = self
            .entries
            .get(id)
            .ok_or_else(|| CommandError::UnknownCommand(id.to_owned()))?;
        let ctx = entry.context.clone();
        let new_key = (ctx.clone(), new_sc.to_ascii_lowercase());
        if let Some(existing) = self.bindings.get(&new_key)
            && existing != id
        {
            return Err(CommandError::ShortcutConflict {
                shortcut: new_sc,
                context: ctx,
                existing: existing.clone(),
            });
        }
        if let Some(old_sc) = &entry.shortcut {
            self.bindings
                .remove(&(ctx.clone(), old_sc.to_ascii_lowercase()));
        }
        self.bindings.insert(new_key, id.to_owned());
        if let Some(mut_entry) = self.entries.get_mut(id) {
            mut_entry.shortcut = Some(new_sc);
        }
        Ok(())
    }

    /// Executes the registered handler for `id`.
    ///
    /// # Errors
    /// Returns [`CommandError::UnknownCommand`] if `id` is not registered.
    pub fn execute(&self, id: &str) -> Result<(), CommandError> {
        let handler = self
            .handlers
            .get(id)
            .ok_or_else(|| CommandError::UnknownCommand(id.to_owned()))?;
        handler();
        Ok(())
    }

    /// Fuzzy Command Palette search matching query tokens against id, category, title, and description.
    #[must_use]
    pub fn search(&self, query: &str) -> Vec<&CommandEntry> {
        let q = query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return self.entries.values().collect();
        }
        self.entries
            .values()
            .filter(|e| {
                e.title.to_ascii_lowercase().contains(&q)
                    || e.category.to_ascii_lowercase().contains(&q)
                    || e.id.to_ascii_lowercase().contains(&q)
                    || e.description.to_ascii_lowercase().contains(&q)
            })
            .collect()
    }
}
