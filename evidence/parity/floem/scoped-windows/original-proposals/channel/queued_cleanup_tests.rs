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
fn queued_listener_can_emit_and_drain_reentrantly_without_a_subscription_borrow() {
    let channel = Rc::new(QueuedChannel::<u8>::new());
    let seen = Rc::new(RefCell::new(Vec::new()));
    let _subscription = channel.subscribe({
        let (channel, seen) = (Rc::clone(&channel), Rc::clone(&seen));
        move |value| {
            seen.borrow_mut().push(*value);
            if *value == 1 {
                channel.sender().emit(2);
                assert_eq!(channel.drain_on_ui_thread(), 1);
            }
        }
    });
    channel.sender().emit(1);
    assert_eq!(channel.drain_on_ui_thread(), 1);
    assert_eq!(*seen.borrow(), [1, 2]);
}
