//! Bounded static, animated, and off-UI-thread decoding of image resources for both render backends.

mod animated;
mod decode;
mod loader;

pub use animated::{AnimatedBitmap, AnimationFrame, decode_animated};
pub use decode::{DecodeError, decode_bitmap};
pub use loader::{AsyncImageDecoder, DecodeRequestId, DecodeTicket, DecodedAsset};
