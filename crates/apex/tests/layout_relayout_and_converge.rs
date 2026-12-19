//! Tests for relayout boundaries (subtree-only layout) and single-frame multi-pass convergence.

use std::cell::Cell;

use apex::core::NodeId;
use apex::layout::style::{Dimension, FlexDirection};
use apex::layout::{AvailableSpace, LayoutTree, Measurement, Size, Style};
use apex::scene::{Node, Scene};

fn fixed_style(w: f32, h: f32) -> Style {
    Style {
        size: Size {
            width: Dimension::length(w),
            height: Dimension::length(h),
        },
        ..Style::DEFAULT
    }
}

#[test]
fn relayout_boundary_isolates_subtree_recomputation_from_siblings()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let root = scene.insert(None, Node::default())?;
    let left_boundary = scene.insert(Some(root), Node::default())?;
    let left_leaf = scene.insert(Some(left_boundary), Node::default())?;
    let right_sibling = scene.insert(Some(root), Node::default())?;

    let mut root_style = fixed_style(400.0, 200.0);
    root_style.flex_direction = FlexDirection::Row;
    let mut tree = LayoutTree::new(root, root_style)?;
    tree.append(root, left_boundary, fixed_style(200.0, 200.0))?;
    tree.append(left_boundary, left_leaf, Style::DEFAULT)?;
    tree.append(root, right_sibling, Style::DEFAULT)?;
    tree.set_relayout_boundary(left_boundary, true)?;

    let space = Size {
        width: AvailableSpace::Definite(400.0),
        height: AvailableSpace::Definite(200.0),
    };
    let left_measures = Cell::new(0usize);
    let right_measures = Cell::new(0usize);
    let leaf_width = Cell::new(80.0_f32);

    tree.compute(space, |id, _, _| {
        if id == left_leaf {
            left_measures.set(left_measures.get() + 1);
            return Some(Measurement::with_all(
                Size {
                    width: leaf_width.get(),
                    height: 30.0,
                },
                None,
            ));
        }
        if id == right_sibling {
            right_measures.set(right_measures.get() + 1);
            return Some(Measurement::with_all(
                Size {
                    width: 100.0,
                    height: 30.0,
                },
                None,
            ));
        }
        None
    })?;
    let right_before = right_measures.get();
    assert!(right_before >= 1);

    // 仅标脏边界内的左叶节点，增量重排应只触及 left_boundary 子树，右兄弟测量次数不增加。
    leaf_width.set(120.0);
    tree.invalidate(left_leaf)?;
    let pass_nodes = tree.compute_incremental(space, |id, _, _| {
        if id == left_leaf {
            left_measures.set(left_measures.get() + 1);
            return Some(Measurement::with_all(
                Size {
                    width: leaf_width.get(),
                    height: 30.0,
                },
                None,
            ));
        }
        if id == right_sibling {
            right_measures.set(right_measures.get() + 1);
            return Some(Measurement::with_all(
                Size {
                    width: 100.0,
                    height: 30.0,
                },
                None,
            ));
        }
        None
    })?;

    assert_eq!(right_measures.get(), right_before);
    assert!(
        pass_nodes < 4,
        "expected subtree-only layout, got {pass_nodes}"
    );
    let rect = tree.rect(left_leaf).ok_or("left leaf rect")?;
    assert!((rect.size()[0] - 120.0).abs() < 0.01);
    Ok(())
}

#[test]
fn single_frame_multipass_convergence_stabilizes_within_max_passes()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let root = scene.insert(None, Node::default())?;
    let child = scene.insert(Some(root), Node::default())?;
    let mut tree = LayoutTree::new(root, fixed_style(300.0, 200.0))?;
    tree.append(root, child, fixed_style(50.0, 40.0))?;

    let space = Size {
        width: AvailableSpace::Definite(300.0),
        height: AvailableSpace::Definite(200.0),
    };
    let mut passes = 0u32;
    let report = tree.compute_convergent(
        space,
        3,
        |_, _, _| None,
        |layout, pass| {
            passes = pass;
            // 第 1 趟模拟“内容决定尺寸”，要求同帧 discard 并扩容到 140px，第 2 趟稳定收敛。
            if pass == 1 {
                let _ = layout.set_style(child, fixed_style(140.0, 40.0));
                true
            } else {
                false
            }
        },
    )?;

    assert_eq!(report.passes(), 2);
    assert!(report.converged());
    assert_eq!(passes, 2);
    let rect = tree.rect(child).ok_or("child rect")?;
    assert!((rect.size()[0] - 140.0).abs() < 0.01);

    // 始终要求 discard 时必须在 max_passes 截断防止活锁。
    let capped = tree.compute_convergent(space, 2, |_, _, _| None, |_, _| true)?;
    assert_eq!(capped.passes(), 2);
    assert!(!capped.converged());
    let _ = NodeId::default();
    Ok(())
}
