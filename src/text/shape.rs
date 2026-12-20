use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use apex::core::{Point, Rect, Rgba};
use apex::scene::{BitmapError, ImageQuad};
use lru::LruCache;
use parley::fontique::{Blob, Collection, CollectionOptions};
use parley::{
    Affinity, Alignment, AlignmentOptions, Cursor, FontContext, FontFamily, FontFeatures,
    FontStyle, FontVariations, FontWeight, Layout, LayoutContext, LineHeight, Selection,
    StyleProperty,
};
use thiserror::Error;

use crate::text::atlas::Atlas;
use crate::text::kinsoku::AtlasDirtyRect;

/// Maximum UTF-8 length accepted in one shaped paragraph.
pub const MAX_TEXT_BYTES: usize = 16 * 1024;
const MAX_FAMILY_BYTES: usize = 512;
const MAX_FONT_BYTES: usize = 64 * 1024 * 1024;
const MAX_LINE_HEIGHT: f32 = 1_048_576.0;
const SHORT_TEXT_BYTES: usize = 128;
const SHORT_SHAPE_CAPACITY: NonZeroUsize = NonZeroUsize::MIN.saturating_add(2047);
const LONG_SHAPE_CAPACITY: NonZeroUsize = NonZeroUsize::MIN.saturating_add(127);

/// Line-box height for a shaped paragraph.
#[derive(Debug, Default, Clone, Copy, Hash, PartialEq, Eq)]
pub enum TextLineHeight {
    /// Use the font metrics.
    #[default]
    Normal,
    /// Multiple of the font size, encoded as `f32` bits.
    Relative(u32),
    /// Logical pixels, encoded as `f32` bits.
    Absolute(u32),
}

impl TextLineHeight {
    /// Sets a font-size multiplier. The resolved height is checked during shaping.
    #[must_use]
    pub fn relative(multiplier: f32) -> Self {
        Self::Relative((multiplier + 0.0).to_bits())
    }

    /// Sets a height in logical pixels. The value is checked during shaping.
    #[must_use]
    pub fn absolute(pixels: f32) -> Self {
        Self::Absolute((pixels + 0.0).to_bits())
    }

    /// 把行高解析成逻辑像素。`Normal` 用 1.2 倍字号的常见默认值。
    ///
    /// 该值用于「按行数推算块高」（例如 `line-clamp-N`），不是精确的行盒高度——
    /// 精确值只有整形后才知道。用它限制高度时配合裁剪即可得到 CSS 的观感。
    #[must_use]
    pub fn resolved_px(self, font_size: f32) -> f32 {
        let size = if font_size.is_finite() && font_size > 0.0 {
            font_size
        } else {
            16.0
        };
        match self {
            Self::Normal => size * 1.2,
            Self::Relative(bits) => {
                let ratio = f32::from_bits(bits);
                if ratio.is_finite() && ratio > 0.0 {
                    ratio * size
                } else {
                    size * 1.2
                }
            }
            Self::Absolute(bits) => {
                let px = f32::from_bits(bits);
                if px.is_finite() && px > 0.0 {
                    px
                } else {
                    size * 1.2
                }
            }
        }
    }

    fn to_parley(self, font_size: f32) -> Result<Option<LineHeight>, TextError> {
        let (height, value) = match self {
            Self::Normal => return Ok(None),
            Self::Relative(bits) => {
                let ratio = f32::from_bits(bits);
                (ratio * font_size, LineHeight::FontSizeRelative(ratio))
            }
            Self::Absolute(bits) => {
                let px = f32::from_bits(bits);
                (px, LineHeight::Absolute(px))
            }
        };
        if !(0.0..=MAX_LINE_HEIGHT).contains(&height) {
            return Err(TextError::LineHeight(height));
        }
        Ok(Some(value))
    }
}

/// 首个字素簇的结束字节偏移（`::first-letter` 的作用范围）。
///
/// 用字素簇而不是「第一个 char」：`e` + 组合重音应作为一个整体放大，
/// emoji 的 ZWJ 序列同理。
fn first_grapheme_end(text: &str) -> Option<usize> {
    use unicode_segmentation::UnicodeSegmentation;
    text.grapheme_indices(true).nth(1).map(|(end, _)| end)
}

/// `::first-letter` 的样式覆盖。
///
/// 只改字号与字重两项——这是首字下沉（drop cap）最常用的组合，也是唯一能保证
/// 整形后行高仍可预测的组合。其他属性（颜色、装饰）仍走整段样式。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FirstLetterStyle {
    size_scale: f32,
    weight: Option<u16>,
}

impl FirstLetterStyle {
    /// 构造 `::first-letter` 样式覆盖。
    #[must_use]
    pub const fn new(size_scale: f32, weight: Option<u16>) -> Self {
        Self { size_scale, weight }
    }

    /// 字号倍数（相对于段落字号）。
    #[must_use]
    pub const fn size_scale(&self) -> f32 {
        self.size_scale
    }

    /// 字重覆盖（`None` 保持段落字重）。
    #[must_use]
    pub const fn weight(&self) -> Option<u16> {
        self.weight
    }
}

/// 行内水平对齐（渲染层可用的四态）。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum LineAlignment {
    /// 跟随文本方向：LTR 左、RTL 右。
    #[default]
    Start,
    /// 居中。
    Center,
    /// 右对齐（RTL 时是左）。
    End,
    /// 两端对齐；每段最后一行仍按起始边对齐。
    Justify,
}

/// 将英文长词按 [`crate::text::hyphenate_word`] 音节边界插入软连字符 `U+00AD`，供 Parley 断行消费（#92）。
fn insert_soft_hyphens(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 16);
    let mut word = String::new();
    let flush_word = |w: &mut String, dst: &mut String| {
        if w.is_empty() {
            return;
        }
        let breaks = crate::text::hyphenate_word(w);
        if breaks.is_empty() {
            dst.push_str(w);
        } else {
            let mut last = 0usize;
            for pos in breaks {
                if pos > last && pos < w.len() && w.is_char_boundary(pos) {
                    dst.push_str(&w[last..pos]);
                    dst.push('\u{00AD}');
                    last = pos;
                }
            }
            dst.push_str(&w[last..]);
        }
        w.clear();
    };
    for ch in input.chars() {
        if ch.is_ascii_alphabetic() {
            word.push(ch);
        } else {
            flush_word(&mut word, &mut out);
            out.push(ch);
        }
    }
    flush_word(&mut word, &mut out);
    out
}

