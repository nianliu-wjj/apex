//! Full dnd-kit-inspired component drag-and-drop & optimistic sorting verification suite
//! matching `docs/IMPLEMENTATION.md` §20.10.12.

use std::time::{Duration, Instant};

use apex_core::{Point, Rect};
use apex_runtime::dnd::{
    Accept, Activation, CollisionKind, DndManager, DragModifier, DragPayload, DragSource,
    DragStatus, DropTarget, KeyboardDragKey, SortPreview, detect_collision, resolve_best_collision,
};

fn rect(x: f32, y: f32, w: f32, h: f32) -> Result<Rect, &'static str> {
    Rect::from_xywh(x, y, w, h).ok_or("valid rect")
}

#[test]
fn drag_activation_distance_prevents_click() -> Result<(), Box<dyn std::error::Error>> {
    let mut dnd = DndManager::new();
    let src = DragSource::new(
        1,
        rect(10.0, 10.0, 80.0, 30.0)?,
        DragPayload::new("card", "c1"),
    )
    .with_activation(Activation::Distance(6.0));
    dnd.registry_mut().register_source(src);

    let t0 = Instant::now();
    assert!(dnd.pointer_down(1, Point { x: 20.0, y: 20.0 }, t0));
    assert_eq!(dnd.operation().status(), DragStatus::Pending);

    // 移动距离 < 6px -> 保持 Pending，不进入 Dragging（不误把点击识别成拖拽）。
    dnd.pointer_move(Point { x: 23.0, y: 22.0 }, t0 + Duration::from_millis(20));
    assert_eq!(dnd.operation().status(), DragStatus::Pending);

    // 超过 6px -> 正式进入 Dragging。
    dnd.pointer_move(Point { x: 30.0, y: 20.0 }, t0 + Duration::from_millis(40));
    assert_eq!(dnd.operation().status(), DragStatus::Dragging);
    Ok(())
}

#[test]
fn drag_activation_delay_tolerates_touch() -> Result<(), Box<dyn std::error::Error>> {
    let mut dnd = DndManager::new();
    let src = DragSource::new(
        2,
        rect(0.0, 0.0, 100.0, 40.0)?,
        DragPayload::new("item", "i2"),
    )
    .with_activation(Activation::Delay {
        millis: 250,
        tolerance: 5.0,
    });
    dnd.registry_mut().register_source(src);

    let t0 = Instant::now();
    assert!(dnd.pointer_down(2, Point { x: 10.0, y: 10.0 }, t0));
    // 延迟期内轻微抖动（<= 5px）不激活。
    dnd.pointer_move(Point { x: 12.0, y: 11.0 }, t0 + Duration::from_millis(120));
    assert_eq!(dnd.operation().status(), DragStatus::Pending);

    // 达到 250ms 延迟后激活。
    dnd.pointer_move(Point { x: 12.0, y: 11.0 }, t0 + Duration::from_millis(260));
    assert_eq!(dnd.operation().status(), DragStatus::Dragging);

    // 若延迟期内大幅移动（如触控滚动 > 5px），则自动放弃拖拽回到 Idle。
    let mut dnd2 = DndManager::new();
    dnd2.registry_mut().register_source(
        DragSource::new(
            3,
            rect(0.0, 0.0, 100.0, 40.0)?,
            DragPayload::new("item", "i3"),
        )
        .with_activation(Activation::Delay {
            millis: 250,
            tolerance: 5.0,
        }),
    );
    dnd2.pointer_down(3, Point { x: 10.0, y: 10.0 }, t0);
    dnd2.pointer_move(Point { x: 10.0, y: 30.0 }, t0 + Duration::from_millis(50));
    assert_eq!(dnd2.operation().status(), DragStatus::Idle);
    Ok(())
}

#[test]
fn drag_drop_dispatches_payload_once() -> Result<(), Box<dyn std::error::Error>> {
    let mut dnd = DndManager::new();
    dnd.registry_mut().register_source(
        DragSource::new(
            10,
            rect(0.0, 0.0, 60.0, 30.0)?,
            DragPayload::new("task", "Write tests"),
        )
        .with_activation(Activation::Immediate),
    );
    dnd.registry_mut().register_target(
        DropTarget::new(20, rect(100.0, 0.0, 120.0, 80.0)?)
            .with_accept(Accept::Types(vec![String::from("task")])),
    );
    dnd.registry_mut().register_target(
        DropTarget::new(21, rect(100.0, 100.0, 120.0, 80.0)?)
            .with_accept(Accept::Types(vec![String::from("image")])),
    );

    let t0 = Instant::now();
    dnd.pointer_down(10, Point { x: 10.0, y: 10.0 }, t0);
    assert_eq!(dnd.operation().status(), DragStatus::Dragging);
    dnd.pointer_move(Point { x: 140.0, y: 30.0 }, t0 + Duration::from_millis(16));
    assert_eq!(dnd.operation().target(), Some(20));

    let first_drop = dnd.pointer_up(t0 + Duration::from_millis(32), false);
    assert!(first_drop.is_some());
    if let Some(outcome) = first_drop {
        assert_eq!(outcome.source_id(), 10);
        assert_eq!(outcome.target_id(), 20);
        assert_eq!(outcome.payload().value(), "Write tests");
    }
    // 再次松手不得重复派发 on_drop。
    assert!(
        dnd.pointer_up(t0 + Duration::from_millis(48), false)
            .is_none()
    );
    Ok(())
}

