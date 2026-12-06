//! Bounded static, animated, and off-UI-thread decoding of image resources for both render backends.

mod animated;
mod decode;
mod loader;
mod security;

pub use animated::{AnimatedBitmap, AnimationFrame, decode_animated};
pub use decode::{DecodeError, decode_bitmap};
pub use loader::{AsyncImageDecoder, DecodeRequestId, DecodeTicket, DecodedAsset};
pub use security::{
    AssetBudgetCache, AssetScope, AssetSecurityError, DEFAULT_ASSET_CACHE_BUDGET_BYTES,
    DEFAULT_MAX_ASSET_FILE_BYTES, DEFAULT_MAX_DECODED_PIXELS,
};
