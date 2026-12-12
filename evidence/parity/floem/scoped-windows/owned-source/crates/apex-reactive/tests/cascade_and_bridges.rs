//! Tests for unified property value cascading, two-way bindings, cross-thread queued channels,
//! parent-child ownership/validity invalidation, and depth-ordered effect flushing.

use std::cell::RefCell;
use std::rc::Rc;

use apex_reactive::{
    EffectPriority, Owner, QueuedChannel, Reactive, ValidityError, ValidityGraph, ValuePriority,
    ValueStore, link_two_way,
};

#[test]
fn value_store_resolves_priority_stack_and_reverts_cleanly_on_removal() {
    let mut store = ValueStore::new(10_i32);
    assert_eq!(*store.effective(), 10);

    let theme_id = store.set(ValuePriority::Theme, 20, 1);
    let style_id = store.set(ValuePriority::Style, 30, 1);
    let binding_id = store.set(ValuePriority::Binding, 40, 2);
    let local_id = store.set(ValuePriority::Local, 50, 2);
    let anim_id = store.set(ValuePriority::Animation, 60, 3);
    assert_eq!(*store.effective(), 60);

    // 逐级移除后精确回落到下一个最高优先级来源。
    assert!(store.remove(anim_id));
    assert_eq!(*store.effective(), 50);
    assert!(store.remove(local_id));
    assert_eq!(*store.effective(), 40);
    assert!(store.remove(binding_id));
    assert_eq!(*store.effective(), 30);
    assert!(store.remove(style_id));
    assert_eq!(*store.effective(), 20);
    assert!(store.remove(theme_id));
    assert_eq!(*store.effective(), 10);

    // 整帧移除（frame_id）一次清除同一帧写入的所有条目并精确回落。
    let _ = store.set(ValuePriority::Style, 35, 10);
    let _ = store.set(ValuePriority::Animation, 99, 11);
    assert_eq!(*store.effective(), 99);
    store.clear_frame(11);
    assert_eq!(*store.effective(), 35);
}

#[test]
fn two_way_binding_synchronizes_both_directions_without_infinite_loops() {
    let graph = Reactive::default();
    let owner = Owner::default();
    let left = graph.signal(1_i32);
    let right = graph.signal(1_i32);
    let _binding = link_two_way(&graph, &owner, left.clone(), right.clone());

    left.set(42);
    let _ = graph.flush(32);
    assert_eq!(right.get(), 42);

    right.set(99);
    let _ = graph.flush(32);
    assert_eq!(left.get(), 99);

    // 销毁 owner 后断开双向同步，不再传播变更。
    drop(owner);
    left.set(7);
    let _ = graph.flush(32);
    assert_eq!(right.get(), 99);
}

#[test]
fn queued_channel_marshals_worker_emits_to_ui_and_disconnects_on_drop()
-> Result<(), Box<dyn std::error::Error>> {
    let channel: QueuedChannel<String> = QueuedChannel::new();
    let received = Rc::new(RefCell::new(Vec::new()));
    let sub = channel.subscribe({
        let received = Rc::clone(&received);
        move |msg: &String| received.borrow_mut().push(msg.clone())
    });

    let sender = channel.sender();
    let worker = std::thread::spawn(move || {
        sender.emit(String::from("from-worker-1"));
        sender.emit(String::from("from-worker-2"));
    });
    worker.join().map_err(|_| "worker panicked")?;

    assert!(received.borrow().is_empty());
    let delivered = channel.drain_on_ui_thread();
    assert_eq!(delivered, 2);
    assert_eq!(&*received.borrow(), &["from-worker-1", "from-worker-2"]);

    // 接收者句柄 drop 后自动退订，后续发送不再触发回调也不泄漏。
    drop(sub);
    channel.sender().emit(String::from("after-drop"));
    let _ = channel.drain_on_ui_thread();
    assert_eq!(received.borrow().len(), 2);
    assert_eq!(channel.subscriber_count(), 0);
    Ok(())
}

#[test]
fn validity_graph_cascades_invalidation_to_children_and_queues_cross_thread_drops() {
    let mut graph = ValidityGraph::new();
    let parent = graph.create_owned(None);
    let child = graph.create_owned(Some(parent));
    let grandchild = graph.create_borrowed(Some(child));

    assert!(graph.check_valid(parent).is_ok());
    assert!(graph.check_valid(child).is_ok());
    assert!(graph.check_valid(grandchild).is_ok());
    assert!(graph.has_ownership(child));
    assert!(!graph.has_ownership(grandchild));

    // 父对象失效时，全部后代递归失效；再次访问返回明确错误而非崩溃。
    graph.invalidate(parent);
    assert_eq!(
        graph.check_valid(parent),
        Err(ValidityError::Disposed(parent))
    );
    assert_eq!(
        graph.check_valid(child),
        Err(ValidityError::Disposed(child))
    );
    assert_eq!(
        graph.check_valid(grandchild),
        Err(ValidityError::Disposed(grandchild))
    );

    // 跨线程销毁排队，主线程统一 drain。
    let orphan = graph.create_owned(None);
    let destroy_queue = graph.cross_thread_destroy_handle();
    let handle = std::thread::spawn(move || {
        destroy_queue.enqueue_destroy(orphan);
    });
    assert!(handle.join().is_ok());
    assert_eq!(graph.drain_deferred_destroys(), 1);
    assert_eq!(
        graph.check_valid(orphan),
        Err(ValidityError::Disposed(orphan))
    );
}

