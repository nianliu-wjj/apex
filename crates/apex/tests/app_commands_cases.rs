//! Command registration conflicts, rebinding, execution, and search fields.
use apex::app::{CommandEntry, CommandError, CommandRegistry};
use std::{cell::Cell, rc::Rc};

#[test]
fn command_conflicts_are_atomic_and_rebinding_releases_old_shortcut() -> Result<(), CommandError> {
    let calls = Rc::new(Cell::new(0));
    let count = calls.clone();
    let mut registry = CommandRegistry::new();
    let entry = CommandEntry::new("save", "Save", "File", "Write document")
        .with_shortcut("Ctrl+S", "editor");
    assert_eq!(
        (
            entry.id(),
            entry.title(),
            entry.category(),
            entry.description(),
            entry.shortcut(),
            entry.context()
        ),
        (
            "save",
            "Save",
            "File",
            "Write document",
            Some("Ctrl+S"),
            "editor"
        )
    );
    registry.register(entry.clone(), move || count.set(count.get() + 1))?;
    assert!(registry.register(entry, || {}).is_err());
    assert!(
        registry
            .register(
                CommandEntry::new("other", "Other", "Other", "Other")
                    .with_shortcut("ctrl+s", "editor"),
                || {}
            )
            .is_err()
    );
    registry.rebind("save", "Ctrl+W")?;
    registry.rebind("save", "ctrl+w")?;
    registry.register(
        CommandEntry::new("other", "Other", "Other", "Other").with_shortcut("Ctrl+S", "editor"),
        || {},
    )?;
    assert!(registry.rebind("save", "Ctrl+S").is_err());
    assert!(registry.rebind("missing", "x").is_err());
    assert!(registry.execute("missing").is_err());
    registry.execute("save")?;
    assert_eq!(calls.get(), 1);
    for query in ["save", "FILE", "write"] {
        assert_eq!(registry.search(query)[0].id(), "save");
    }
    assert_eq!(registry.search(" ").len(), 2);
    assert!(registry.search("missing").is_empty());
    Ok(())
}
