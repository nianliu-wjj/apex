//! Preorder validation and key-stable branch expansion.

use apex::components::{Element, TreeEntry, TreeStep, Ui, UiError, VirtualTree};
use apex::core::PhysicalSize;
use apex::reactive::Reactive;
use apex::scene::Scene;
use apex::text::TextSystem;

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

#[test]
fn keyboard_navigation_handles_empty_trees_leaf_edges_and_viewport_entry()
-> Result<(), Box<dyn std::error::Error>> {
    let graph = Reactive::default();
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    assert!(!ui.tree_step(TreeStep::Next));
    let empty = VirtualTree::new(&graph, Vec::new())?;
    ui.set_view(&mut scene, empty.view(20.0)?.height(100.0))?;
    ui.sync(&mut scene, PhysicalSize::new(300, 100), 1.0)?;
    let viewport = ui.view().ok_or("empty viewport")?;
    assert!(!ui.can_focus(viewport));
    assert!(!ui.focus(Some(viewport)));
    assert!(!ui.tree_step(TreeStep::Next));
    let tree = VirtualTree::new(
        &graph,
        vec![
            TreeEntry::new("first", "First", 0),
            TreeEntry::new("last", "Last", 0),
        ],
    )?;
    ui.set_view(&mut scene, tree.view(20.0)?.height(100.0))?;
    ui.sync(&mut scene, PhysicalSize::new(300, 100), 1.0)?;
    let viewport = ui.view().ok_or("viewport")?;
    assert!(ui.focus(Some(viewport)));
    assert!(ui.tree_step(TreeStep::Previous));
    let last = ui.focused().ok_or("last item")?;
    assert_eq!(ui.label(last), Some("Last"));
    assert_eq!(ui.tree_item(last), Some((0, None)));
    assert!(!ui.tree_step(TreeStep::Next));
    assert!(!ui.tree_step(TreeStep::Child));
    assert!(!ui.tree_step(TreeStep::Parent));
    assert!(!ui.set_tree_item_expanded(last, true));
    assert!(ui.focus(Some(viewport)));
    assert!(ui.tree_step(TreeStep::Child));
    let first = ui.focused().ok_or("first item")?;
    assert_eq!(ui.label(first), Some("First"));
    assert!(!ui.tree_step(TreeStep::Previous));
    assert_eq!(ui.tree_item(viewport), None);
    assert!(ui.focus(Some(viewport)));
    ui.set_view(&mut scene, empty.view(20.0)?.height(100.0))?;
    assert!(!ui.tree_step(TreeStep::Next));
    ui.sync(&mut scene, PhysicalSize::new(300, 100), 1.0)?;
    assert!(!ui.can_focus(viewport));
    ui.set_view(&mut scene, Element::button("ordinary", || {}))?;
    ui.sync(&mut scene, PhysicalSize::new(300, 100), 1.0)?;
    let ordinary = ui.view().ok_or("ordinary")?;
    assert!(ui.focus(Some(ordinary)));
    assert!(!ui.tree_step(TreeStep::First));
    assert!(!ui.set_tree_item_expanded(ordinary, true));
    Ok(())
}

#[test]
fn child_and_parent_steps_expand_then_descend_and_collapse_before_ascending()
-> Result<(), Box<dyn std::error::Error>> {
    fn settle(ui: &mut Ui, scene: &mut Scene, graph: &Reactive) -> Result<(), UiError> {
        loop {
            graph.flush(64);
            if !ui.apply_component_updates(scene)? {
                return ui.sync(scene, PhysicalSize::new(300, 200), 1.0).map(|_| ());
            }
        }
    }
    let graph = Reactive::default();
    let tree = VirtualTree::new(
        &graph,
        vec![
            TreeEntry::new("root", "Root", 0),
            TreeEntry::new("child", "Child", 1),
            TreeEntry::new("leaf", "Leaf", 2),
            TreeEntry::new("other", "Other", 0),
        ],
    )?;
    let mut scene = Scene::default();
    let mut ui = Ui::with_reactive(&mut scene, TextSystem::new(), graph.clone())?;
    ui.set_view(
        &mut scene,
        Element::component({
            let tree = tree.clone();
            move |_| tree.view(20.0).map(|view| view.height(200.0).key("tree"))
        }),
    )?;
    settle(&mut ui, &mut scene, &graph)?;
    let root = ui.find_by_key("k:root").ok_or("root")?;
    assert_eq!(ui.label(root), Some("Root"));
    assert_eq!(ui.tree_item(root), Some((0, Some(false))));
    assert!(ui.focus(Some(root)));
    assert!(ui.tree_step(TreeStep::Child));
    settle(&mut ui, &mut scene, &graph)?;
    assert_eq!(ui.focused(), Some(root));
    assert_eq!(ui.tree_item(root), Some((0, Some(true))));
    assert!(ui.tree_step(TreeStep::Child));
    let child = ui.focused().ok_or("child")?;
    assert_eq!(ui.label(child), Some("Child"));
    assert!(ui.tree_step(TreeStep::Child));
    settle(&mut ui, &mut scene, &graph)?;
    assert!(ui.tree_step(TreeStep::Child));
    let leaf = ui.focused().ok_or("leaf")?;
    assert_eq!(ui.tree_item(leaf), Some((2, None)));
    assert!(ui.tree_step(TreeStep::Parent));
    assert_eq!(ui.focused(), Some(child));
    assert!(ui.tree_step(TreeStep::Parent));
    settle(&mut ui, &mut scene, &graph)?;
    assert_eq!(ui.tree_item(child), Some((1, Some(false))));
    assert_eq!(ui.focused(), Some(child));
    assert_eq!(ui.tree_item(leaf), None);
    assert!(ui.tree_step(TreeStep::Parent));
    assert_eq!(ui.focused(), Some(root));
    assert!(ui.tree_step(TreeStep::Parent));
    settle(&mut ui, &mut scene, &graph)?;
    assert_eq!(ui.tree_item(root), Some((0, Some(false))));
    assert_eq!(ui.focused(), Some(root));
    Ok(())
}
