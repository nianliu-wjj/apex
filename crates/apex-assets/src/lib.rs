//! Bounded static, animated, and off-UI-thread decoding of image resources for both render backends.

mod animated;
mod decode;
mod image_cache;
mod loader;
mod media_pdf;
mod scheduler;
mod security;

pub use animated::{AnimatedBitmap, AnimationFrame, decode_animated};
pub use decode::{DecodeError, decode_bitmap};
pub use image_cache::{DEFAULT_IMAGE_CACHE_BUDGET_BYTES, ImageCache};
pub use loader::{AsyncImageDecoder, DecodeRequestId, DecodeTicket, DecodedAsset};
pub use media_pdf::{MediaPlaybackState, MediaViewModel, PdfPageTextSpan, PdfViewModel};
pub use scheduler::{DecodeScheduler, ScheduledDecodeJob};
pub use security::{
    AssetBudgetCache, AssetScope, AssetSecurityError, DEFAULT_ASSET_CACHE_BUDGET_BYTES,
    DEFAULT_MAX_ASSET_FILE_BYTES, DEFAULT_MAX_DECODED_PIXELS,
};
