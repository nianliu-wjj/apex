//! Floem / Jalium 深度排版扩展能力（见 `docs/COVERAGE-LEDGERS.md` §2 & §10）：
//! - [`TabExpansion`] / [`expand_tabs`]：可配置 `tab_size` 展开 `\t` 并保留源字节↔展开字节双向映射；
//! - [`OpenTypeFeature`] / [`FontVariationAxis`]：通用 OpenType 特性表与可变字体任意轴；
//! - [`GlyphOutlineCache`]：有界 LRU 字形轮廓与边界缓存；
//! - [`WritingMode`] / [`RubyAnnotation`] / [`TextCombineUpright`]：竖排、Ruby 注音与纵中横；
//! - [`hyphenate_word`]：多音节英文自动连字符断词点计算；
//! - [`truncate_with_ellipsis`] & [`AtlasFillPolicy`]：末尾省略号 `…`、图集 `fill_ratio` 清空阈值与 `U+FFFD` 替代策略。

use std::collections::{HashMap, VecDeque};

use apex::core::Rect;

use crate::text::outline::GlyphOutline;

// =============================================================================
// 1. Tab 展开与源字节↔展开字节双向索引映射（floem.text.tab-expansion）
// =============================================================================

/// Tab 展开结果（携带展开文本与源/视觉双向字节映射表）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabExpansion {
    expanded: String,
    expanded_to_source: Vec<usize>,
    source_to_expanded: Vec<usize>,
}

impl TabExpansion {
    /// 展开为空格后的显示文本。
    #[must_use]
    pub fn expanded(&self) -> &str {
        &self.expanded
    }

    /// `expanded_to_source[exp_byte]` = 对应的源文本字节偏移。
    #[must_use]
    pub fn expanded_to_source(&self) -> &[usize] {
        &self.expanded_to_source
    }

    /// `source_to_expanded[src_byte]` = 对应的展开文本字节偏移。
    #[must_use]
    pub fn source_to_expanded(&self) -> &[usize] {
        &self.source_to_expanded
    }
}

/// 按 `tab_size`（默认 4，至少 1）将 `\t` 展开到下一个制表位并生成精确双向映射。
#[must_use]
pub fn expand_tabs(source: &str, tab_size: usize) -> TabExpansion {
    let tab = tab_size.max(1);
    let mut expanded = String::with_capacity(source.len());
    let mut expanded_to_source = Vec::with_capacity(source.len() + 1);
    let mut source_to_expanded = vec![0usize; source.len() + 1];
    let mut col = 0usize;

    for (src_byte, ch) in source.char_indices() {
        let exp_start = expanded.len();
        for b in 0..ch.len_utf8() {
            source_to_expanded[src_byte + b] = exp_start;
        }
        if ch == '\t' {
            let spaces = tab - (col % tab);
            for _ in 0..spaces {
                expanded.push(' ');
                expanded_to_source.push(src_byte);
            }
            col += spaces;
        } else {
            expanded.push(ch);
            for _ in 0..ch.len_utf8() {
                expanded_to_source.push(src_byte);
            }
            if ch == '\n' {
                col = 0;
            } else {
                col += 1;
            }
        }
    }
    source_to_expanded[source.len()] = expanded.len();
    expanded_to_source.push(source.len());
    TabExpansion {
        expanded,
        expanded_to_source,
        source_to_expanded,
    }
}

// =============================================================================
// 2. OpenType 特性表与可变字体任意轴（floem.text.variable-fonts / JALIUM-09）
// =============================================================================

/// 通用 OpenType 四字符标签特性（例如 `"liga"`, `"calt"`, `"ss01"`, `"tnum"`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OpenTypeFeature {
    tag: [u8; 4],
    value: u16,
}

impl OpenTypeFeature {
    /// 构造 OpenType 特性。
    #[must_use]
    pub const fn new(tag: [u8; 4], value: u16) -> Self {
        Self { tag, value }
    }

    /// 4 字节 ASCII 标签。
    #[must_use]
    pub const fn tag(&self) -> [u8; 4] {
        self.tag
    }

    /// 特性值（0 关闭，1 开启，或样式集序号）。
    #[must_use]
    pub const fn value(&self) -> u16 {
        self.value
    }
}

/// 可变字体任意设计轴坐标（例如 `wght` / `wdth` / `opsz` / `slnt`）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontVariationAxis {
    tag: [u8; 4],
    value: f32,
}

impl FontVariationAxis {
    /// 构造可变字体轴设置。
    #[must_use]
    pub const fn new(tag: [u8; 4], value: f32) -> Self {
        Self { tag, value }
    }

