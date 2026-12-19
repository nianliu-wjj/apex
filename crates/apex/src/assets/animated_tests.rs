use super::*;

#[test]
fn animation_dimensions_and_empty_decoder_output_are_rejected() {
    for (width, height) in [(0, 1), (1, 0), (MAX_AXIS + 1, 1), (1, MAX_AXIS + 1)] {
        assert!(matches!(
            validate_dimensions(width, height),
            Err(DecodeError::AnimationBudget)
        ));
    }
    assert!(validate_dimensions(MAX_AXIS, MAX_AXIS).is_ok());
    assert!(matches!(
        collect_frames(image::Frames::new(Box::new(std::iter::empty()))),
        Err(DecodeError::Format)
    ));
    let failure = image::ImageError::IoError(std::io::Error::other("codec failure"));
    let frames = image::Frames::new(Box::new(std::iter::once(Err(failure))));
    assert!(matches!(
        collect_frames(frames),
        Err(DecodeError::Decode(_))
    ));
    let empty = image::Frame::new(image::RgbaImage::new(0, 1));
    assert!(matches!(
        collect_frames(image::Frames::new(Box::new(std::iter::once(Ok(empty))))),
        Err(DecodeError::AnimationBudget)
    ));
}

#[test]
fn decoded_byte_budget_rejects_third_full_size_frame() {
    let frames = (0..3).map(|_| Ok(image::Frame::new(image::RgbaImage::new(MAX_AXIS, MAX_AXIS))));
    assert!(matches!(
        collect_frames(image::Frames::new(Box::new(frames))),
        Err(DecodeError::AnimationBudget)
    ));
}
