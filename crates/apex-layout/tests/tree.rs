//! Layout mutations reject invalid identities without invalidating valid results.

use apex_core::NodeId;
use apex_layout::style_helpers::length;
use apex_layout::{AvailableSpace, LayoutError, LayoutTree, Size, Style};
use apex_scene::{Node, Scene};

#[test]
fn layout_errors_and_equal_mutations_preserve_retained_results()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let root = scene.insert(None, Node::default())?;
    let child = scene.insert(Some(root), Node::default())?;
    let style = Style {
        size: Size {
            width: length(20.0),
            height: length(30.0),
        },
        ..Style::default()
    };
    let mut tree = LayoutTree::new(root, style.clone())?;
    assert!(matches!(
        tree.append(NodeId::default(), child, Style::default()),
        Err(LayoutError::Missing(_))
    ));
    tree.append(root, child, style.clone())?;
    assert!(matches!(
        tree.append(root, child, style.clone()),
        Err(LayoutError::Duplicate(_))
    ));
    assert!(matches!(
        tree.remove_leaf(root),
        Err(LayoutError::NotRemovable(_))
    ));
    assert!(matches!(
        tree.reorder_children(root, &[]),
        Err(LayoutError::InvalidOrder)
    ));
    assert!(matches!(
        tree.reorder_children(root, &[child, child]),
        Err(LayoutError::InvalidOrder)
    ));
    assert!(matches!(
        tree.set_style(NodeId::default(), style.clone()),
        Err(LayoutError::Missing(_))
    ));
    assert!(matches!(
        tree.invalidate(NodeId::default()),
        Err(LayoutError::Missing(_))
    ));
    assert_eq!(tree.size(child), None);
    tree.compute(
        Size {
            width: AvailableSpace::MaxContent,
            height: AvailableSpace::MaxContent,
        },
        |_, _, _| None,
    )?;
    tree.set_style(child, style)?;
    tree.reorder_children(root, &[child])?;
    assert!(tree.size(child).is_some());
    assert_eq!(tree.rect(NodeId::default()), None);
    assert_eq!(tree.size(NodeId::default()), None);
    assert_eq!(tree.content_rect(NodeId::default()), None);
    assert_eq!(tree.snapped_rect(child, f32::INFINITY), None);
    tree.remove_leaf(child)?;
    assert_eq!(tree.rect(child), None);
    assert!(matches!(
        tree.remove_leaf(child),
        Err(LayoutError::Missing(_))
    ));
    Ok(())
}