    /// 4 字节轴标签。
    #[must_use]
    pub const fn tag(&self) -> [u8; 4] {
        self.tag
    }

    /// 轴浮点值。
    #[must_use]
    pub const fn value(&self) -> f32 {
        self.value
    }
}

// =============================================================================
// 3. 字形轮廓边界 LRU 缓存（floem.text.glyph-outline-cache）
// =============================================================================

/// 缓存键：`(字体标识, 字形 ID, 字号量化 0.1px)`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OutlineCacheKey {
    font_hash: u64,
    glyph_id: u16,
    size_deci_px: u32,
}

impl OutlineCacheKey {
    /// 构造轮廓缓存键。
    #[must_use]
    pub const fn new(font_hash: u64, glyph_id: u16, size_deci_px: u32) -> Self {
        Self {
            font_hash,
            glyph_id,
            size_deci_px,
        }
    }

    /// 字体句柄哈希。
    #[must_use]
    pub const fn font_hash(&self) -> u64 {
        self.font_hash
    }

    /// 字形 ID。
    #[must_use]
    pub const fn glyph_id(&self) -> u16 {
        self.glyph_id
    }

    /// 量化字号（十分之一像素）。
    #[must_use]
    pub const fn size_deci_px(&self) -> u32 {
        self.size_deci_px
    }
}

/// 有界 LRU 字形轮廓与外接边界缓存。
#[derive(Debug)]
pub struct GlyphOutlineCache {
    capacity: usize,
    entries: HashMap<OutlineCacheKey, (GlyphOutline, Option<Rect>)>,
    order: VecDeque<OutlineCacheKey>,
    hits: u64,
    misses: u64,
}

impl Default for GlyphOutlineCache {
    fn default() -> Self {
        Self::new(4096)
    }
}

impl GlyphOutlineCache {
    /// 以最大条目容量创建轮廓缓存。
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(16),
            entries: HashMap::new(),
            order: VecDeque::new(),
            hits: 0,
            misses: 0,
        }
    }

    /// 查询或惰性插入字形轮廓与边界。
    pub fn get_or_insert(
        &mut self,
        key: OutlineCacheKey,
        compute: impl FnOnce() -> (GlyphOutline, Option<Rect>),
    ) -> &(GlyphOutline, Option<Rect>) {
        if self.entries.contains_key(&key) {
            self.hits = self.hits.saturating_add(1);
            if let Some(pos) = self.order.iter().position(|k| *k == key) {
                self.order.remove(pos);
            }
            self.order.push_back(key);
        } else {
            self.misses = self.misses.saturating_add(1);
            while self.entries.len() >= self.capacity {
                if let Some(oldest) = self.order.pop_front() {
                    self.entries.remove(&oldest);
                } else {
                    break;
                }
            }
            self.entries.insert(key, compute());
            self.order.push_back(key);
        }
        &self.entries[&key]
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
}

// =============================================================================
// 4. 竖排、Ruby 注音、纵中横与自动连字符（JALIUM-08 / F-E08）
// =============================================================================

/// 书写方向模式（CSS `writing-mode`）。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WritingMode {
    /// 默认横排自上而下。
    #[default]
    HorizontalTb,
    /// 东亚竖排自右向左。
    VerticalRl,
    /// 竖排自左向右。
    VerticalLr,
}

/// 东亚 Ruby 注音（振り仮名 / 拼音标注）。
#[derive(Debug, Clone, PartialEq)]
pub struct RubyAnnotation {
    base: String,
    ruby: String,
    scale: f32,
}

impl RubyAnnotation {
    /// 构造 Ruby 注音。
    #[must_use]
    pub fn new(base: impl Into<String>, ruby: impl Into<String>, scale: f32) -> Self {
        Self {
            base: base.into(),
            ruby: ruby.into(),
            scale,
        }
    }

    /// 基准正文。
    #[must_use]
    pub fn base(&self) -> &str {
        &self.base
    }

    /// 上方/右侧注音文字。
    #[must_use]
    pub fn ruby(&self) -> &str {
        &self.ruby
    }

    /// 注音字号相对于正文的缩放比例。
    #[must_use]
    pub const fn scale(&self) -> f32 {
        self.scale
    }
}

/// 竖排纵中横（CSS `text-combine-upright`）。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum TextCombineUpright {
    /// 不合并。
    #[default]
    None,
    /// 合并所有短字符为单格横向。
    All,
    /// 合并至多 `n` 位数字（2..=4）。
    Digits(u8),
}