#[test]
fn depth_ordered_effects_always_run_parent_before_child_once_per_batch() {
    let graph = Reactive::default();
    let owner = Owner::default();
    let sig = graph.signal(0_i32);
    let order = Rc::new(RefCell::new(Vec::new()));

    // 刻意先注册深度更大的子效应，再注册深度更小的父效应。
    let _child = graph.effect_with_depth(&owner, EffectPriority::Normal, 3, {
        let sig = sig.clone();
        let order = Rc::clone(&order);
        move || {
            let v = sig.get();
            order.borrow_mut().push((3usize, v));
        }
    });
    let _parent = graph.effect_with_depth(&owner, EffectPriority::Normal, 1, {
        let sig = sig.clone();
        let order = Rc::clone(&order);
        move || {
            let v = sig.get();
            order.borrow_mut().push((1usize, v));
        }
    });

    let _ = graph.flush(16);
    order.borrow_mut().clear();

    graph.batch(|| {
        sig.set(1);
        sig.set(2);
    });
    let flushed = graph.flush(16);
    assert_eq!(*flushed.ran(), 2);
    // 批量更新内同一效应只执行一次（QUEUED 去重），且深度 1 父效应严格早于深度 3 子效应。
    assert_eq!(&*order.borrow(), &[(1, 2), (3, 2)]);
}
#[test]
fn queued_listener_may_dispose_its_owner_during_delivery() {
    let channel = QueuedChannel::<u8>::new();
    let owner = Rc::new(Owner::default());
    let token = Rc::new(RefCell::new(None));
    let seen = Rc::new(RefCell::new(Vec::new()));
    owner.on_cleanup({
        let token = Rc::clone(&token);
        move || {
            drop(token.borrow_mut().take());
        }
    });
    token.replace(Some(channel.subscribe({
        let (owner, seen) = (Rc::clone(&owner), Rc::clone(&seen));
        move |value| {
            seen.borrow_mut().push(*value);
            owner.dispose();
        }
    })));
    channel.sender().emit(1);
    channel.sender().emit(2);
    assert_eq!(channel.drain_on_ui_thread(), 2);
    assert_eq!(*seen.borrow(), [1]);
    assert_eq!(channel.subscriber_count(), 0);
}

#[test]
fn queued_listener_can_disconnect_another_listener_before_its_turn() {
    let channel = QueuedChannel::<u8>::new();
    let sibling = Rc::new(RefCell::new(None));
    let seen = Rc::new(RefCell::new(Vec::new()));
    let _first = channel.subscribe({
        let (sibling, seen) = (Rc::clone(&sibling), Rc::clone(&seen));
        move |value| {
            seen.borrow_mut().push(*value);
            drop(sibling.borrow_mut().take());
        }
    });
    sibling.replace(Some(channel.subscribe({
        let seen = Rc::clone(&seen);
        move |_| seen.borrow_mut().push(99)
    })));
    channel.sender().emit(4);
    assert_eq!(channel.drain_on_ui_thread(), 1);
    assert_eq!(*seen.borrow(), [4]);
    assert_eq!(channel.subscriber_count(), 1);
}

#[test]
fn queued_nested_drain_preserves_preexisting_fifo_before_new_message() {
    let channel = Rc::new(QueuedChannel::<u8>::new());
    let seen = Rc::new(RefCell::new(Vec::new()));
    let _subscription = channel.subscribe({
        let (channel, seen) = (Rc::clone(&channel), Rc::clone(&seen));
        move |value| {
            seen.borrow_mut().push(*value);
            if *value == 1 {
                channel.sender().emit(3);
                assert_eq!(channel.drain_on_ui_thread(), 0);
            }
        }
    });
    channel.sender().emit(1);
    channel.sender().emit(2);
    assert_eq!(channel.drain_on_ui_thread(), 2);
    assert_eq!(*seen.borrow(), [1, 2]);
    assert_eq!(channel.drain_on_ui_thread(), 1);
    assert_eq!(*seen.borrow(), [1, 2, 3]);
}

#[test]
fn dropping_last_callback_outside_delivery_may_dispose_another_subscription() {
    struct DisconnectOnDrop(Rc<RefCell<Option<apex_reactive::QueuedSubscription<u8>>>>);
    impl Drop for DisconnectOnDrop {
        fn drop(&mut self) {
            let token = self.0.borrow_mut().take();
            drop(token);
        }
    }
    let channel = QueuedChannel::<u8>::new();
    let sibling = Rc::new(RefCell::new(None));
    let destructor = DisconnectOnDrop(Rc::clone(&sibling));
    let first = channel.subscribe(move |_| {
        let _ = &destructor;
    });
    sibling.replace(Some(channel.subscribe(|_| {})));
    assert_eq!(channel.subscriber_count(), 2);
    drop(first);
    assert_eq!(channel.subscriber_count(), 0);
    assert!(sibling.borrow().is_none());
}
