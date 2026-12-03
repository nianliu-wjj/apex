//! Bounded decoding of image resources for both render backends.

mod decode;

pub use decode::{DecodeError, decode_bitmap};
