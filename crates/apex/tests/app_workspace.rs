//! Workspace ownership and unsaved-document regressions.

use apex::app::{WindowRecord, WorkspaceManager, WorkspaceTab};

#[test]
fn reopening_a_tab_cannot_steal_it_or_discard_unsaved_state() {
    let mut workspace = WorkspaceManager::new();
    assert!(!workspace.open_tab("main", "draft", "Draft", "/draft"));
    workspace.open_window("main", "Editor");
    workspace.open_window("preview", "Preview");
    assert!(workspace.open_tab("main", "draft", "Draft", "/draft"));
    assert!(workspace.open_tab("main", "readme", "Readme", "/readme"));
    workspace.set_tab_dirty("draft", true);
    assert!(!workspace.activate_tab("preview", "draft"));
    assert!(!workspace.open_tab("preview", "draft", "Duplicate", "/other"));
    assert!(workspace.open_tab("main", "draft", "Duplicate", "/other"));
    workspace.open_window("main", "Editor Updated");

    assert_eq!(
        workspace.window("main").map(WindowRecord::title),
        Some("Editor Updated")
    );
    assert_eq!(
        workspace.window("main").and_then(WindowRecord::active_tab),
        Some("draft")
    );
    assert_eq!(
        workspace
            .window("preview")
            .and_then(WindowRecord::active_tab),
        None
    );
    assert_eq!(
        workspace.tab("draft").map(WorkspaceTab::route),
        Some("/draft")
    );
    assert!(workspace.has_unsaved_changes());
    assert_eq!(
        workspace.close_tab("draft", false),
        Err("unsaved changes in 'Draft'".to_owned())
    );
    assert_eq!(workspace.tab_count(), 2);
    assert_eq!(workspace.close_tab("draft", true), Ok(()));
    assert!(!workspace.has_unsaved_changes());
    assert_eq!(
        workspace.window("main").and_then(WindowRecord::active_tab),
        Some("readme")
    );
    assert_eq!(workspace.close_tab("draft", false), Ok(()));
    assert_eq!(workspace.close_tab("readme", false), Ok(()));
    assert_eq!(
        workspace.window("main").and_then(WindowRecord::active_tab),
        None
    );
    assert_eq!(workspace.window_count(), 2);
}
