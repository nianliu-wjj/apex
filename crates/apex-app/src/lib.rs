//! Application-layer framework for Apex: guarded [`Navigator`], reactive [`Store`],
//! typed [`AppBus`], unified [`CommandRegistry`] / Command Palette, multi-window
//! [`WorkspaceManager`], runtime [`I18n`] with RTL, atomic [`SettingsStore`], plugins, and host drivers.

mod bus;
mod commands;
mod host_driver;
mod i18n;
mod navigator;
mod persist;
mod plugin;
mod store;
mod workspace;

pub use bus::{AppBus, Subscription};
pub use commands::{CommandEntry, CommandError, CommandRegistry};
pub use host_driver::{HostDriver, HostEvent, HostSurfaceKind, HostTickResult};
pub use i18n::{I18n, LocaleCatalog, PluralForms};
pub use navigator::{GuardOutcome, NavNode, NavSnapshot, NavTarget, NavToken, Navigator};
pub use persist::{PersistError, SettingsStore};
pub use plugin::{Plugin, PluginCapability, PluginContext, PluginError, PluginHost};
pub use store::{Store, StorePlugin, StoreRegistry};
pub use workspace::{WindowRecord, WorkspaceManager, WorkspaceTab};
