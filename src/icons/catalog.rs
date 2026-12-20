//! Icon lookup, category filtering, ASCII case-insensitive search, and SVG export.

use alloc::format;
use alloc::string::String;

use crate::icons::data::{ICONS, IconData};

/// Number of bundled icons (>= 297 real geometries).
pub const COUNT: usize = ICONS.len();

/// 按名字查找图标（kebab-case，区分大小写）。
///
/// 名表**不是**严格字典序（生成器按主题分批追加），因此这里用线性扫描。
/// 图标数固定为 360，单次查找的最坏代价可以忽略；若将来需要频繁查找，
/// 应先加一个编译期生成的有序索引，而不是在这里假定输入有序。
#[must_use]
pub fn get(name: &str) -> Option<&'static IconData> {
    ICONS.iter().find(|icon| icon.name() == name)
}

/// 某分类下的全部图标。
pub fn in_category(category: &'static str) -> impl Iterator<Item = &'static IconData> {
    ICONS.iter().filter(move |icon| icon.category() == category)
}

/// 按关键字子串搜索（ASCII 大小写不敏感，匹配 `keywords` 与 `name`）。
///
/// `no_std` 环境下不分配：查询与候选都按字节窗口比较，空查询返回全部图标。
pub fn search(query: &str) -> impl Iterator<Item = &'static IconData> + use<'_> {
    ICONS.iter().filter(move |icon| {
        contains_ignore_case(icon.name(), query) || contains_ignore_case(icon.keywords(), query)
    })
}

/// ASCII 大小写不敏感子串匹配；非 ASCII 按字节比较，不谎报 Unicode 折叠。
fn contains_ignore_case(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    haystack
        .as_bytes()
        .windows(needle.len())
        .any(|window| window.eq_ignore_ascii_case(needle.as_bytes()))
}

/// 渲染为一段完整的 `<svg>` 字符串。
///
/// 生成的 SVG 是 **描边图标**：`fill="none"`、`stroke="currentColor"`、
/// `stroke-width` 默认 2、`stroke-linecap="round"`、`stroke-linejoin="round"`、
/// 24×24 viewBox。`currentColor` 让颜色由外部 CSS/绘制层决定。
#[must_use]
pub fn to_svg(name: &str) -> Option<String> {
    let icon = get(name)?;
    Some(render_svg(icon.path(), 2.0))
}

/// 用自定义描边宽度渲染 `<svg>`。
#[must_use]
pub fn to_svg_with_stroke(name: &str, stroke_width: f32) -> Option<String> {
    let icon = get(name)?;
    Some(render_svg(icon.path(), stroke_width))
}

fn render_svg(path: &str, stroke_width: f32) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"24\" height=\"24\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"{stroke_width}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"{path}\"/></svg>"
    )
}

/// 收集全部去重分类名到 `out`，返回写入的数量。
///
/// `no_std` 下不分配：调用方提供缓冲区。分类数远小于图标数，16 个槽位足够；
/// 缓冲区不足时只写入能容纳的部分，返回值仍是实际写入数。
pub fn collect_categories(out: &mut [&'static str]) -> usize {
    let mut count = 0usize;
    'outer: for icon in ICONS {
        for slot in &out[..count] {
            if *slot == icon.category() {
                continue 'outer;
            }
        }
        if count >= out.len() {
            break;
        }
        out[count] = icon.category();
        count += 1;
    }
    // 插入排序：分类数很小，避免引入复杂逻辑。
    for i in 1..count {
        let mut j = i;
        while j > 0 && out[j - 1] > out[j] {
            out.swap(j - 1, j);
            j -= 1;
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundle_contains_at_least_297_real_geometries_with_metadata() {
        const { assert!(COUNT >= 297) };
        for icon in ICONS {
            assert!(!icon.name().is_empty());
            assert!(!icon.path().is_empty());
            assert!(!icon.category().is_empty());
        }
        assert!(ICONS.iter().any(|icon| icon.name() == "airplay"));
        assert!(ICONS.iter().any(|icon| icon.name() == "armchair"));
    }

    #[test]
    fn lookup_finds_every_icon() {
        for icon in ICONS {
            assert!(get(icon.name()).is_some(), "missing {}", icon.name());
            let found = match get(icon.name()) {
                Some(found) => found,
                None => continue,
            };
            assert_eq!(found.path(), icon.path());
        }
        assert!(get("definitely-not-an-icon").is_none());
    }

    #[test]
    fn categories_are_sorted_and_unique() {
        let mut buffer = [""; 16];
        let count = collect_categories(&mut buffer);
        assert!(count > 0);
        let all = &buffer[..count];
        for pair in all.windows(2) {
            assert!(pair[0] < pair[1], "categories not sorted: {pair:?}");
        }
        for category in all {
            assert!(
                in_category(category).count() > 0,
                "empty category {category}"
            );
        }
        // 缓冲区不足时只写能容纳的部分，不越界。
        let mut small = [""; 2];
        assert_eq!(collect_categories(&mut small), 2);
    }

    #[test]
    fn search_matches_name_and_keywords_case_insensitively() {
        assert!(search("AIRPLAY").any(|icon| icon.name() == "airplay"));
        // 关键字命中。
        assert!(search("checkmark").count() > 0);
        assert!(search("").count() == COUNT);
    }

    #[test]
    fn svg_export_is_well_formed() -> Result<(), &'static str> {
        let svg = to_svg("airplay").ok_or("airplay missing")?;
        assert!(svg.starts_with("<svg "));
        assert!(svg.ends_with("</svg>"));
        assert!(svg.contains("viewBox=\"0 0 24 24\""));
        assert!(svg.contains("stroke=\"currentColor\""));
        assert!(svg.contains("stroke-width=\"2\""));
        assert!(svg.contains("<path d=\""));
        // 未知图标返回 None 而不是空 SVG。
        assert!(to_svg("nope").is_none());

        let thin = to_svg_with_stroke("airplay", 1.25).ok_or("airplay missing")?;
        assert!(thin.contains("stroke-width=\"1.25\""));
        Ok(())
    }
}
