//! Headless virtual tree projection, navigation and accessibility checks.

use anyhow::Context as _;
use apex_runtime::accesskit::{Action, ActionRequest, Role, TreeId};
use apex_runtime::{
    Accessibility, Element, NodeId, PhysicalSize, Point, PointerInput, Reactive, Scene, TreeEntry,
    TreeStep, Ui, UiError, ViewHost, VirtualTree,
};

const SIZE: PhysicalSize = PhysicalSize {
    width: 450,
    height: 180,
};
const SCALE: f64 = 1.5;

fn branch() -> impl Iterator<Item = TreeEntry> {
    [
        TreeEntry::new("root", "Folder", 0),
        TreeEntry::new("nested", "Nested", 1),
        TreeEntry::new("note", "Note", 2),
    ]
    .into_iter()
    .chain((0..99_997).map(|index| TreeEntry::new(format!("{index}"), format!("File {index}"), 1)))
}

fn sync<'a>(host: &'a mut ViewHost, scene: &mut Scene) -> anyhow::Result<&'a mut Ui> {
    host.sync(scene, SIZE, SCALE)?;
    host.ui_mut().context("UI")
}

#[test]
fn opens_a_large_tree_with_bounded_mounts_and_shared_actions() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let model = VirtualTree::new(&graph, branch().collect())?;
    assert!(model.set_expanded("nested", true));
    assert!(!model.set_expanded("missing", true));
    assert!(!model.set_expanded("note", true));
    let mut host = ViewHost::new(graph, move || {
        let model = model.clone();
        Element::component(move |_| {
            Ok(Element::column([
                model.view(20.0)?.height(80.0),
                Element::button("After", || {}),
            ]))
        })
    });
    let mut scene = Scene::default();
    let ui = sync(&mut host, &mut scene)?;
    let scope = ui.view().context("root scope")?;
    let group = ui.children(scope).context("group")?[0];
    let [tree, after] = *<&[_; 2]>::try_from(ui.children(group).context("tree and button")?)?;
    let folder = ui.children(tree).context("items")?[0];
    assert_eq!(ui.list_size(tree), Some(1));
    assert_eq!(ui.tree_item(folder), Some((0, Some(false))));

    let mut bridge = Accessibility::default();
    let update = bridge
        .update(ui, "Tree", SCALE)
        .context("initial semantics")?;
    assert!(
        update
            .nodes
            .iter()
            .any(|(_, node)| node.role() == Role::Tree)
    );
    let (folder_id, folder_node) = update
        .nodes
        .into_iter()
        .find(|(_, node)| node.role() == Role::TreeItem)
        .context("folder semantics")?;
    assert_eq!(folder_node.label(), Some("Folder"));
    assert_eq!(folder_node.level(), Some(0));
    assert_eq!(folder_node.is_expanded(), Some(false));
    let action = |action| ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: folder_id,
        data: None,
    };
    assert!(bridge.perform(ui, action(Action::Expand)));
    assert!(!bridge.perform(ui, action(Action::Expand)));
    let ui = sync(&mut host, &mut scene)?;
    assert_eq!(ui.list_size(tree), Some(100_000));
    assert_eq!(ui.children(tree).context("bounded mounts")?.len(), 8);
    assert_eq!(ui.children(tree).context("preserved root")?[0], folder);
    let update = bridge.update(ui, "Tree", SCALE).context("open semantics")?;
    let opened = update
        .nodes
        .iter()
        .find(|(id, _)| *id == folder_id)
        .context("folder delta")?
        .1
        .clone();
    assert_eq!(opened.is_expanded(), Some(true));
    assert!(opened.supports_action(Action::Collapse));
    assert!(
        update
            .nodes
            .iter()
            .any(|(_, node)| node.label() == Some("Note")
                && node.level() == Some(2)
                && node.is_expanded().is_none())
    );

    assert!(ui.focus_next(false));
    assert_eq!(ui.focused(), Some(tree));
    let focus = |ui: &Ui, name| assert_eq!(ui.focused().and_then(|id| ui.label(id)), Some(name));
    assert!(ui.tree_step(TreeStep::Next));
    focus(ui, "Folder");
    assert!(ui.tree_step(TreeStep::Child));
    focus(ui, "Nested");
    assert!(ui.tree_step(TreeStep::Child));
    focus(ui, "Note");
    assert!(ui.tree_step(TreeStep::Parent));
    focus(ui, "Nested");
    assert!(ui.tree_step(TreeStep::Last));
    let ui = sync(&mut host, &mut scene)?;
    focus(ui, "File 99996");
    assert!(ui.children(tree).context("last window")?.len() <= 8);
    assert!(ui.focus_next(false));
    assert_eq!(ui.focused(), Some(after));
    assert!(ui.focus_next(true));
    assert_eq!(ui.focused(), Some(tree));
    assert!(ui.tree_step(TreeStep::First));
    let ui = sync(&mut host, &mut scene)?;
    focus(ui, "Folder");
    assert!(ui.tree_step(TreeStep::Parent));
    let ui = sync(&mut host, &mut scene)?;
    assert_eq!(ui.list_size(tree), Some(1));
    focus(ui, "Folder");
    let point = Some(Point { x: 16.0, y: 10.0 });
    let _ = ui.pointer_input(PointerInput::Down { extend: false }, point)?;
    assert!(ui.pointer_input(PointerInput::Up, point)?);
    let ui = sync(&mut host, &mut scene)?;
    let nested: NodeId = ui.children(tree).context("remounted items")?[1];
    assert_eq!(ui.tree_item(nested), Some((1, Some(true))));
    assert_eq!(ui.list_size(tree), Some(100_000));
    Ok(())
}

