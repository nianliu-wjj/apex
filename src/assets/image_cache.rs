//! 视图级有界 LRU 图片缓存（对齐 GPUI `image_cache`，见 §6.8.3 v1.5）。
//!
//! 在 `apex-assets` 既有解码安全限制之上提供按 `(uri/key)` 索引的 LRU 位图复用缓存，
//! 避免长列表图片反复解码与内存无限增长。

use std::collections::{HashMap, VecDeque};

use apex::scene::Bitmap;

/// 默认视图级图片缓存预算（64 MiB）。
pub const DEFAULT_IMAGE_CACHE_BUDGET_BYTES: usize = 64 * 1024 * 1024;

/// 视图级有界 LRU 图片缓存。
#[derive(Debug)]
pub struct ImageCache {
    budget_bytes: usize,
    used_bytes: usize,
    entries: HashMap<String, (Bitmap, usize)>,
    order: VecDeque<String>,
    hits: u64,
    misses: u64,
}

impl Default for ImageCache {
    fn default() -> Self {
        Self::new(DEFAULT_IMAGE_CACHE_BUDGET_BYTES)
    }
}

impl ImageCache {
    /// 用指定字节上限创建图片缓存。
    #[must_use]
    pub fn new(budget_bytes: usize) -> Self {
        Self {
            budget_bytes: budget_bytes.max(1024),
            used_bytes: 0,
            entries: HashMap::new(),
            order: VecDeque::new(),
            hits: 0,
            misses: 0,
        }
    }

    /// 按键查询已缓存的位图并刷新其 LRU 新鲜度。
    pub fn get(&mut self, key: &str) -> Option<Bitmap> {
        let bmp = self.entries.get(key).map(|(b, _)| b.clone());
        if bmp.is_some() {
            self.hits = self.hits.saturating_add(1);
            self.touch(key);
        } else {
            self.misses = self.misses.saturating_add(1);
        }
        bmp
    }

    /// 写入一张已解码位图；超出总预算时自动按 LRU 淘汰最久未用条目。
    /// 若单张位图本身大于总预算，返回 `false` 拒绝入缓存（防止清空全部已有热缓存）。
    pub fn insert(&mut self, key: impl Into<String>, bitmap: Bitmap) -> bool {
        let bytes = bitmap.bytes().len();
        if bytes > self.budget_bytes {
            return false;
        }
        let key = key.into();
        if let Some((_, old_bytes)) = self.entries.remove(&key) {
            self.used_bytes = self.used_bytes.saturating_sub(old_bytes);
            self.remove_from_order(&key);
        }
        while self.used_bytes.saturating_add(bytes) > self.budget_bytes {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if let Some((_, evicted)) = self.entries.remove(&oldest) {
                self.used_bytes = self.used_bytes.saturating_sub(evicted);
            }
        }
        self.used_bytes = self.used_bytes.saturating_add(bytes);
        self.entries.insert(key.clone(), (bitmap, bytes));
        self.order.push_back(key);
        true
    }

    /// 查询或通过 `decode` 惰性解码并入缓存。
    ///
    /// # Errors
    /// 解码回调返回错误时原样透传。
    pub fn get_or_decode<E>(
        &mut self,
        key: &str,
        decode: impl FnOnce() -> Result<Bitmap, E>,
    ) -> Result<Bitmap, E> {
        if let Some(hit) = self.get(key) {
            return Ok(hit);
        }
        let bmp = decode()?;
        let _ = self.insert(key.to_owned(), bmp.clone());
        Ok(bmp)
    }

    /// 清空全部缓存条目。
    pub fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
        self.used_bytes = 0;
    }

    /// 当前已占字节数。
    #[must_use]
    pub const fn used_bytes(&self) -> usize {
        self.used_bytes
    }

    /// 当前缓存条目数。
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 缓存是否为空。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 命中次数。
    #[must_use]
    pub const fn hits(&self) -> u64 {
        self.hits
    }

    /// 未命中次数。
    #[must_use]
    pub const fn misses(&self) -> u64 {
        self.misses
    }

    fn touch(&mut self, key: &str) {
        self.remove_from_order(key);
        self.order.push_back(key.to_owned());
    }

    fn remove_from_order(&mut self, key: &str) {
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
        }
    }
}

#[cfg(test)]
mod tests {
    use apex::core::PhysicalSize;
    use apex::scene::{BitmapError, BitmapFormat};

    use super::*;

    fn make_bitmap(w: u32, h: u32) -> Result<Bitmap, BitmapError> {
        Bitmap::new(
            PhysicalSize::new(w, h),
            BitmapFormat::Rgba8Srgb,
            vec![255u8; (w * h * 4) as usize],
        )
    }

    #[test]
    fn image_cache_evicts_lru_and_tracks_reuse_hits() -> Result<(), BitmapError> {
        // 每张 16x16 RGBA8 = 1024 B；预算 2048 B 最多容纳 2 张。
        let mut cache = ImageCache::new(2048);
        assert!(cache.insert("a", make_bitmap(16, 16)?));
        assert!(cache.insert("b", make_bitmap(16, 16)?));
        // 访问 "a" 使其变热，随后插入 "c" 应淘汰最久未用的 "b"。
        assert!(cache.get("a").is_some());
        assert!(cache.insert("c", make_bitmap(16, 16)?));
        assert!(cache.get("a").is_some());
        assert!(cache.get("b").is_none());
        assert!(cache.get("c").is_some());
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.used_bytes(), 2048);
        assert_eq!(cache.hits(), 3);
        assert_eq!(cache.misses(), 1);
        Ok(())
    }
}
