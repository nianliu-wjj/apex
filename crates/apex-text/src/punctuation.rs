//! CJK 标点挤压（CPUI `punctuation_squeeze` 对标）。
//!
//! 中文/日文排版里，逗号、句号等标点在设计上带有一侧或两侧的空白（"半角"字面宽度
//! 只占字形一部分）。连续出现时若不做处理，会形成明显的空洞。CSS 的
//! `text-spacing-trim` / InDesign 的「标点挤压」就是把这类空白压缩到一半或全部。
//!
//! 本模块提供两种能力：
//!
//! 1. [`PunctuationSqueeze`]：描述挤压强度（None / Half / Full）；
//! 2. [`squeeze_advances`]：给定一行文本与逐字宽度，返回**修正后的逐字前进宽度**。
//!
//! 这是纯测量层的调整：调用方把结果用于行内定位，字形本身不变。之所以不在这里
//! 直接改 `ShapedText`，是因为整形由 parley 负责，而 parley 没有暴露逐字形前进量的
//! 可变入口；在布局层应用是唯一不需要 fork 上游的做法。

/// 挤压强度。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum PunctuationSqueeze {
    /// 不挤压。
    #[default]
    None,
    /// 把标点一侧的空白压到一半（CSS `text-spacing-trim: space-first` 的近似）。
    Half,
    /// 完全去掉标点一侧的空白（CSS `text-spacing-trim: trim-start` 的近似）。
    Full,
}

/// 标点类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PunctuationKind {
    /// 行首禁则标点（`，。、；：！？` 等全角标点），其左侧空白可压。
    OpeningSide,
    /// 行尾禁则标点（`「『（【` 等开括号），其右侧空白可压。
    ClosingSide,
    /// 两侧都可压的连接标点（`—` `…` 等）。
    BothSides,
    /// 非标点。
    None,
}

/// 判断字符的标点类别。
///
/// 只覆盖 CJK 常用的全角标点。ASCII 标点（`,` `.`）本身没有内建空白，不参与挤压。
fn classify(c: char) -> PunctuationKind {
    match c {
        // 中文句读与结束标点：这些字形左侧带空白，行内连续出现时向前压。
        '，' | '。' | '、' | '；' | '：' | '！' | '？' | '）' | '】' | '》' | '」' | '』'
        | '〉' | '〕' | '］' | '｝' => PunctuationKind::OpeningSide,
        // 开括号与引用：右侧带空白。
        '（' | '【' | '《' | '「' | '『' | '〈' | '〔' | '［' | '｛' => {
            PunctuationKind::ClosingSide
        }
        // 连接与省略：两侧都带空白。
        '—' | '…' | '–' | '　' => PunctuationKind::BothSides,
        _ => PunctuationKind::None,
    }
}

/// 对一行文本的逐字前进宽度应用标点挤压。
///
/// `chars` 与 `advances` 必须一一对应（同一个字符序列）。返回修正后的宽度序列，
/// 长度与输入相同。越界或非有限输入会被原样保留，不做猜测。
///
/// 规则（与 Adobe/JLReq 的简化版一致）：
///
/// - 相邻两个「行首禁则」标点（如 `，。`）：前一个标点压缩一半或全部；
/// - 「开括号 + 行首禁则标点」（如 `「，`）：压缩标点侧；
/// - 孤立标点不压缩——避免只有一个逗号时字面变窄，破坏与西文混排的对齐。
#[must_use]
pub fn squeeze_advances(
    chars: &[char],
    advances: &[f32],
    strength: PunctuationSqueeze,
) -> Vec<f32> {
    let mut out = advances.to_vec();
    if chars.len() != advances.len() || strength == PunctuationSqueeze::None {
        return out;
    }
    // 压缩比例：Half 保留 50%，Full 保留 0%（即完全吃掉那一侧的空白）。
    let keep = match strength {
        PunctuationSqueeze::None => 1.0,
        PunctuationSqueeze::Half => 0.5,
        PunctuationSqueeze::Full => 0.0,
    };
    for index in 1..chars.len() {
        let previous = classify(chars[index - 1]);
        let current = classify(chars[index]);
        // 只有「前一个是标点」或「当前是标点」的相邻对才可能挤压。
        let squeezable = matches!(
            (previous, current),
            (PunctuationKind::OpeningSide, PunctuationKind::OpeningSide)
                | (PunctuationKind::OpeningSide, PunctuationKind::BothSides)
                | (PunctuationKind::ClosingSide, PunctuationKind::OpeningSide)
        );
        if !squeezable {
            continue;
        }
        let width = out[index - 1];
        if !width.is_finite() || width <= 0.0 {
            continue;
        }
        out[index - 1] = width * keep;
    }
    out
}

