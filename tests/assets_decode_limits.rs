//! Encoded-length and unsupported-format trust boundaries.

use apex::assets::{DecodeError, decode_animated, decode_bitmap};

#[test]
fn encoded_budget_is_checked_before_codec_selection() {
    let bytes = vec![0; 32 * 1024 * 1024 + 1];
    assert!(
        matches!(decode_bitmap(&bytes), Err(DecodeError::EncodedLength(length)) if length == bytes.len())
    );
    assert!(
        matches!(decode_animated(&bytes), Err(DecodeError::EncodedLength(length)) if length == bytes.len())
    );
    assert!(matches!(decode_bitmap(b"BM1234"), Err(DecodeError::Format)));
    assert!(matches!(
        decode_animated(b"BM1234"),
        Err(DecodeError::Format)
    ));
}