#[test]
fn drag_cancel_restores_origin() -> Result<(), Box<dyn std::error::Error>> {
    let mut dnd = DndManager::new();
    dnd.registry_mut().register_source(
        DragSource::new(
            1,
            rect(10.0, 10.0, 60.0, 30.0)?,
            DragPayload::new("card", "a"),
        )
        .with_activation(Activation::Immediate),
    );
    let t0 = Instant::now();
    dnd.pointer_down(1, Point { x: 20.0, y: 20.0 }, t0);
    dnd.pointer_move(Point { x: 90.0, y: 70.0 }, t0 + Duration::from_millis(16));
    assert_eq!(dnd.feedback().translate(), Point { x: 70.0, y: 50.0 });

    dnd.cancel(t0 + Duration::from_millis(32), true);
    assert_eq!(dnd.operation().status(), DragStatus::Idle);
    assert_eq!(dnd.feedback().translate(), Point { x: 0.0, y: 0.0 });
    assert!(dnd.feedback().announcement().contains("cancel"));
    Ok(())
}

#[test]
fn collision_prefers_pointer_over_intersection() -> Result<(), Box<dyn std::error::Error>> {
    let src_rect = rect(40.0, 0.0, 80.0, 40.0)?;
    let pointer = Point { x: 110.0, y: 20.0 };
    // 目标 A 与拖拽矩形面积交集更大，但指针落在目标 B 内部 -> PointerHit 优先！
    let target_a = DropTarget::new(1, rect(20.0, 0.0, 75.0, 40.0)?)
        .with_collision(CollisionKind::RectIntersection);
    let target_b =
        DropTarget::new(2, rect(100.0, 0.0, 40.0, 40.0)?).with_collision(CollisionKind::PointerHit);

    let c_a = detect_collision(src_rect, pointer, &target_a);
    let c_b = detect_collision(src_rect, pointer, &target_b);
    let best = resolve_best_collision([c_a, c_b].into_iter().flatten());
    assert_eq!(best.map(|c| c.target_id()), Some(2));
    Ok(())
}

#[test]
fn collision_closest_center_orders_targets() -> Result<(), Box<dyn std::error::Error>> {
    let src_rect = rect(50.0, 50.0, 20.0, 20.0)?;
    let pointer = Point { x: 60.0, y: 60.0 };
    let far = DropTarget::new(1, rect(200.0, 200.0, 40.0, 40.0)?)
        .with_collision(CollisionKind::ClosestCenter);
    let near = DropTarget::new(2, rect(70.0, 50.0, 20.0, 20.0)?)
        .with_collision(CollisionKind::ClosestCenter);

    let best = resolve_best_collision(
        [
            detect_collision(src_rect, pointer, &far),
            detect_collision(src_rect, pointer, &near),
        ]
        .into_iter()
        .flatten(),
    );
    assert_eq!(best.map(|c| c.target_id()), Some(2));
    Ok(())
}

#[test]
fn sort_preview_does_not_relayout() -> Result<(), Box<dyn std::error::Error>> {
    let mut preview = SortPreview::new(0, 2, Some("backlog"));
    // 将第 0 项向下拖到第 2 项位置时，第 1 和第 2 项向上让出 40px，第 3 项不动，全程只算偏移不触发布局。
    assert_eq!(preview.item_offset(1, 40.0), -40.0);
    assert_eq!(preview.item_offset(2, 40.0), -40.0);
    assert_eq!(preview.item_offset(3, 40.0), 0.0);
    preview.update_target(1);
    assert_eq!(preview.item_offset(2, 40.0), 0.0);
    assert_eq!(preview.apply_to_vec(&mut vec!["A", "B", "C"]), (0, 1));
    Ok(())
}

#[test]
fn keyboard_drag_moves_by_step() -> Result<(), Box<dyn std::error::Error>> {
    let mut dnd = DndManager::new();
    dnd.add_modifier(DragModifier::SnapGrid(10.0));
    dnd.registry_mut().register_source(DragSource::new(
        5,
        rect(0.0, 0.0, 40.0, 20.0)?,
        DragPayload::new("card", "k1"),
    ));
    dnd.registry_mut().register_target(
        DropTarget::new(6, rect(20.0, 0.0, 40.0, 20.0)?)
            .with_collision(CollisionKind::ClosestCenter),
    );

    let t0 = Instant::now();
    assert!(
        dnd.keyboard_event(5, KeyboardDragKey::StartOrDrop, t0, false)
            .is_none()
    );
    assert_eq!(dnd.operation().status(), DragStatus::Dragging);
    assert!(
        dnd.keyboard_event(5, KeyboardDragKey::Right, t0, false)
            .is_none()
    );
    assert!(
        dnd.keyboard_event(5, KeyboardDragKey::Right, t0, false)
            .is_none()
    );
    assert_eq!(dnd.feedback().translate(), Point { x: 20.0, y: 0.0 });
    let outcome = dnd.keyboard_event(5, KeyboardDragKey::StartOrDrop, t0, false);
    assert_eq!(outcome.map(|o| o.target_id()), Some(6));
    Ok(())
}

#[test]
fn drag_disabled_source_ignored() -> Result<(), Box<dyn std::error::Error>> {
    let mut dnd = DndManager::new();
    dnd.registry_mut().register_source(
        DragSource::new(
            9,
            rect(0.0, 0.0, 40.0, 20.0)?,
            DragPayload::new("card", "d"),
        )
        .with_disabled(true),
    );
    assert!(!dnd.pointer_down(9, Point { x: 5.0, y: 5.0 }, Instant::now()));
    assert_eq!(dnd.operation().status(), DragStatus::Idle);
    Ok(())
}
