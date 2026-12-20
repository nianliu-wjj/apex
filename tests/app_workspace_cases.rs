//! Workspace invalid IDs, active-tab fallbacks, and unsaved close protection.
use apex::app::WorkspaceManager;

#[test]
fn invalid_window_and_tab_operations_keep_resident_state() -> Result<(), String> {
    let mut workspace = WorkspaceManager::new();
    assert!(!workspace.open_tab("missing", "a", "A", "/a"));
    workspace.open_window("one", "One");
    workspace.open_window("two", "Two");
    workspace.open_window("one", "Updated");
    assert_eq!(workspace.window_count(), 2);
    assert!(workspace.open_tab("one", "a", "A", "/a"));
    assert!(workspace.open_tab("one", "b", "B", "/b"));
    assert!(!workspace.open_tab("two", "a", "Other", "/other"));
    assert!(!workspace.activate_tab("two", "a"));
    assert!(!workspace.activate_tab("one", "missing"));
    workspace.set_tab_dirty("missing", true);
    workspace.set_tab_dirty("a", true);
    assert!(workspace.has_unsaved_changes());
    assert!(workspace.close_tab("a", false).is_err());
    workspace.close_tab("missing", false)?;
    workspace.close_tab("b", false)?;
    assert_eq!(
        workspace.window("one").ok_or("window")?.active_tab(),
        Some("a")
    );
    let tab = workspace.tab("a").ok_or("tab")?;
    assert_eq!(
        (
            tab.id(),
            tab.title(),
            tab.route(),
            tab.window_id(),
            tab.is_dirty()
        ),
        ("a", "A", "/a", "one", true)
    );
    let window = workspace.window("one").ok_or("window")?;
    assert_eq!((window.id(), window.title()), ("one", "Updated"));
    workspace.close_tab("a", true)?;
    assert_eq!(workspace.tab_count(), 0);
    assert_eq!(workspace.window("one").ok_or("window")?.active_tab(), None);
    Ok(())
}
