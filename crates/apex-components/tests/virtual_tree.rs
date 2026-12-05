//! Preorder validation and key-stable branch expansion.

use apex_components::{TreeEntry, UiError, VirtualTree};
use apex_reactive::Reactive;

#[test]
fn rejects_duplicate_keys_invalid_roots_level_jumps_and_excess_depth() {
    let graph = Reactive::default();
    assert!(matches!(
        VirtualTree::new(
            &graph,
            vec![
                TreeEntry::new("same", "a", 0),
                TreeEntry::new("same", "b", 0)
            ]
        ),
        Err(UiError::DuplicateKey(_))
    ));
    assert!(matches!(
        VirtualTree::new(&graph, vec![TreeEntry::new("a", "a", 1)]),
        Err(UiError::TreeLevel { index: 0, level: 1 })
    ));
    assert!(matches!(
        VirtualTree::new(
            &graph,
            vec![TreeEntry::new("a", "a", 0), TreeEntry::new("b", "b", 2)]
        ),
        Err(UiError::TreeLevel { index: 1, level: 2 })
    ));
    let entries = (0_u8..=64)
        .map(|level| TreeEntry::new(level.to_string(), "node", level))
        .collect();
    assert!(matches!(
        VirtualTree::new(&graph, entries),
        Err(UiError::TreeLevel {
            index: 64,
            level: 64
        })
    ));
}

#[test]
fn expansion_is_idempotent_and_refresh_removes_only_obsolete_branches() -> Result<(), UiError> {
    let graph = Reactive::default();
    let tree = VirtualTree::new(
        &graph,
        vec![
            TreeEntry::new("root", "root", 0),
            TreeEntry::new("child", "child", 1),
            TreeEntry::new("leaf", "leaf", 2),
        ],
    )?;
    assert!(!tree.is_expanded("root"));
    assert!(!tree.set_expanded("missing", true));
    assert!(!tree.set_expanded("leaf", true));
    assert!(tree.set_expanded("root", true));
    assert!(!tree.set_expanded("root", true));
    assert!(tree.set_expanded("child", true));
    assert!(tree.set_expanded("root", false));
    assert!(tree.is_expanded("child"));
    assert!(!tree.set_expanded("root", false));
    assert!(
        tree.replace_entries(vec![TreeEntry::new("bad", "bad", 1)])
            .is_err()
    );
    assert!(tree.is_expanded("child"));
    tree.replace_entries(vec![
        TreeEntry::new("root", "updated", 0),
        TreeEntry::new("child", "now leaf", 1),
    ])?;
    assert!(!tree.is_expanded("child"));
    assert!(tree.view(20.0).is_ok());
    assert!(tree.view(0.0).is_err());
    tree.replace_entries(Vec::new())?;
    assert!(tree.view(20.0).is_ok());
    Ok(())
}
