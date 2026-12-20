//! V5 tests for isolated layout domains (`LayoutDomainManager`, `has_definite_box`) and
//! incremental relayout boundary containment (`compute_incremental`).

use std::collections::HashMap;

use apex::layout::style_helpers::length;
use apex::layout::{
    AvailableSpace, LayoutDomainKind, LayoutDomainManager, LayoutTree, Size, Style,
    has_definite_box,
};
use apex::scene::{Node, Scene};

#[test]
fn layout_domains_isolate_dirty_scroll_and_overlay_subtrees()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let root = scene.insert(None, Node::default())?;
    let scroll_box = scene.insert(Some(root), Node::default())?;
    let scroll_child = scene.insert(Some(scroll_box), Node::default())?;
    let sibling_panel = scene.insert(Some(root), Node::default())?;
    let sibling_child = scene.insert(Some(sibling_panel), Node::default())?;

    let parents = HashMap::from([
        (scroll_box, root),
        (scroll_child, scroll_box),
        (sibling_panel, root),
        (sibling_child, sibling_panel),
    ]);

    let definite = Style {
        size: Size {
            width: length(300.0),
            height: length(200.0),
        },
        ..Style::default()
    };
    assert!(has_definite_box(&definite));
    assert!(!has_definite_box(&Style::default()));

    let mut domains = LayoutDomainManager::new();
    domains.register_domain(root, LayoutDomainKind::Root, false, false);
    domains.register_domain(scroll_box, LayoutDomainKind::ScrollViewport, true, true);
    domains.register_domain(sibling_panel, LayoutDomainKind::DataGrid, true, true);
    domains.clear_all_dirty();

    // 滚动域内子节点失效仅脏滚动域，不波及兄弟 DataGrid 域。
    let dirty = domains.mark_node_dirty(scroll_child, |id| parents.get(&id).copied());
    assert_eq!(dirty, Some(scroll_box));
    assert_eq!(domains.dirty_domains(), vec![scroll_box]);
    assert!(domains.domain(sibling_panel).is_some_and(|d| !d.is_dirty()));

    // 验证真实 LayoutTree::compute_incremental 仅重排脏域子树，节点数显著小于全树。
    let mut tree = LayoutTree::new(root, definite.clone())?;
    tree.append(root, scroll_box, definite.clone())?;
    tree.append(scroll_box, scroll_child, Style::default())?;
    tree.append(root, sibling_panel, definite)?;
    tree.append(sibling_panel, sibling_child, Style::default())?;
    tree.set_relayout_boundary(scroll_box, true)?;
    tree.set_relayout_boundary(sibling_panel, true)?;

    let space = Size {
        width: AvailableSpace::Definite(800.0),
        height: AvailableSpace::Definite(600.0),
    };
    let full_nodes = tree.compute_incremental(space, |_, _, _| None)?;
    assert_eq!(full_nodes, 5);

    tree.invalidate(scroll_child)?;
    let partial_nodes = tree.compute_incremental(space, |_, _, _| None)?;
    assert_eq!(partial_nodes, 2);
    assert!(partial_nodes < full_nodes);
    Ok(())
}