/// 应用行内水平对齐。
///
/// 四态 `alignment` 优先；未设置时回退到旧的 `centered_lines` 两态开关，
/// 保证既有按钮居中行为不变。
fn apply_alignment(
    layout: &mut Layout<Option<Rgba>>,
    alignment: Option<LineAlignment>,
    centered_lines: bool,
) {
    let Some(alignment) = alignment.or_else(|| centered_lines.then_some(LineAlignment::Center))
    else {
        return;
    };
    layout.set_alignment(
        match alignment {
            LineAlignment::Start => Alignment::Start,
            LineAlignment::Center => Alignment::Center,
            LineAlignment::End => Alignment::End,
            LineAlignment::Justify => Alignment::Justify,
        },
        AlignmentOptions {
            align_when_overflowing: true,
            ..AlignmentOptions::default()
        },
    );
}

/// Uniform paragraph styling. Paint color does not affect logical shaping.
#[derive(Debug, Clone, Copy, PartialEq, apex_macros::Getter, apex_macros::Setter)]
pub struct TextStyle<'a> {
    family: Option<&'a str>,
    size: f32,
    weight: u16,
    tabular_numbers: bool,
    italic: bool,
    line_height: TextLineHeight,
    centered_lines: bool,
    quantized_layout: bool,
    letter_spacing: f32,
    /// 行内水平对齐。`None` 表示跟随文本方向（LTR 左对齐、RTL 右对齐）。
    alignment: Option<LineAlignment>,
    /// 可见行数上限（`line-clamp-N` / `truncate` 的整形侧表达）。
    max_rows: Option<usize>,
    /// CJK 标点挤压强度（`text-spacing-trim` 对标）。
    punctuation_squeeze: crate::text::PunctuationSqueeze,
    /// `::first-letter` 覆盖。
    first_letter: Option<FirstLetterStyle>,
    /// `::first-line` 的字号倍数。
    first_line_scale: Option<f32>,
    /// 可配置 Tab 展开列宽（`0` 表示关闭，>0 走 `typography_ext::expand_tabs`，#92）。
    tab_size: u8,
    /// 自动英文音节连字符断词开关（走 `typography_ext::hyphenate_word`，#92）。
    auto_hyphens: bool,
    /// CSS `writing-mode` 书写方向（#92）。
    writing_mode: crate::text::WritingMode,
    /// 竖排纵中横策略（#92）。
    combine_upright: crate::text::TextCombineUpright,
    /// 通用 OpenType `font-feature-settings` 字符串（如 `"'liga' 0, 'ss01' 1"`，#92）。
    font_features: Option<&'a str>,
    /// 可变字体 `font-variation-settings` 字符串（如 `"'wght' 650"`，#92）。
    font_variations: Option<&'a str>,
}

impl<'a> TextStyle<'a> {
    /// Creates a paragraph style using the font's default numeral spacing.
    #[must_use]
    pub const fn with_all(family: Option<&'a str>, size: f32, weight: u16) -> Self {
        Self {
            family,
            size,
            weight,
            tabular_numbers: false,
            italic: false,
            line_height: TextLineHeight::Normal,
            centered_lines: false,
            quantized_layout: false,
            letter_spacing: 0.0,
            alignment: None,
            max_rows: None,
            punctuation_squeeze: crate::text::PunctuationSqueeze::None,
            first_letter: None,
            first_line_scale: None,
            tab_size: 0,
            auto_hyphens: false,
            writing_mode: crate::text::WritingMode::HorizontalTb,
            combine_upright: crate::text::TextCombineUpright::None,
            font_features: None,
            font_variations: None,
        }
    }

    /// 启用 Tab 展开列宽（>0 时在整形前将 `\t` 展开到制表位，#92）。
    #[must_use]
    pub const fn with_tab_size(mut self, tab_size: u8) -> Self {
        self.tab_size = tab_size;
        self
    }

    /// 开关自动连字符断词（`hyphens: auto`，#92）。
    #[must_use]
    pub const fn with_auto_hyphens(mut self, enabled: bool) -> Self {
        self.auto_hyphens = enabled;
        self
    }

    /// 设置书写方向（横排/竖排，#92）。
    #[must_use]
    pub const fn with_writing_mode(mut self, mode: crate::text::WritingMode) -> Self {
        self.writing_mode = mode;
        self
    }

    /// 设置竖排纵中横策略（#92）。
    #[must_use]
    pub const fn with_combine_upright(mut self, mode: crate::text::TextCombineUpright) -> Self {
        self.combine_upright = mode;
        self
    }

    /// 设置通用 OpenType `font-feature-settings`（#92）。
    #[must_use]
    pub const fn with_font_features(mut self, features: &'a str) -> Self {
        self.font_features = Some(features);
        self
    }

    /// 设置可变字体 `font-variation-settings`（#92）。
    #[must_use]
    pub const fn with_font_variations(mut self, variations: &'a str) -> Self {
        self.font_variations = Some(variations);
        self
    }

    /// Requests equal-width numerals in fonts exposing the OpenType `tnum` feature.
    #[must_use]
    pub const fn with_tabular_numbers(mut self, enabled: bool) -> Self {
        self.tabular_numbers = enabled;
        self
    }

    /// Requests an italic face, or a synthesized slant if the font supports it.
    #[must_use]
    pub const fn with_italic(mut self, enabled: bool) -> Self {
        self.italic = enabled;
        self
    }

    /// Sets the line-box height without changing the glyph size.
    #[must_use]
    pub const fn with_line_height(mut self, line_height: TextLineHeight) -> Self {
        self.line_height = line_height;
        self
    }

    /// 设置 `::first-letter` 覆盖（首字下沉）。
    #[must_use]
    pub const fn with_first_letter(mut self, style: FirstLetterStyle) -> Self {
        self.first_letter = Some(style);
        self
    }

    /// 设置 `::first-line` 的字号倍数。
    #[must_use]
    pub const fn with_first_line_scale(mut self, scale: f32) -> Self {
        self.first_line_scale = Some(scale);
        self
    }