/// 便捷版本：按字符逐个测量后挤压，返回行内累计位置。
///
/// `measure` 给出每个字符的自然前进宽度；返回值是每个字符**起点**相对于行首的
/// 偏移，长度 = 字符数。调用方用它来放置字形。
#[must_use]
pub fn squeeze_positions(
    chars: &[char],
    mut measure: impl FnMut(char) -> f32,
    strength: PunctuationSqueeze,
) -> Vec<f32> {
    let natural: Vec<f32> = chars
        .iter()
        .map(|&c| {
            let width = measure(c);
            if width.is_finite() && width >= 0.0 {
                width
            } else {
                0.0
            }
        })
        .collect();
    let squeezed = squeeze_advances(chars, &natural, strength);
    let mut positions = Vec::with_capacity(squeezed.len());
    let mut cursor = 0.0_f32;
    for width in squeezed {
        positions.push(cursor);
        cursor += width;
    }
    positions
}

#[cfg(test)]
mod tests {
    use super::*;

    fn widths(text: &str) -> (Vec<char>, Vec<f32>) {
        let chars: Vec<char> = text.chars().collect();
        let advances = vec![10.0; chars.len()];
        (chars, advances)
    }

    #[test]
    fn none_leaves_advances_untouched() {
        let (chars, advances) = widths("好，好");
        let out = squeeze_advances(&chars, &advances, PunctuationSqueeze::None);
        assert_eq!(out, advances);
    }

    #[test]
    fn consecutive_commas_are_compressed_half() {
        let (chars, advances) = widths("甲，。乙");
        let out = squeeze_advances(&chars, &advances, PunctuationSqueeze::Half);
        // 「，」在「。」前，压缩到 5。
        assert_eq!(out[1], 5.0);
        // 「。」前是「，」但它自己后面没有标点，保持不变。
        assert_eq!(out[2], 10.0);
        // 非标点不受影响。
        assert_eq!(out[0], 10.0);
        assert_eq!(out[3], 10.0);
    }

    #[test]
    fn full_strength_removes_the_side_entirely() {
        let (chars, advances) = widths("甲，。乙");
        let out = squeeze_advances(&chars, &advances, PunctuationSqueeze::Full);
        assert_eq!(out[1], 0.0);
    }

    #[test]
    fn opening_bracket_followed_by_comma_compresses_the_bracket() {
        let (chars, advances) = widths("「，甲");
        let out = squeeze_advances(&chars, &advances, PunctuationSqueeze::Half);
        // 开括号「的右侧空白被压。
        assert_eq!(out[0], 5.0);
    }

    #[test]
    fn isolated_punctuation_is_not_compressed() {
        let (chars, advances) = widths("甲，乙");
        let out = squeeze_advances(&chars, &advances, PunctuationSqueeze::Half);
        assert_eq!(out, advances, "a lone comma must keep its natural width");
    }

    #[test]
    fn mismatched_lengths_are_returned_unchanged() {
        let chars = vec!['甲', '，'];
        let advances = vec![10.0];
        let out = squeeze_advances(&chars, &advances, PunctuationSqueeze::Half);
        assert_eq!(out, advances);
    }

    #[test]
    fn positions_accumulate_squeezed_advances() {
        let chars: Vec<char> = "甲，。乙".chars().collect();
        let positions = squeeze_positions(&chars, |_| 10.0, PunctuationSqueeze::Half);
        assert_eq!(positions.len(), 4);
        assert_eq!(positions[0], 0.0);
        assert_eq!(positions[1], 10.0);
        // 经过压缩的逗号后，句号起点提前。
        assert_eq!(positions[2], 15.0);
        assert_eq!(positions[3], 25.0);
    }
}
