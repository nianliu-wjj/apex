//! Capability-gated [`Plugin`] extension contract (M7 ecosystem stability foundation).

use std::collections::{BTreeMap, BTreeSet};

use thiserror::Error;

use crate::app::commands::{CommandEntry, CommandError, CommandRegistry};

/// Explicit capability granted to a plugin (deny-by-default ACL).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginCapability {
    /// Register commands in the unified [`CommandRegistry`].
    RegisterCommands,
    /// Register custom themes or design tokens.
    RegisterThemes,
    /// Register editor syntax/language extensions.
    RegisterLanguages,
    /// Register custom Inspector diagnostic panels.
    RegisterInspectorPanels,
}

/// Errors returned during plugin installation or capability enforcement.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum PluginError {
    /// Plugin with this id is already installed.
    #[error("plugin '{0}' is already installed")]
    AlreadyInstalled(String),
    /// Plugin attempted an action outside its declared capability ACL.
    #[error("plugin '{plugin}' lacks required capability {capability:?}")]
    PermissionDenied {
        /// Plugin identifier.
        plugin: String,
        /// Missing capability.
        capability: PluginCapability,
    },
    /// Command registration failed.
    #[error("command registration error: {0}")]
    Command(#[from] CommandError),
}

/// Controlled capability-checked context passed to [`Plugin::install`].
pub struct PluginContext<'a> {
    plugin_id: String,
    allowed: BTreeSet<PluginCapability>,
    commands: &'a mut CommandRegistry,
    registered_themes: &'a mut Vec<String>,
    registered_languages: &'a mut Vec<String>,
    registered_panels: &'a mut Vec<String>,
}

impl<'a> PluginContext<'a> {
    /// Registers an application command if [`PluginCapability::RegisterCommands`] was granted.
    ///
    /// # Errors
    /// Returns [`PluginError::PermissionDenied`] or [`PluginError::Command`].
    pub fn register_command(
        &mut self,
        entry: CommandEntry,
        handler: impl Fn() + 'static,
    ) -> Result<(), PluginError> {
        self.require(PluginCapability::RegisterCommands)?;
        self.commands.register(entry, handler)?;
        Ok(())
    }

    /// Registers a named theme if [`PluginCapability::RegisterThemes`] was granted.
    ///
    /// # Errors
    /// Returns [`PluginError::PermissionDenied`].
    pub fn register_theme(&mut self, theme_name: impl Into<String>) -> Result<(), PluginError> {
        self.require(PluginCapability::RegisterThemes)?;
        self.registered_themes.push(theme_name.into());
        Ok(())
    }

    /// Registers an editor language extension if [`PluginCapability::RegisterLanguages`] was granted.
    ///
    /// # Errors
    /// Returns [`PluginError::PermissionDenied`].
    pub fn register_language(&mut self, language_id: impl Into<String>) -> Result<(), PluginError> {
        self.require(PluginCapability::RegisterLanguages)?;
        self.registered_languages.push(language_id.into());
        Ok(())
    }

    /// Registers an Inspector diagnostic panel if [`PluginCapability::RegisterInspectorPanels`] was granted.
    ///
    /// # Errors
    /// Returns [`PluginError::PermissionDenied`].
    pub fn register_inspector_panel(
        &mut self,
        panel_id: impl Into<String>,
    ) -> Result<(), PluginError> {
        self.require(PluginCapability::RegisterInspectorPanels)?;
        self.registered_panels.push(panel_id.into());
        Ok(())
    }

    fn require(&self, cap: PluginCapability) -> Result<(), PluginError> {
        if self.allowed.contains(&cap) {
            Ok(())
        } else {
            Err(PluginError::PermissionDenied {
                plugin: self.plugin_id.clone(),
                capability: cap,
            })
        }
    }
}

/// Stable compile-time plugin trait decoupled from framework internals.
pub trait Plugin {
    /// Unique reverse-DNS or kebab-case plugin identifier.
    fn id(&self) -> &str;
    /// Installs extension points using capability-checked [`PluginContext`].
    ///
    /// # Errors
    /// Returns [`PluginError`] when denied or conflicting.
    fn install(&mut self, ctx: &mut PluginContext<'_>) -> Result<(), PluginError>;
    /// Cleans up resources on unload.
    fn uninstall(&mut self);
}

/// Host managing installed plugins, capability ACLs, and contributed extension points.
#[derive(Default)]
pub struct PluginHost {
    plugins: BTreeMap<String, Box<dyn Plugin>>,
    themes: Vec<String>,
    languages: Vec<String>,
    inspector_panels: Vec<String>,
}

impl PluginHost {
    /// Creates an empty plugin host.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Installs `plugin` with an explicit set of granted [`PluginCapability`] permissions.
    ///
    /// # Errors
    /// Returns [`PluginError`] if duplicate or if `install` fails.
    pub fn install(
        &mut self,
        mut plugin: Box<dyn Plugin>,
        capabilities: impl IntoIterator<Item = PluginCapability>,
        commands: &mut CommandRegistry,
    ) -> Result<(), PluginError> {
        let id = plugin.id().to_owned();
        if self.plugins.contains_key(&id) {
            return Err(PluginError::AlreadyInstalled(id));
        }
        let themes_checkpoint = self.themes.len();
        let languages_checkpoint = self.languages.len();
        let panels_checkpoint = self.inspector_panels.len();
        let mut ctx = PluginContext {
            plugin_id: id.clone(),
            allowed: capabilities.into_iter().collect(),
            commands,
            registered_themes: &mut self.themes,
            registered_languages: &mut self.languages,
            registered_panels: &mut self.inspector_panels,
        };
        if let Err(err) = plugin.install(&mut ctx) {
            self.themes.truncate(themes_checkpoint);
            self.languages.truncate(languages_checkpoint);
            self.inspector_panels.truncate(panels_checkpoint);
            return Err(err);
        }
        self.plugins.insert(id, plugin);
        Ok(())
    }

    /// Uninstalls a plugin by id, invoking [`Plugin::uninstall`].
    pub fn uninstall(&mut self, id: &str) -> bool {
        if let Some(mut plugin) = self.plugins.remove(id) {
            plugin.uninstall();
            return true;
        }
        false
    }

    /// Installed plugin count.
    #[must_use]
    pub fn len(&self) -> usize {
        self.plugins.len()
    }

    /// Returns whether zero plugins are installed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.plugins.is_empty()
    }

    /// Contributed theme names.
    #[must_use]
    pub fn themes(&self) -> &[String] {
        &self.themes
    }

    /// Contributed editor language ids.
    #[must_use]
    pub fn languages(&self) -> &[String] {
        &self.languages
    }

    /// Contributed Inspector panel ids.
    #[must_use]
    pub fn inspector_panels(&self) -> &[String] {
        &self.inspector_panels
    }
}