    /// 设置 CJK 标点挤压强度。
    ///
    /// 该值不改变整形结果，而是供布局层用 [`crate::text::squeeze_positions`] 计算行内位置；
    /// `ShapedText` 会把它带出去，便于调用方与整形结果一起传递。
    #[must_use]
    pub const fn with_punctuation_squeeze(
        mut self,
        strength: crate::text::PunctuationSqueeze,
    ) -> Self {
        self.punctuation_squeeze = strength;
        self
    }

    /// 限制可见行数（`0` 表示不限制）。
    ///
    /// 这是 `line-clamp-N` / `truncate` 在整形层的表达：超出部分既不测量也不绘制，
    /// 与只夹布局高度的做法相比不会留下被裁一半的行。
    #[must_use]
    pub const fn with_max_rows(mut self, rows: usize) -> Self {
        self.max_rows = if rows == 0 { None } else { Some(rows) };
        self
    }

    /// 仅在 `alignment` 为 `Some` 时设置对齐；`None` 保持既有行为不变。
    #[must_use]
    pub const fn with_optional_alignment(mut self, alignment: Option<LineAlignment>) -> Self {
        if alignment.is_some() {
            self.alignment = alignment;
        }
        self
    }

    /// 设置行内水平对齐（CSS `text-align`）。
    ///
    /// 与 [`Self::with_centered_lines`] 的关系：后者是旧的两态开关（居中/不居中），
    /// 本方法是完整四态。两者同时设置时以本方法为准。
    #[must_use]
    pub const fn with_alignment(mut self, alignment: LineAlignment) -> Self {
        self.alignment = Some(alignment);
        self
    }

    /// Sets extra spacing between letters in logical pixels (CSS `letter-spacing`).
    ///
    /// 负值收紧字距；按 CSS Text 4 §8.2.1，连写脚本（阿拉伯文、天城文等）忽略该值。
    #[must_use]
    pub const fn with_letter_spacing(mut self, px: f32) -> Self {
        self.letter_spacing = px;
        self
    }

    /// Centers each line within the wrap width, or the longest line if unconstrained.
    #[must_use]
    pub const fn with_centered_lines(mut self, enabled: bool) -> Self {
        self.centered_lines = enabled;
        self
    }

    /// Rounds font metrics and line positions in logical pixels, independently of paint DPI.
    #[must_use]
    pub const fn with_quantized_layout(mut self, enabled: bool) -> Self {
        self.quantized_layout = enabled;
        self
    }

    /// Sets the CSS font family list.
    #[must_use]
    pub const fn with_family(mut self, family: Option<&'a str>) -> Self {
        self.family = family;
        self
    }

    /// Sets the logical font size in pixels (`0.5..=128.0`).
    #[must_use]
    pub const fn with_size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// Sets the CSS font weight (`1..=1000`).
    #[must_use]
    pub const fn with_weight(mut self, weight: u16) -> Self {
        self.weight = weight;
        self
    }
}

impl Default for TextStyle<'_> {
    fn default() -> Self {
        Self::with_all(None, 16.0, 400)
    }
}

/// Why a paragraph could not be prepared.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum TextError {
    /// Paragraph UTF-8 length exceeds the per-layout limit.
    #[error("Paragraph exceeds the limit of {MAX_TEXT_BYTES} bytes: {0}.")]
    TextLength(usize),
    /// The font family list exceeds the tolerated UTF-8 length.
    #[error("Font family list exceeds the limit of {MAX_FAMILY_BYTES} bytes: {0}.")]
    FamilyLength(usize),
    /// Font bytes exceed the registration limit or do not describe a usable face.
    #[error("No usable font faces in the supplied {0} bytes.")]
    FontData(usize),
    /// Logical font size is outside the supported range.
    #[error("Invalid logical font size: {0}.")]
    FontSize(f32),
    /// Font weight is outside the CSS-defined range.
    #[error("Invalid font weight: {0}.")]
    FontWeight(u16),
    /// Resolved line height must be within `0..=1_048_576` logical pixels.
    #[error("Invalid paragraph line height: {0}.")]
    LineHeight(f32),
    /// The optional wrap width must be finite and non-negative.
    #[error("Invalid paragraph wrap width: {0}.")]
    WrapWidth(f32),
    /// A colored span is empty, overlaps its predecessor, or is not a valid UTF-8 byte range.
    #[error("Invalid foreground span: {0:?}.")]
    ForegroundSpan(Range<usize>),
    /// Paint position or DPI is invalid, or the physical font size exceeds 256 pixels.
    #[error("Invalid glyph paint position or raster scale: {0}.")]
    RasterScale(f64),
    /// Unusually large glyphs or paragraphs exceed the atlas raster budget.
    #[error("Paragraph glyphs exceed the raster atlas budget.")]
    RasterBudget,
    /// System native text backend is unavailable; callers should fall back to Parley.
    #[error("System text backend unavailable: {0}.")]
    Unavailable(String),
    /// The renderer could not create the bitmap or subregion.
    #[error(transparent)]
    Bitmap(#[from] BitmapError),
}

/// Cumulative paragraph cache counters for one text system.
#[derive(
    Debug,
    Default,
    Clone,
    Copy,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct TextCacheStats {
    shape_hits: u64,
    shape_misses: u64,
    glyph_hits: u64,
    glyph_misses: u64,
    atlas_evictions: u64,
}

/// A decoration painted relative to the shaped paragraph's baseline.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum TextDecoration {
    /// No line decoration.
    #[default]
    None,
    /// A line below the baseline.
    Underline,
    /// A line through the glyphs.
    LineThrough,
}

/// 每个整形结果（及其行数变体）分配一个单调递增的稳定身份，供字形布局缓存做键。
static NEXT_SHAPE_ID: AtomicU64 = AtomicU64::new(1);

fn next_shape_id() -> u64 {
    NEXT_SHAPE_ID.fetch_add(1, Ordering::Relaxed)
}

/// An immutable logical paragraph, independent of paint origin and monitor DPI.
pub struct ShapedText {
    /// 稳定缓存身份（不受 `Arc` 地址复用影响）。
    pub(super) cache_id: u64,
    pub(super) layout: Layout<Option<Rgba>>,
    /// 可见行数上限（egui `max_rows` 对标）。
    ///
    /// `None` 表示不限制。行数由整形决定，无法在断行前得知，因此这里不在 parley 里
    /// 截断，而是在**消费侧**（尺寸、行遍历、装饰、绘制）统一遵守。这样既不用改
    /// 上游库，也保证「测量出来的高度」与「实际画出来的行数」一致。
    pub(super) max_rows: Option<usize>,
    /// 整形时的标点挤压强度，供布局层复用。
    pub(super) punctuation_squeeze: crate::text::PunctuationSqueeze,
    /// 排版书写方向（横排 / 竖排，`WritingMode`）。
    pub(super) writing_mode: crate::text::WritingMode,
    /// 竖排纵中横策略（`TextCombineUpright`）。
    pub(super) combine_upright: crate::text::TextCombineUpright,
}

