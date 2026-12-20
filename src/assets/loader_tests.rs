use super::*;

#[test]
fn unavailable_full_and_disconnected_queues_return_busy_without_blocking() -> Result<(), DecodeError>
{
    let (tx, rx) = mpsc::sync_channel(1);
    let mut decoder = AsyncImageDecoder {
        next_id: AtomicU64::new(1),
        job_tx: Some(tx),
        done_rx: None,
        worker: None,
    };
    assert!(decoder.poll_ready().is_empty());
    let (id, ticket) = decoder.submit(vec![])?;
    assert_eq!(id.raw(), 1);
    assert!(!ticket.is_cancelled());
    let copy = ticket.clone();
    copy.cancel();
    assert!(ticket.is_cancelled());
    assert!(matches!(
        decoder.submit(vec![]),
        Err(DecodeError::DecoderBusy)
    ));
    drop(rx);
    assert!(matches!(
        decoder.submit(vec![]),
        Err(DecodeError::DecoderBusy)
    ));
    decoder.job_tx.take();
    assert!(matches!(
        decoder.submit(vec![]),
        Err(DecodeError::DecoderBusy)
    ));
    Ok(())
}
