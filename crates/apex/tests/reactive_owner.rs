//! Independent scope disposal, cleanup order and weak parent ownership.

use std::cell::RefCell;
use std::rc::Rc;

use apex::reactive::Owner;

#[test]
fn children_dispose_in_reverse_order_before_parent_cleanups() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let parent = Owner::default();
    let first = parent.child();
    let second = parent.child();
    let grandchild = second.child();
    for (owner, value) in [(&parent, 0), (&first, 1), (&second, 2), (&grandchild, 3)] {
        let log = Rc::clone(&log);
        owner.on_cleanup(move || log.borrow_mut().push(value));
    }
    parent.dispose();
    assert_eq!(*log.borrow(), [3, 2, 1, 0]);
    drop((first, second, grandchild, parent));
    assert_eq!(*log.borrow(), [3, 2, 1, 0]);
}

#[test]
fn disposing_child_detaches_it_and_parent_drop_disposes_remaining_children() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let parent = Owner::default();
    let detached = parent.child();
    let surviving = parent.child();
    for (owner, value) in [(&detached, 1), (&surviving, 2)] {
        let log = Rc::clone(&log);
        owner.on_cleanup(move || log.borrow_mut().push(value));
    }
    detached.dispose();
    drop(parent);
    surviving.on_cleanup({
        let log = Rc::clone(&log);
        move || log.borrow_mut().push(3)
    });
    drop((detached, surviving));
    assert_eq!(*log.borrow(), [1, 2, 3]);
}

#[test]
fn cleanup_may_register_another_cleanup_after_disposal() {
    let parent = Owner::default();
    let child = Rc::new(parent.child());
    let log = Rc::new(RefCell::new(Vec::new()));
    parent.on_cleanup({
        let (child, log) = (Rc::clone(&child), Rc::clone(&log));
        move || child.on_cleanup(move || log.borrow_mut().push(1))
    });
    parent.dispose();
    assert_eq!(*log.borrow(), [1]);
}