impl ShapedText {
    /// 返回整形结果的稳定缓存身份。
    #[must_use]
    pub(super) const fn cache_id(&self) -> u64 {
        self.cache_id
    }

    /// 返回本次整形记录的书写方向。
    #[must_use]
    pub const fn writing_mode(&self) -> crate::text::WritingMode {
        self.writing_mode
    }

    /// 返回本次整形记录的纵中横策略。
    #[must_use]
    pub const fn combine_upright(&self) -> crate::text::TextCombineUpright {
        self.combine_upright
    }

    /// 按当前标点挤压策略对一行字素步进列表计算挤压后的水平起始位置（`cpui.render.punctuation-squeeze`）。
    #[must_use]
    pub fn squeezed_positions(&self, line_text: &str, advances: &[f32]) -> Vec<f32> {
        let chars: Vec<char> = line_text.chars().collect();
        let mut cursor = 0usize;
        crate::text::punctuation::squeeze_positions(
            &chars,
            |_| {
                let adv = advances.get(cursor).copied().unwrap_or(0.0);
                cursor += 1;
                adv
            },
            self.punctuation_squeeze,
        )
    }

    /// 返回一个只显示前 `rows` 行的副本视角。
    ///
    /// 用于实现 CSS `line-clamp` / egui `max_rows`：高度按可见行累加，
    /// 超出的行既不参与测量也不参与绘制。`rows == 0` 视为不限制。
    #[must_use]
    pub fn with_max_rows(self: std::sync::Arc<Self>, rows: usize) -> std::sync::Arc<Self> {
        if rows == 0 {
            return self;
        }
        if self.max_rows.is_some_and(|current| current <= rows) {
            return self;
        }
        match std::sync::Arc::try_unwrap(self) {
            Ok(mut owned) => {
                owned.max_rows = Some(rows);
                owned.cache_id = next_shape_id();
                std::sync::Arc::new(owned)
            }
            Err(shared) => {
                // 缓存里还有别的持有者：复制一份再改，避免改到共享的整形缓存。
                let mut owned = Self {
                    cache_id: next_shape_id(),
                    layout: shared.layout.clone(),
                    max_rows: Some(rows),
                    punctuation_squeeze: shared.punctuation_squeeze,
                    writing_mode: shared.writing_mode,
                    combine_upright: shared.combine_upright,
                };
                if let Some(current) = shared.max_rows {
                    owned.max_rows = Some(current.min(rows));
                }
                std::sync::Arc::new(owned)
            }
        }
    }

    /// 整形时使用的标点挤压强度。
    #[must_use]
    pub const fn punctuation_squeeze(&self) -> crate::text::PunctuationSqueeze {
        self.punctuation_squeeze
    }

    /// 实际参与布局与绘制的行数。
    #[must_use]
    pub fn visible_rows(&self) -> usize {
        let total = self.layout.lines().len();
        self.max_rows.map_or(total, |rows| total.min(rows))
    }

    /// Logical layout width and height, excluding hanging whitespace.
    /// Preserved trailing whitespace that fits within its line remains included.
    ///
    /// 设置了行数上限时，高度只累加可见行。
    #[must_use]
    pub fn size(&self) -> [f32; 2] {
        match self.max_rows {
            None => [self.layout.width(), self.layout.height()],
            Some(_) => {
                let height: f32 = self
                    .layout
                    .lines()
                    .take(self.visible_rows())
                    .map(|line| line.metrics().line_height)
                    .sum();
                [self.layout.width(), height]
            }
        }
    }

    /// Logical advance width including trailing whitespace.
    ///
    /// Use this for line measurement; [`Self::size`] keeps its layout-width contract.
    #[must_use]
    pub fn advance_width(&self) -> f32 {
        self.layout.full_width()
    }

    /// First baseline, in logical pixels relative to the paragraph origin.
    #[must_use]
    pub fn first_baseline(&self) -> Option<f32> {
        self.layout
            .lines()
            .next()
            .map(|line| line.metrics().baseline)
    }

    /// Returns one logical decoration rectangle per non-empty line, using its leading font's
    /// metrics and excluding trailing whitespace. Coordinates are relative to the paragraph.
    pub fn decoration_rects(&self, decoration: TextDecoration) -> impl Iterator<Item = Rect> + '_ {
        self.layout
            .lines()
            .take(self.visible_rows())
            .filter_map(move |line| {
                let metrics = line.metrics();
                let run = line.runs().next()?;
                let font = run.font_metrics();
                let (offset, thickness) = match decoration {
                    TextDecoration::None => return None,
                    TextDecoration::Underline => (font.underline_offset, font.underline_size),
                    TextDecoration::LineThrough => {
                        (font.strikethrough_offset, font.strikethrough_size)
                    }
                };
                let hanging_left = if self.is_rtl() {
                    metrics.hanging_advance
                } else {
                    0.0
                };
                Rect::from_xywh(
                    metrics.inline_min_coord + metrics.offset + hanging_left,
                    metrics.baseline - offset,
                    metrics.advance - metrics.hanging_advance,
                    thickness.max(1.0),
                )
            })
    }

    /// Returns the original UTF-8 byte range for each displayed line, in vertical order.
    pub fn line_ranges(&self) -> impl Iterator<Item = Range<usize>> + '_ {
        self.layout
            .lines()
            .take(self.visible_rows())
            .map(|line| line.text_range())
    }

    /// Returns true if automatic paragraph direction resolved to right-to-left.
    #[must_use]
    pub fn is_rtl(&self) -> bool {
        self.layout.is_rtl()
    }

    /// Logical caret rectangle relative to the text origin, with a 1-pixel width.
    #[must_use]
    pub fn caret(&self, byte: usize) -> Option<Rect> {
        let cursor = Cursor::from_byte_index(&self.layout, byte, Affinity::Downstream);
        let rect = cursor.geometry(&self.layout, 1.0);
        Rect::from_edges(
            rect.x0 as f32,
            rect.y0 as f32,
            rect.x1 as f32,
            rect.y1 as f32,
        )
    }

    /// Visual rectangles for selecting the given UTF-8 byte range, in local coordinates.
    #[must_use]
    pub fn selection(&self, range: Range<usize>) -> Vec<Rect> {
        let anchor = Cursor::from_byte_index(&self.layout, range.start, Affinity::Downstream);
        let focus = Cursor::from_byte_index(&self.layout, range.end, Affinity::Upstream);
        let mut result = Vec::new();
        Selection::new(anchor, focus).geometry_with(&self.layout, |rect, _| {
            result.extend(Rect::from_edges(
                rect.x0 as f32,
                rect.y0 as f32,
                rect.x1 as f32,
                rect.y1 as f32,
            ));
        });
        result
    }

    /// Finds the nearest insertion boundary as a UTF-8 byte offset.
    /// Coordinates are relative to the paragraph origin; non-finite input has no hit.
    #[must_use]
    pub fn byte_at(&self, point: Point) -> Option<usize> {
        let (x, y) = (*point.x() as f32, *point.y() as f32);
        (x.is_finite() && y.is_finite()).then(|| Cursor::from_point(&self.layout, x, y).index())
    }
}

