//! Layout mutations reject invalid identities without invalidating valid results.

use apex::core::NodeId;
use apex::layout::style_helpers::length;
use apex::layout::{AvailableSpace, LayoutError, LayoutTree, Size, Style};
use apex::scene::{Node, Scene};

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

#[test]
fn fixed_attached_subtree_uses_viewport_and_stops_logical_offsets()
-> Result<(), Box<dyn std::error::Error>> {
    use apex::layout::style::Position;
    use apex::layout::style_helpers::percent;
    let mut scene = Scene::default();
    let root = scene.insert(None, Node::default())?;
    let ancestor = scene.insert(Some(root), Node::default())?;
    let fixed = scene.insert(Some(ancestor), Node::default())?;
    let slot = scene.insert(Some(fixed), Node::default())?;
    let mut tree = LayoutTree::new(root, Style::default())?;
    let mut hidden = Style {
        position: Position::Absolute,
        size: Size {
            width: length(0.0),
            height: length(0.0),
        },
        ..Style::default()
    };
    hidden.inset.left = length(37.0);
    hidden.inset.top = length(29.0);
    tree.append(root, ancestor, hidden)?;
    let mut style = Style {
        position: Position::Fixed,
        size: Size {
            width: percent(1.0),
            height: percent(1.0),
        },
        ..Style::default()
    };
    style.inset.left = length(0.0);
    style.inset.top = length(0.0);
    tree.append(ancestor, fixed, style.clone())?;
    tree.append(
        fixed,
        slot,
        Style {
            size: Size {
                width: percent(0.5),
                height: length(30.0),
            },
            ..Style::default()
        },
    )?;
    tree.set_fixed_root(fixed, true)?;
    for (w, h) in [(200.0, 120.0), (120.0, 80.0)] {
        tree.compute_incremental(
            Size {
                width: AvailableSpace::Definite(w),
                height: AvailableSpace::Definite(h),
            },
            |_, _, _| None,
        )?;
        assert_eq!(
            tree.rect(fixed).ok_or("fixed rect")?.edges(),
            [0.0, 0.0, w, h]
        );
        assert_eq!(
            tree.rect(slot).ok_or("slot rect")?.edges(),
            [0.0, 0.0, w / 2.0, 30.0]
        );
        assert_eq!(tree.content_rect(slot), tree.rect(slot));
        tree.invalidate(slot)?;
    }
    tree.set_fixed_root(fixed, false)?;
    style.position = Position::Absolute;
    tree.set_style(fixed, style)?;
    tree.compute(
        Size {
            width: AvailableSpace::Definite(120.0),
            height: AvailableSpace::Definite(80.0),
        },
        |_, _, _| None,
    )?;
    assert!(tree.rect(fixed).is_none());
    tree.remove_leaf(slot)?;
    tree.remove_leaf(fixed)?;
    Ok(())
}

#[test]
fn nested_fixed_roots_recompute_after_their_fixed_parent() -> Result<(), Box<dyn std::error::Error>>
{
    use apex::layout::style::Position;
    use apex::layout::style_helpers::percent;
    let mut scene = Scene::default();
    let root = scene.insert(None, Node::default())?;
    let outer = scene.insert(Some(root), Node::default())?;
    let inner = scene.insert(Some(outer), Node::default())?;
    let mut tree = LayoutTree::new(root, Style::default())?;
    let mut style = Style {
        position: Position::Fixed,
        size: Size {
            width: percent(1.0),
            height: percent(1.0),
        },
        ..Style::default()
    };
    style.inset.left = length(0.0);
    style.inset.top = length(0.0);
    tree.append(root, outer, style.clone())?;
    tree.append(outer, inner, style)?;
    tree.set_fixed_root(inner, true)?;
    tree.set_fixed_root(outer, true)?;
    tree.compute(
        Size {
            width: AvailableSpace::Definite(97.5),
            height: AvailableSpace::Definite(61.25),
        },
        |_, _, _| None,
    )?;
    assert_eq!(tree.rect(inner), tree.rect(outer));
    assert_eq!(
        tree.rect(inner).ok_or("inner")?.edges(),
        [0.0, 0.0, 97.5, 61.25]
    );
    Ok(())
}