#[test]
fn rejects_invalid_preorder_and_duplicate_keys() {
    let graph = Reactive::default();
    assert!(matches!(
        VirtualTree::new(&graph, vec![TreeEntry::new("x", "X", 1)]),
        Err(UiError::TreeLevel { index: 0, level: 1 })
    ));
    assert!(matches!(
        VirtualTree::new(
            &graph,
            vec![TreeEntry::new("x", "X", 0), TreeEntry::new("y", "Y", 2)]
        ),
        Err(UiError::TreeLevel { index: 1, level: 2 })
    ));
    assert!(matches!(
        VirtualTree::new(
            &graph,
            vec![
                TreeEntry::new("x", "X", 0),
                TreeEntry::new("x", "Other X", 1)
            ]
        ),
        Err(UiError::DuplicateKey(_))
    ));
}

#[test]
fn virtual_tree_replace_entries_preserves_expansion_by_stable_key() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let tree = VirtualTree::new(
        &graph,
        vec![
            TreeEntry::new("a", "Folder A", 0),
            TreeEntry::new("a1", "Child A1", 1),
            TreeEntry::new("b", "Folder B", 0),
            TreeEntry::new("b1", "Child B1", 1),
        ],
    )?;
    assert!(tree.set_expanded("b", true));
    assert!(tree.is_expanded("b"));
    assert!(!tree.is_expanded("a"));

    // 原地重排并插入新分支：原展开的 "b" 换位置后仍保持展开状态。
    tree.replace_entries(vec![
        TreeEntry::new("b", "Folder B Renamed", 0),
        TreeEntry::new("b1", "Child B1", 1),
        TreeEntry::new("b2", "Child B2", 1),
        TreeEntry::new("a", "Folder A", 0),
        TreeEntry::new("a1", "Child A1", 1),
    ])?;
    assert!(tree.is_expanded("b"));
    assert!(!tree.is_expanded("a"));

    let mut host = ViewHost::new(graph, move || {
        let tree = tree.clone();
        Element::component(move |_| Ok(tree.view(20.0)?.height(120.0)))
    });
    let mut scene = Scene::default();
    let ui = sync(&mut host, &mut scene)?;
    let scope = ui.view().context("root")?;
    let list_id = ui.children(scope).context("tree")?[0];
    // b(展开) + b1 + b2 + a(折叠) = 4 个可见项
    assert_eq!(ui.list_size(list_id), Some(4));
    Ok(())
}