#[derive(Clone, Default, Hash, PartialEq, Eq)]
struct ShapeKey {
    text: String,
    foregrounds: Vec<(Range<usize>, Rgba)>,
    family: String,
    size: u32,
    weight: u16,
    tabular_numbers: bool,
    italic: bool,
    line_height: TextLineHeight,
    centered_lines: bool,
    quantized_layout: bool,
    /// 字距参与缓存键：不同字距下的度量与字形位置都不同。
    letter_spacing: u32,
    /// 对齐参与缓存键：不同对齐下每一行的原点不同。
    alignment: Option<u8>,
    /// 行数上限参与缓存键：不同上限给出不同的高度与可见行集合。
    max_rows: Option<usize>,
    /// 标点挤压强度参与缓存键：`ShapedText` 会带出该值供布局层使用。
    punctuation_squeeze: u8,
    /// 首字母样式参与缓存键（字号位 + 字重）。
    first_letter: Option<(u32, u16)>,
    /// 首行缩放参与缓存键。
    first_line_scale: Option<u32>,
    /// Tab 展开列宽参与缓存键。
    tab_size: u8,
    /// 自动连字符断词开关参与缓存键。
    auto_hyphens: bool,
    /// 通用 OpenType 特性字符串参与缓存键。
    font_features: Option<String>,
    /// 可变字体轴设置字符串参与缓存键。
    font_variations: Option<String>,
    /// 书写方向参与缓存键（横排 / 竖排）。
    writing_mode: u8,
    /// 竖排纵中横策略参与缓存键。
    combine_upright: u8,
    wrap: Option<u32>,
}

/// Application-local font database, shaping context and bounded paragraph cache.
pub struct TextSystem {
    fonts: FontContext,
    context: LayoutContext<Option<Rgba>>,
    short_shapes: LruCache<ShapeKey, Arc<ShapedText>>,
    long_shapes: LruCache<ShapeKey, Arc<ShapedText>>,
    viewport_shapes: HashMap<u64, LruCache<ShapeKey, Arc<ShapedText>>>,
    font_aliases: HashMap<String, String>,
    lookup: ShapeKey,
    stats: TextCacheStats,
    atlas: Atlas,
    subpixel_x: bool,
}

impl Default for TextSystem {
    fn default() -> Self {
        Self::new()
    }
}

impl TextSystem {
    /// Discovers system font families and fallback faces.
    #[must_use]
    pub fn new() -> Self {
        Self::from_fonts(FontContext::new())
    }

    /// Starts without system faces, for packaged fonts and reproducible rendering.
    #[must_use]
    pub fn without_system_fonts() -> Self {
        Self::from_fonts(FontContext {
            collection: Collection::new(CollectionOptions {
                system_fonts: false,
                ..Default::default()
            }),
            source_cache: Default::default(),
        })
    }

    fn from_fonts(fonts: FontContext) -> Self {
        Self {
            fonts,
            context: LayoutContext::new(),
            short_shapes: LruCache::new(SHORT_SHAPE_CAPACITY),
            long_shapes: LruCache::new(LONG_SHAPE_CAPACITY),
            viewport_shapes: HashMap::new(),
            font_aliases: HashMap::new(),
            lookup: ShapeKey::default(),
            stats: TextCacheStats::default(),
            atlas: Atlas::new(),
            subpixel_x: false,
        }
    }

    /// Enables or disables 4-phase horizontal quarter-pixel glyph positioning (`0 / 0.25 / 0.5 / 0.75 px`).
    pub fn set_subpixel_x(&mut self, enabled: bool) {
        self.subpixel_x = enabled;
    }

    /// Returns whether 4-phase horizontal subpixel glyph positioning is enabled.
    #[must_use]
    pub const fn subpixel_x(&self) -> bool {
        self.subpixel_x
    }

    /// Registers trusted, application-supplied OpenType or TrueType bytes and invalidates cached font selection.
    /// # Errors
    /// Returns an error if the data is oversized or has no recognized font faces.
    pub fn register_font(&mut self, bytes: Vec<u8>) -> Result<(), TextError> {
        let len = bytes.len();
        if len > MAX_FONT_BYTES
            || self
                .fonts
                .collection
                .register_fonts(Blob::from(bytes), None)
                .is_empty()
        {
            return Err(TextError::FontData(len));
        }
        self.short_shapes.clear();
        self.long_shapes.clear();
        self.viewport_shapes.clear();
        Ok(())
    }

