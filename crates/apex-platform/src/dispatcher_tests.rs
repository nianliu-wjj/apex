use super::*;

#[test]
fn capacity_is_bounded_and_released_with_message() -> Result<(), DispatchError> {
    let pending = Arc::default();
    let mut queued = (0..MAX_PENDING)
        .map(|_| Permit::acquire(&pending))
        .collect::<Result<Vec<_>, _>>()?;
    assert!(matches!(
        Permit::acquire(&pending),
        Err(DispatchError::Full)
    ));
    drop(queued.pop());
    assert!(Permit::acquire(&pending).is_ok());
    Ok(())
}

#[test]
fn reopen_message_carries_and_releases_permit() -> Result<(), DispatchError> {
    let pending = Arc::default();
    let permit = Permit::acquire(&pending)?;
    assert_eq!(pending.load(Ordering::Relaxed), 1);
    let msg = Message::Reopen(permit);
    assert!(matches!(msg, Message::Reopen(_)));
    drop(msg);
    assert_eq!(pending.load(Ordering::Relaxed), 0);
    Ok(())
}
