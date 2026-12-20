//! Plugin capability enforcement, contribution rollback, duplicate install, and unload.
use apex::app::*;
use std::{cell::Cell, rc::Rc};

struct Extension {
    fail: bool,
    unloaded: Rc<Cell<bool>>,
}
impl Plugin for Extension {
    fn id(&self) -> &str {
        "extension"
    }
    fn install(&mut self, context: &mut PluginContext<'_>) -> Result<(), PluginError> {
        context.register_theme("theme")?;
        context.register_language("language")?;
        context.register_inspector_panel("panel")?;
        if self.fail {
            context.register_command(
                CommandEntry::new("command", "Command", "Tests", "description"),
                || {},
            )?;
        }
        Ok(())
    }
    fn uninstall(&mut self) {
        self.unloaded.set(true);
    }
}

#[test]
fn denied_capabilities_rollback_contributions_and_success_unloads() -> Result<(), PluginError> {
    let mut host = PluginHost::new();
    let mut commands = CommandRegistry::new();
    let unloaded = Rc::new(Cell::new(false));
    assert!(host.is_empty());
    let caps = [
        PluginCapability::RegisterThemes,
        PluginCapability::RegisterLanguages,
        PluginCapability::RegisterInspectorPanels,
    ];
    for count in 0..=3 {
        let plugin = Box::new(Extension {
            fail: true,
            unloaded: unloaded.clone(),
        });
        assert!(matches!(
            host.install(plugin, caps[..count].iter().copied(), &mut commands),
            Err(PluginError::PermissionDenied { .. })
        ));
        assert!(
            host.themes().is_empty()
                && host.languages().is_empty()
                && host.inspector_panels().is_empty()
        );
    }
    host.install(
        Box::new(Extension {
            fail: false,
            unloaded: unloaded.clone(),
        }),
        caps,
        &mut commands,
    )?;
    assert_eq!(host.len(), 1);
    assert_eq!(host.themes(), &["theme"]);
    assert_eq!(host.languages(), &["language"]);
    assert_eq!(host.inspector_panels(), &["panel"]);
    assert!(
        host.install(
            Box::new(Extension {
                fail: false,
                unloaded: unloaded.clone()
            }),
            caps,
            &mut commands
        )
        .is_err()
    );
    assert!(!host.uninstall("missing"));
    assert!(host.uninstall("extension"));
    assert!(unloaded.get());
    Ok(())
}