    /// Registers in-memory OpenType/TrueType font bytes and binds a lookup `alias` to the
    /// registered family name so callers can reference fonts by portable logical aliases.
    /// # Errors
    /// Returns an error if the font payload is invalid or `alias` is empty.
    pub fn register_font_with_alias(
        &mut self,
        bytes: Vec<u8>,
        alias: impl Into<String>,
    ) -> Result<String, TextError> {
        let alias = alias.into();
        if alias.trim().is_empty() || alias.len() > MAX_FAMILY_BYTES {
            return Err(TextError::FamilyLength(alias.len()));
        }
        let len = bytes.len();
        if len > MAX_FONT_BYTES {
            return Err(TextError::FontData(len));
        }
        let registered = self
            .fonts
            .collection
            .register_fonts(Blob::from(bytes), None);
        if registered.is_empty() {
            return Err(TextError::FontData(len));
        }
        let family_id = registered[0].0;
        let canonical = self
            .fonts
            .collection
            .family_name(family_id)
            .map(str::to_owned)
            .unwrap_or_else(|| alias.clone());
        self.font_aliases.insert(alias, canonical.clone());
        self.short_shapes.clear();
        self.long_shapes.clear();
        self.viewport_shapes.clear();
        Ok(canonical)
    }

    /// Resolves a logical font alias registered via [`Self::register_font_with_alias`].
    #[must_use]
    pub fn resolve_font_alias(&self, alias: &str) -> Option<&str> {
        self.font_aliases.get(alias).map(String::as_str)
    }

    /// Drains incremental glyph atlas dirty rectangles generated since the last call.
    #[must_use]
    pub fn take_atlas_dirty_rects(&mut self) -> Vec<AtlasDirtyRect> {
        self.atlas.take_dirty_rects()
    }

    /// Drains glyph atlas dirty rectangles together with the page bitmap they belong to.
    ///
    /// 调用方对每一项调用 `GpuSurface::upload_atlas_dirty_rects(bitmap, &[region])`
    /// 即可只上传变化区域，而不是整页纹理。
    #[must_use]
    pub fn take_atlas_dirty_regions(&mut self) -> Vec<(apex::scene::Bitmap, AtlasDirtyRect)> {
        self.atlas.take_dirty_rects_with_pages()
    }

