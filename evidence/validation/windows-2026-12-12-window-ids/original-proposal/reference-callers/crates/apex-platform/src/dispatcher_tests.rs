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
