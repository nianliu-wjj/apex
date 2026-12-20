use super::*;
use std::time::{Duration, Instant};

fn wait_until(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while !condition() {
        assert!(Instant::now() < deadline, "worker did not finish");
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn capacity_cancel_and_drop_propagate_to_cloned_tokens() -> Result<(), TaskError> {
    let owner = Owner::default();
    assert!(matches!(
        TaskScope::<u8>::new(&owner, 0),
        Err(TaskError::ZeroCapacity)
    ));
    let scope = TaskScope::<u8>::new(&owner, 1)?;
    let token = scope.cancel_token();
    assert!(!token.is_cancelled());
    token.clone().cancel();
    assert!(token.is_cancelled());
    assert_eq!(
        scope.spawn_io("cancelled", |_| Some(1)),
        Err(TaskError::Cancelled)
    );
    assert!(scope.drain_ready(1).is_empty());
    let scope = TaskScope::<u8>::new(&owner, 1)?;
    let token = scope.cancel_token();
    drop(scope);
    assert!(token.is_cancelled());
    let scope = TaskScope::<u8>::new(&owner, 1)?;
    scope.cancel();
    assert!(scope.cancel_token().is_cancelled());
    Ok(())
}

#[test]
fn draining_respects_item_limit_and_discards_stale_outcomes()
-> Result<(), Box<dyn std::error::Error>> {
    let owner = Owner::default();
    let scope = TaskScope::<u8>::new(&owner, 3)?;
    for (task_id, generation, value) in [(1, 1, 10), (2, 2, 20), (3, 2, 30)] {
        scope.tx.try_send(TaskOutcome {
            task_id,
            generation,
            label: String::from("work"),
            value,
        })?;
    }
    assert_eq!(scope.generation(), 1);
    assert_eq!(scope.bump_generation(), 2);
    assert!(scope.drain_ready(0).is_empty());
    assert!(scope.drain_ready(1).is_empty());
    assert_eq!(scope.stale_discarded_count(), 1);
    let ready = scope.drain_ready(1);
    assert_eq!(ready.len(), 1);
    let outcome = &ready[0];
    assert_eq!(
        (
            outcome.task_id(),
            outcome.generation(),
            outcome.label(),
            *outcome.value()
        ),
        (2, 2, "work", 20)
    );
    assert_eq!(scope.drain_ready(10).remove(0).into_value(), 30);
    assert!(scope.drain_ready(10).is_empty());
    assert_eq!(scope.dropped_count(), 0);
    Ok(())
}

#[test]
fn saturated_result_queue_drops_worker_completion_without_blocking()
-> Result<(), Box<dyn std::error::Error>> {
    let owner = Owner::default();
    let scope = TaskScope::<u8>::new(&owner, 1)?;
    scope.tx.try_send(TaskOutcome {
        task_id: 0,
        generation: 1,
        label: String::new(),
        value: 0,
    })?;
    assert_eq!(scope.spawn_io("overflow", |_| Some(1))?, 1);
    wait_until(|| scope.dropped_count() == 1);
    assert_eq!(scope.drain_ready(10).remove(0).into_value(), 0);
    let (tx, rx) = mpsc::channel();
    assert_eq!(
        scope.spawn_io("empty", move |_| {
            let _ = tx.send(());
            None
        })?,
        2
    );
    rx.recv_timeout(Duration::from_secs(3))?;
    assert!(scope.drain_ready(10).is_empty());
    assert_eq!(scope.dropped_count(), 1);
    Ok(())
}

#[test]
fn cancelling_during_work_prevents_post_cancel_delivery() -> Result<(), Box<dyn std::error::Error>>
{
    let owner = Owner::default();
    let scope = TaskScope::<u8>::new(&owner, 1)?;
    let (started_tx, started_rx) = mpsc::channel();
    let (resume_tx, resume_rx) = mpsc::channel();
    let (finished_tx, finished_rx) = mpsc::channel();
    scope.spawn_io("pending", move |token| {
        let _ = started_tx.send(());
        let _ = resume_rx.recv_timeout(Duration::from_secs(3));
        assert!(token.is_cancelled());
        let _ = finished_tx.send(());
        Some(99)
    })?;
    started_rx.recv_timeout(Duration::from_secs(3))?;
    scope.cancel();
    resume_tx.send(())?;
    finished_rx.recv_timeout(Duration::from_secs(3))?;
    assert!(scope.drain_ready(10).is_empty());
    Ok(())
}