    /// Shapes `text` using a viewport-partitioned LRU cache so alternating multi-window viewports
    /// never evict each other's cached paragraphs.
    /// # Errors
    /// Returns an error if text, style, or wrap width is outside the supported range.
    pub fn shape_for_viewport(
        &mut self,
        viewport_id: u64,
        text: &str,
        style: TextStyle<'_>,
        wrap: Option<f32>,
    ) -> Result<Arc<ShapedText>, TextError> {
        let requested_family = style.family.unwrap_or("sans-serif");
        let family = self
            .font_aliases
            .get(requested_family)
            .map_or(requested_family, String::as_str);
        if text.len() > MAX_TEXT_BYTES {
            return Err(TextError::TextLength(text.len()));
        }
        if family.len() > MAX_FAMILY_BYTES {
            return Err(TextError::FamilyLength(family.len()));
        }
        if !(0.5..=128.0).contains(&style.size) {
            return Err(TextError::FontSize(style.size));
        }
        if !(1..=1000).contains(&style.weight) {
            return Err(TextError::FontWeight(style.weight));
        }
        if let Some(width) = wrap
            && (!width.is_finite() || width < 0.0)
        {
            return Err(TextError::WrapWidth(width));
        }
        let line_height = style.line_height.to_parley(style.size)?;
        self.lookup.text.clear();
        self.lookup.text.push_str(text);
        self.lookup.foregrounds.clear();
        self.lookup.family.clear();
        self.lookup.family.push_str(family);
        self.lookup.size = style.size.to_bits();
        self.lookup.weight = style.weight;
        self.lookup.tabular_numbers = style.tabular_numbers;
        self.lookup.italic = style.italic;
        self.lookup.line_height = style.line_height;
        self.lookup.centered_lines = style.centered_lines;
        self.lookup.quantized_layout = style.quantized_layout;
        self.lookup.letter_spacing = style.letter_spacing.to_bits();
        self.lookup.alignment = style.alignment.map(|alignment| alignment as u8);
        self.lookup.max_rows = style.max_rows;
        self.lookup.punctuation_squeeze = style.punctuation_squeeze as u8;
        // 注意：任何影响整形结果的 TextStyle 字段都必须写进 ShapeKey，否则不同参数
        // 会命中同一条缓存（本轮已连续三次踩到：letter_spacing/alignment/max_rows，
        // 以及现在的 first_letter/first_line）。
        self.lookup.first_letter = style
            .first_letter
            .map(|first| (first.size_scale.to_bits(), first.weight.unwrap_or(0)));
        self.lookup.first_line_scale = style.first_line_scale.map(f32::to_bits);
        self.lookup.tab_size = style.tab_size;
        self.lookup.auto_hyphens = style.auto_hyphens;
        self.lookup.font_features = style.font_features.map(str::to_owned);
        self.lookup.font_variations = style.font_variations.map(str::to_owned);
        self.lookup.wrap = wrap.map(|width| (width + 0.0).to_bits());

        let partition = self
            .viewport_shapes
            .entry(viewport_id)
            .or_insert_with(|| LruCache::new(LONG_SHAPE_CAPACITY));
        if let Some(shaped) = partition.get(&self.lookup) {
            self.stats.shape_hits += 1;
            return Ok(Arc::clone(shaped));
        }
        // #92 高级排版预处理：Tab 展开与自动软连字符插入。
        let preprocessed: std::borrow::Cow<'_, str> = if style.tab_size > 0 || style.auto_hyphens {
            let mut owned = if style.tab_size > 0 {
                crate::text::expand_tabs(text, usize::from(style.tab_size))
                    .expanded()
                    .to_owned()
            } else {
                text.to_owned()
            };
            if style.auto_hyphens {
                owned = insert_soft_hyphens(&owned);
            }
            std::borrow::Cow::Owned(owned)
        } else {
            std::borrow::Cow::Borrowed(text)
        };
        let shaped_input = preprocessed.as_ref();
        let mut builder =
            self.context
                .ranged_builder(&mut self.fonts, shaped_input, 1.0, style.quantized_layout);
        builder.push_default(FontFamily::from(family));
        builder.push_default(StyleProperty::FontSize(style.size));
        builder.push_default(StyleProperty::FontWeight(FontWeight::new(f32::from(
            style.weight,
        ))));
        if style.italic {
            builder.push_default(StyleProperty::FontStyle(FontStyle::Italic));
        }
        if let Some(features) = style.font_features {
            if style.tabular_numbers && !features.contains("tnum") {
                let combined = format!("{features}, 'tnum' 1");
                builder.push_default(StyleProperty::FontFeatures(FontFeatures::from(
                    combined.as_str(),
                )));
            } else {
                builder.push_default(StyleProperty::FontFeatures(FontFeatures::from(features)));
            }
        } else if style.tabular_numbers {
            builder.push_default(StyleProperty::FontFeatures(FontFeatures::from("'tnum' 1")));
        }
        if let Some(height) = line_height {
            builder.push_default(StyleProperty::LineHeight(height));
        }
        if style.letter_spacing != 0.0 {
            builder.push_default(StyleProperty::LetterSpacing(style.letter_spacing));
        }
        if let Some(vars) = style.font_variations {
            builder.push_default(StyleProperty::FontVariations(FontVariations::from(vars)));
        }
        let mut layout = builder.build(shaped_input);
        apply_alignment(&mut layout, style.alignment, style.centered_lines);
        layout.break_all_lines(wrap);
        let shaped = Arc::new(ShapedText {
            cache_id: next_shape_id(),
            layout,
            max_rows: style.max_rows,
            punctuation_squeeze: style.punctuation_squeeze,
            writing_mode: style.writing_mode,
            combine_upright: style.combine_upright,
        });
        partition.put(self.lookup.clone(), Arc::clone(&shaped));
        self.stats.shape_misses += 1;
        Ok(shaped)
    }

    /// Returns the list of font family names currently registered in this text system.
    #[must_use]
    pub fn family_names(&mut self) -> Vec<String> {
        self.fonts
            .collection
            .family_names()
            .map(str::to_owned)
            .collect()
    }

    /// Returns the cumulative cache counters.
    #[must_use]
    pub const fn stats(&self) -> TextCacheStats {
        self.stats
    }

    /// Converts a shaped paragraph to painter-ordered glyph quads at the display DPI.
    /// `origin` is the paragraph's top-left in logical pixels. Color and origin do not
    /// affect glyph identity; preserve the resulting quads until one of those inputs changes.
    /// # Errors
    /// Returns an error if the origin, scale, or required atlas resources exceed supported limits.
    pub fn paint(
        &mut self,
        text: &ShapedText,
        origin: Point,
        scale: f64,
        color: Rgba,
    ) -> Result<Vec<ImageQuad>, TextError> {
        self.atlas
            .paint(text, origin, scale, color, self.subpixel_x, &mut self.stats)
    }

    /// 与 [`Self::paint`] 相同，但把字形图元写入 `out`（先清空），供高频绘制路径复用缓冲区。
    pub(crate) fn paint_into(
        &mut self,
        text: &ShapedText,
        origin: Point,
        scale: f64,
        color: Rgba,
        out: &mut Vec<ImageQuad>,
    ) -> Result<(), TextError> {
        self.atlas.paint_into(
            text,
            origin,
            scale,
            color,
            self.subpixel_x,
            &mut self.stats,
            out,
        )
    }

    /// Shapes and wraps a UTF-8 paragraph in logical pixels. `None` disables soft wrapping.
    /// # Errors
    /// Returns an error if text, style, or wrap width is outside the supported range.
    pub fn shape(
        &mut self,
        text: &str,
        style: TextStyle<'_>,
        wrap: Option<f32>,
    ) -> Result<Arc<ShapedText>, TextError> {
        self.shape_impl(text, style, wrap, &[], true)
    }

    /// Shapes an entire paragraph with foreground overrides in sorted, non-overlapping UTF-8
    /// byte ranges. Unspecified text uses the color supplied to [`Self::paint`].
    ///
    /// # Errors
    /// Returns the same errors as [`Self::shape`] or an invalid foreground span error.
    pub fn shape_with_foregrounds(
        &mut self,
        text: &str,
        style: TextStyle<'_>,
        wrap: Option<f32>,
        foregrounds: &[(Range<usize>, Rgba)],
    ) -> Result<Arc<ShapedText>, TextError> {
        // Dense annotations may still be shaped, but don't enlarge the retained layout cache.
        self.shape_impl(text, style, wrap, foregrounds, foregrounds.len() <= 128)
    }

    /// Shapes without keeping the supplied text in the layout cache.
    /// # Errors
    /// Returns the same errors as [`Self::shape`].
    pub fn shape_uncached(
        &mut self,
        text: &str,
        style: TextStyle<'_>,
        wrap: Option<f32>,
    ) -> Result<Arc<ShapedText>, TextError> {
        self.shape_impl(text, style, wrap, &[], false)
    }

    fn shape_impl(
        &mut self,
        text: &str,
        style: TextStyle<'_>,
        wrap: Option<f32>,
        foregrounds: &[(Range<usize>, Rgba)],
        cache: bool,
    ) -> Result<Arc<ShapedText>, TextError> {
        let requested_family = style.family.unwrap_or("sans-serif");
        let family = self
            .font_aliases
            .get(requested_family)
            .map_or(requested_family, String::as_str);
        if text.len() > MAX_TEXT_BYTES {
            return Err(TextError::TextLength(text.len()));
        }
        if family.len() > MAX_FAMILY_BYTES {
            return Err(TextError::FamilyLength(family.len()));
        }
        if !(0.5..=128.0).contains(&style.size) {
            return Err(TextError::FontSize(style.size));
        }
        if !(1..=1000).contains(&style.weight) {
            return Err(TextError::FontWeight(style.weight));
        }
        if let Some(width) = wrap
            && (!width.is_finite() || width < 0.0)
        {
            return Err(TextError::WrapWidth(width));
        }
        let line_height = style.line_height.to_parley(style.size)?;
        let mut previous_end = 0;
        for (range, _) in foregrounds {
            if range.start < previous_end || range.is_empty() || text.get(range.clone()).is_none() {
                return Err(TextError::ForegroundSpan(range.clone()));
            }
            previous_end = range.end;
        }
        let shapes = if text.len() <= SHORT_TEXT_BYTES {
            &mut self.short_shapes
        } else {
            &mut self.long_shapes
        };
        if cache {
            self.lookup.text.clear();
            self.lookup.text.push_str(text);
            self.lookup.foregrounds.clear();
            self.lookup.foregrounds.extend_from_slice(foregrounds);
            self.lookup.family.clear();
            self.lookup.family.push_str(family);
            self.lookup.size = style.size.to_bits();
            self.lookup.weight = style.weight;
            self.lookup.tabular_numbers = style.tabular_numbers;
            self.lookup.italic = style.italic;
            self.lookup.line_height = style.line_height;
            self.lookup.centered_lines = style.centered_lines;
            self.lookup.quantized_layout = style.quantized_layout;
            // 字距、对齐与行数上限都会改变整形结果，必须进缓存键。
            self.lookup.letter_spacing = style.letter_spacing.to_bits();
            self.lookup.alignment = style.alignment.map(|alignment| alignment as u8);
            self.lookup.max_rows = style.max_rows;
            self.lookup.punctuation_squeeze = style.punctuation_squeeze as u8;
            self.lookup.first_letter = style
                .first_letter
                .map(|first| (first.size_scale.to_bits(), first.weight.unwrap_or(0)));
            self.lookup.first_line_scale = style.first_line_scale.map(f32::to_bits);
            self.lookup.tab_size = style.tab_size;
            self.lookup.auto_hyphens = style.auto_hyphens;
            self.lookup.font_features = style.font_features.map(str::to_owned);
            self.lookup.font_variations = style.font_variations.map(str::to_owned);
            self.lookup.writing_mode = style.writing_mode as u8;
            self.lookup.combine_upright = match style.combine_upright {
                crate::text::TextCombineUpright::None => 0,
                crate::text::TextCombineUpright::All => 1,
                crate::text::TextCombineUpright::Digits(n) => 2u8.saturating_add(n),
            };
            self.lookup.wrap = wrap.map(|width| (width + 0.0).to_bits());
            if let Some(shaped) = shapes.get(&self.lookup) {
                self.stats.shape_hits += 1;
                return Ok(Arc::clone(shaped));
            }
        }
        // 标准整形主路径同步应用 Tab 展开与自动软连字符（带显式字节区间着色的富文本保留原字节索引以免错位）。
        let preprocessed: std::borrow::Cow<'_, str> =
            if foregrounds.is_empty() && (style.tab_size > 0 || style.auto_hyphens) {
                let mut owned = if style.tab_size > 0 {
                    crate::text::expand_tabs(text, usize::from(style.tab_size))
                        .expanded()
                        .to_owned()
                } else {
                    text.to_owned()
                };
                if style.auto_hyphens {
                    owned = insert_soft_hyphens(&owned);
                }
                std::borrow::Cow::Owned(owned)
            } else {
                std::borrow::Cow::Borrowed(text)
            };
        let shaped_input = preprocessed.as_ref();
        let mut builder =
            self.context
                .ranged_builder(&mut self.fonts, shaped_input, 1.0, style.quantized_layout);
        builder.push_default(FontFamily::from(family));
        builder.push_default(StyleProperty::FontSize(style.size));
        builder.push_default(StyleProperty::FontWeight(FontWeight::new(f32::from(
            style.weight,
        ))));
        if style.italic {
            builder.push_default(StyleProperty::FontStyle(FontStyle::Italic));
        }
        if let Some(features) = style.font_features {
            if style.tabular_numbers && !features.contains("tnum") {
                let combined = format!("{features}, 'tnum' 1");
                builder.push_default(StyleProperty::FontFeatures(FontFeatures::from(
                    combined.as_str(),
                )));
            } else {
                builder.push_default(StyleProperty::FontFeatures(FontFeatures::from(features)));
            }
        } else if style.tabular_numbers {
            builder.push_default(StyleProperty::FontFeatures(FontFeatures::from("'tnum' 1")));
        }
        if let Some(vars) = style.font_variations {
            builder.push_default(StyleProperty::FontVariations(FontVariations::from(vars)));
        }
        if let Some(height) = line_height {
            builder.push_default(StyleProperty::LineHeight(height));
        }
        if style.letter_spacing != 0.0 {
            builder.push_default(StyleProperty::LetterSpacing(style.letter_spacing));
        }
        for (range, color) in foregrounds {
            builder.push(StyleProperty::Brush(Some(*color)), range.clone());
        }
        // `::first-letter`：只覆盖首个字素簇的字号/字重。字素簇边界用
        // `unicode_segmentation` 求，避免把组合字符或代理对切开。
        if let Some(first) = style.first_letter
            && let Some(end) = first_grapheme_end(shaped_input)
        {
            let scale = if first.size_scale.is_finite() && first.size_scale > 0.0 {
                first.size_scale.clamp(0.5, 8.0)
            } else {
                1.0
            };
            if (scale - 1.0).abs() > f32::EPSILON {
                let size = (style.size * scale).clamp(0.5, 128.0);
                builder.push(StyleProperty::FontSize(size), 0..end);
            }
            if let Some(weight) = first.weight {
                builder.push(
                    StyleProperty::FontWeight(FontWeight::new(f32::from(weight.clamp(1, 1000)))),
                    0..end,
                );
            }
        }
        let mut layout = builder.build(shaped_input);
        apply_alignment(&mut layout, style.alignment, style.centered_lines);
        layout.break_all_lines(wrap);
        // `::first-line`：行边界只有断行后才知道，因此需要两遍——先断一次求出首行
        // 的字节范围，再带着范围样式重建。只有显式请求时才付这个代价。
        let layout = if let Some(scale) = style.first_line_scale
            && scale.is_finite()
            && (scale - 1.0).abs() > f32::EPSILON
        {
            // 先取出范围再消费 layout，避免同时借用与移动。
            let first_line = layout.lines().next().map(|line| line.text_range());
            match first_line {
                Some(range) if !range.is_empty() => {
                    let mut builder = self.context.ranged_builder(
                        &mut self.fonts,
                        shaped_input,
                        1.0,
                        style.quantized_layout,
                    );
                    builder.push_default(FontFamily::from(family));
                    let size = (style.size * scale.clamp(0.5, 8.0)).clamp(0.5, 128.0);
                    builder.push(StyleProperty::FontSize(size), range.clone());
                    let mut second = builder.build(shaped_input);
                    apply_alignment(&mut second, style.alignment, style.centered_lines);
                    second.break_all_lines(wrap);
                    second
                }
                _ => layout,
            }
        } else {
            layout
        };
        let shaped = Arc::new(ShapedText {
            cache_id: next_shape_id(),
            layout,
            max_rows: style.max_rows,
            punctuation_squeeze: style.punctuation_squeeze,
            writing_mode: style.writing_mode,
            combine_upright: style.combine_upright,
        });
        if cache {
            shapes.put(self.lookup.clone(), Arc::clone(&shaped));
        }
        self.stats.shape_misses += 1;
        Ok(shaped)
    }
}