/// 轻量确定性英文音节连字符断词器（返回合法插入 `'-'` 的字节下标列表）。
#[must_use]
pub fn hyphenate_word(word: &str) -> Vec<usize> {
    if word.len() < 6 || !word.is_ascii() {
        return Vec::new();
    }
    let bytes = word.as_bytes();
    let is_vowel = |b: u8| {
        matches!(
            b.to_ascii_lowercase(),
            b'a' | b'e' | b'i' | b'o' | b'u' | b'y'
        )
    };
    let mut breaks = Vec::new();
    let mut i = 2usize;
    while i + 2 < bytes.len() {
        // V-C-V 或 V-C-C-V 模式切分音节
        if is_vowel(bytes[i - 1]) && !is_vowel(bytes[i]) && is_vowel(bytes[i + 1]) {
            breaks.push(i);
            i += 2;
            continue;
        }
        if is_vowel(bytes[i - 1])
            && !is_vowel(bytes[i])
            && !is_vowel(bytes[i + 1])
            && i + 2 < bytes.len()
            && is_vowel(bytes[i + 2])
        {
            breaks.push(i + 1);
            i += 2;
            continue;
        }
        i += 1;
    }
    breaks
}

// =============================================================================
// 5. 省略号截断 & 图集 fill_ratio / U+FFFD 策略（floem / EGUI-14 / EGUI-15）
// =============================================================================

/// 按字符数上限截断文本并追加标准省略号 `…`（`U+2026`）。
#[must_use]
pub fn truncate_with_ellipsis(text: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_owned();
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// 字形图集填充率清理策略与缺字替代策略（对齐 `EGUI-14` & `EGUI-15`）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtlasFillPolicy {
    fill_ratio_threshold: f32,
    replace_missing_with_fffd: bool,
}

impl Default for AtlasFillPolicy {
    fn default() -> Self {
        Self {
            fill_ratio_threshold: 0.85,
            replace_missing_with_fffd: true,
        }
    }
}

impl AtlasFillPolicy {
    /// 构造图集填充策略。
    #[must_use]
    pub const fn new(fill_ratio_threshold: f32, replace_missing_with_fffd: bool) -> Self {
        Self {
            fill_ratio_threshold,
            replace_missing_with_fffd,
        }
    }

    /// 图集清空重建填充率阈值。
    #[must_use]
    pub const fn fill_ratio_threshold(&self) -> f32 {
        self.fill_ratio_threshold
    }

    /// 缺字时是否显式渲染 `U+FFFD`。
    #[must_use]
    pub const fn replace_missing_with_fffd(&self) -> bool {
        self.replace_missing_with_fffd
    }

    /// 根据当前图集已占用像素数与总像素数判定是否应当清空重建。
    #[must_use]
    pub fn should_rebuild(self, used_pixels: usize, total_pixels: usize) -> bool {
        if total_pixels == 0 {
            return false;
        }
        (used_pixels as f32 / total_pixels as f32) >= self.fill_ratio_threshold
    }

    /// 缺字替代字符。
    #[must_use]
    pub const fn fallback_char(self) -> Option<char> {
        if self.replace_missing_with_fffd {
            Some('\u{FFFD}')
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_expansion_preserves_bidirectional_byte_mapping() {
        let exp = expand_tabs("a\tb\ncd\te", 4);
        assert_eq!(exp.expanded, "a   b\ncd  e");
        // 源字节 2 ('b') 在展开文本中位于字节 4
        assert_eq!(exp.source_to_expanded[2], 4);
        assert_eq!(exp.expanded_to_source[4], 2);
        // 制表符占用的展开位置 1..4 全部指回源字节 1
        assert_eq!(exp.expanded_to_source[1], 1);
        assert_eq!(exp.expanded_to_source[3], 1);
    }

    #[test]
    fn ellipsis_hyphenation_atlas_policy_and_outline_cache_work() {
        assert_eq!(truncate_with_ellipsis("ApexFramework", 6), "ApexF…");
        assert_eq!(truncate_with_ellipsis("Apex", 6), "Apex");
        assert!(!hyphenate_word("rendering").is_empty());

        let policy = AtlasFillPolicy::default();
        assert!(!policy.should_rebuild(50, 100));
        assert!(policy.should_rebuild(90, 100));
        assert_eq!(policy.fallback_char(), Some('\u{FFFD}'));

        let mut cache = GlyphOutlineCache::new(4);
        let k = OutlineCacheKey {
            font_hash: 1,
            glyph_id: 65,
            size_deci_px: 160,
        };
        let _ = cache.get_or_insert(k, || (GlyphOutline::default(), None));
        let _ = cache.get_or_insert(k, || (GlyphOutline::default(), None));
        assert_eq!(cache.misses(), 1);
        assert_eq!(cache.hits(), 1);
    }
}
