use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use apex_runtime::{Element, Owner, PhysicalSize, Reactive, Scene, ViewHost};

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
    let cancelled = host.create_ext_action(&owner, |_| panic!("cancelled action"));
    owner.dispose();
    assert!(cancelled(1u8).is_err());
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
