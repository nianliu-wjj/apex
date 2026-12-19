//! Scoped external delivery updates mounted views and ends with their owners.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use apex::runtime::{Element, Owner, PhysicalSize, Reactive, Scene, ViewHost};

#[test]
fn public_before_ready_action_reconciles_real_ui_and_owner_cancel_rejects_sender()
-> anyhow::Result<()> {
    let graph = Reactive::default();
    let owner = Owner::default();
    let value = graph.signal(0u8);
    let builds = Rc::new(RefCell::new(Vec::new()));
    let mut host = ViewHost::new(graph, {
        let (value, builds) = (value.clone(), Rc::clone(&builds));
        move || {
            let value = value.get();
            builds.borrow_mut().push(value);
            Element::text(format!("value {value}"))
        }
    });
    let send = host.create_ext_action(&owner, {
        let value = value.clone();
        move |next| value.set(next)
    });
    thread::spawn(move || send(7))
        .join()
        .map_err(|_| anyhow::anyhow!("worker panic"))??;
    assert_eq!(value.get(), 0);
    let mut scene = Scene::default();
    host.sync(&mut scene, PhysicalSize::new(320, 180), 1.5)?;
    assert_eq!(value.get(), 7);
    assert_eq!(*builds.borrow(), [0, 7]);
    assert!(host.ui().is_some());
    assert!(!host.has_pending_work());
    let cancelled_calls = Rc::new(Cell::new(0));
    let cancelled = host.create_ext_action(&owner, {
        let cancelled_calls = Rc::clone(&cancelled_calls);
        move |_| cancelled_calls.set(cancelled_calls.get() + 1)
    });
    owner.dispose();
    assert!(cancelled(1u8).is_err());
    host.sync(&mut scene, PhysicalSize::new(320, 180), 1.5)?;
    assert_eq!(cancelled_calls.get(), 0);
    host.unmount(&mut scene)?;
    Ok(())
}

#[test]
fn public_channel_budget_continues_fifo_through_real_ui_without_dropping_values()
-> anyhow::Result<()> {
    let graph = Reactive::default();
    let owner = Owner::default();
    let value = graph.signal(None);
    let seen = Rc::new(RefCell::new(Vec::new()));
    graph.effect(&owner, {
        let (value, seen) = (value.clone(), Rc::clone(&seen));
        move || {
            if let Some(value) = value.get() {
                seen.borrow_mut().push(value);
            }
        }
    });
    let mut host = ViewHost::new(graph, {
        let value = value.clone();
        move || Element::text(format!("channel {:?}", value.get()))
    });
    let (sender, receiver) = mpsc::channel();
    host.update_signal_from_channel(&owner, value.clone(), receiver)?;
    for value in [1u8, 1, 2, 3] {
        sender.send(value)?;
    }
    let mut scene = Scene::default();
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut calls = 0;
    while seen.borrow().len() < 4 || host.has_pending_work() {
        anyhow::ensure!(
            Instant::now() < deadline,
            "bounded public channel test timed out"
        );
        host.sync_budgeted(
            &mut scene,
            PhysicalSize::new(320, 180),
            1.5,
            2,
            Duration::from_millis(4),
        )?;
        calls += 1;
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(*seen.borrow(), [1, 1, 2, 3]);
    assert_eq!(value.get(), Some(3));
    assert!(calls >= 4);
    assert!(host.ui().is_some());
    owner.dispose();
    host.unmount(&mut scene)?;
    Ok(())
}

#[test]
fn post_initial_sync_worker_send_selects_sync_and_updates_mounted_label() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let owner = Owner::default();
    let value = graph.signal(0u8);
    let mut host = ViewHost::new(graph, {
        let value = value.clone();
        move || Element::text(format!("value {}", value.get())).key("status")
    });
    let send = host.create_ext_action(&owner, {
        let value = value.clone();
        move |next| value.set(next)
    });
    let mut scene = Scene::default();
    host.sync(&mut scene, PhysicalSize::new(320, 180), 1.0)?;
    assert!(!host.has_pending_work());
    thread::spawn(move || send(7))
        .join()
        .map_err(|_| anyhow::anyhow!("worker panic"))??;
    assert!(
        host.has_pending_work(),
        "quiet Frame predicate must synchronize"
    );
    host.sync(&mut scene, PhysicalSize::new(320, 180), 1.0)?;
    let label = host
        .ui()
        .and_then(|ui| ui.find_by_key("status").and_then(|id| ui.label(id)));
    assert_eq!(label, Some("value 7"));
    assert!(!host.has_pending_work());
    host.unmount(&mut scene)?;
    Ok(())
}

#[test]
fn independent_hosts_route_notifications_and_closing_one_keeps_the_other_live() -> anyhow::Result<()>
{
    fn make_host() -> (ViewHost, Owner, apex::runtime::Signal<u8>) {
        let graph = Reactive::default();
        let owner = Owner::default();
        let value = graph.signal(0u8);
        let host = ViewHost::new(graph, {
            let value = value.clone();
            move || Element::text(format!("value {}", value.get())).key("status")
        });
        (host, owner, value)
    }
    let (mut first, first_owner, first_value) = make_host();
    let (mut second, second_owner, second_value) = make_host();
    let mut first_scene = Scene::default();
    let mut second_scene = Scene::default();
    let first_send = first.create_ext_action(&first_owner, move |next| first_value.set(next));
    let second_send = second.create_ext_action(&second_owner, move |next| second_value.set(next));
    first.sync(&mut first_scene, PhysicalSize::new(320, 180), 1.0)?;
    second.sync(&mut second_scene, PhysicalSize::new(320, 180), 1.0)?;
    first.unmount(&mut first_scene)?;
    assert!(
        first_send(1).is_err(),
        "host closure cancels its external child"
    );
    thread::spawn(move || second_send(2))
        .join()
        .map_err(|_| anyhow::anyhow!("worker panic"))??;
    assert!(second.has_pending_work());
    second.sync(&mut second_scene, PhysicalSize::new(320, 180), 1.0)?;
    let label = second
        .ui()
        .and_then(|ui| ui.find_by_key("status").and_then(|id| ui.label(id)));
    assert_eq!(label, Some("value 2"));
    assert!(!second.has_pending_work());
    second.unmount(&mut second_scene)?;
    Ok(())
}

#[test]
fn update_channel_rejects_foreign_and_disposed_writers_before_starting_delivery()
-> anyhow::Result<()> {
    let graph = Reactive::default();
    let owner = Owner::default();
    let local = graph.signal(None::<u8>);
    let foreign_graph = Reactive::default();
    let foreign = foreign_graph.signal(None::<u8>);
    let mut host = ViewHost::new(graph, || Element::text("local"));
    let (foreign_sender, foreign_receiver) = mpsc::channel();
    let error = host.update_signal_from_channel(&owner, foreign.clone(), foreign_receiver);
    assert!(matches!(error, Err(ref error) if error.kind() == std::io::ErrorKind::InvalidInput));
    assert!(foreign_sender.send(1).is_err());
    assert_eq!(foreign.get(), None);
    local.dispose();
    let (local_sender, local_receiver) = mpsc::channel();
    let error = host.update_signal_from_channel(&owner, local, local_receiver);
    assert!(matches!(error, Err(ref error) if error.kind() == std::io::ErrorKind::InvalidInput));
    assert!(local_sender.send(2).is_err());
    Ok(())
}
