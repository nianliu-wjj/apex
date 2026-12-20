//! Animation boundaries and off-thread decode lifecycle.

use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use apex::assets::{AnimatedBitmap, AnimationFrame, AsyncImageDecoder, DecodeError};
use apex::core::PhysicalSize;
use apex::scene::{Bitmap, BitmapFormat};

#[test]
fn timeline_skips_zero_delays_and_holds_last_frame_after_finite_playback()
-> Result<(), Box<dyn std::error::Error>> {
    let frame = |pixel, ms| -> Result<_, apex::scene::BitmapError> {
        Ok(AnimationFrame::new(
            Bitmap::new(PhysicalSize::new(1, 1), BitmapFormat::Mask8, vec![pixel])?,
            Duration::from_millis(ms),
        ))
    };
    let frames = vec![frame(1, 0)?, frame(2, 20)?, frame(3, 10)?];
    let finite = AnimatedBitmap::from_frames(frames.clone(), Some(2));
    let infinite = AnimatedBitmap::from_frames(frames, None);
    assert_eq!(finite.total_duration(), Duration::from_millis(30));
    assert_eq!(finite.loop_count(), Some(2));
    for (ms, pixel) in [(0, 2), (19, 2), (20, 3), (29, 3), (30, 2), (60, 3)] {
        assert_eq!(
            finite
                .frame_at(Duration::from_millis(ms))
                .map(|f| f.bitmap().bytes()[0]),
            Some(pixel)
        );
    }
    assert_eq!(
        infinite.frame_at(Duration::from_millis(60)),
        infinite.frames().get(1)
    );
    let empty = AnimatedBitmap::from_frames(vec![], None);
    assert_eq!(empty.frame_at(Duration::ZERO), None);
    let all_zero = AnimatedBitmap::from_frames(vec![frame(1, 0)?, frame(2, 0)?], None);
    assert_eq!(all_zero.frame_at(Duration::MAX), all_zero.frames().first());
    let still = AnimatedBitmap::static_frame(frame(1, 0)?.bitmap().clone());
    assert!(!still.is_animated());
    assert_eq!(still.frame_at(Duration::MAX), still.frames().first());
    Ok(())
}

#[test]
fn worker_preserves_request_identity_and_delivers_decode_errors_once()
-> Result<(), Box<dyn std::error::Error>> {
    assert!(matches!(
        AsyncImageDecoder::new(0),
        Err(DecodeError::DecoderBusy)
    ));
    let decoder = AsyncImageDecoder::new(2)?;
    assert!(decoder.poll_ready().is_empty());
    let (first, ticket) = decoder.submit(vec![])?;
    let (second, _) = decoder.submit(vec![0])?;
    assert!(second.raw() > first.raw());
    assert!(!ticket.is_cancelled());
    ticket.clone().cancel();
    assert!(ticket.is_cancelled());
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut seen = Vec::new();
    while !seen.contains(&second) && Instant::now() < deadline {
        for completion in decoder.poll_ready() {
            seen.push(completion.id());
            assert!(matches!(completion.into_result(), Err(DecodeError::Format)));
        }
        thread::sleep(Duration::from_millis(1));
    }
    // Cooperative cancellation may race with an already published completion.
    assert!(seen == [second] || seen == [first, second], "{seen:?}");
    assert!(decoder.poll_ready().is_empty());
    Ok(())
}

#[test]
fn dropping_worker_with_undrained_results_finishes() -> Result<(), Box<dyn std::error::Error>> {
    let decoder = AsyncImageDecoder::new(1)?;
    decoder.submit(vec![])?;
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match decoder.submit(vec![]) {
            Ok(_) => break,
            Err(DecodeError::DecoderBusy) if Instant::now() < deadline => thread::yield_now(),
            Err(error) => return Err(error.into()),
        }
    }
    let (tx, rx) = mpsc::channel();
    let worker = thread::spawn(move || {
        drop(decoder);
        let _ = tx.send(());
    });
    rx.recv_timeout(Duration::from_secs(5))?;
    assert!(worker.join().is_ok());
    Ok(())
}
