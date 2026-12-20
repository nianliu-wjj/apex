//! 字体图标目录（#97，对齐 Fluent-Qt `IconCatalog`/`FontIcon` 与 MyGo `sfsymbols`）。
//!
//! 在既有矢量 SVG `apex_icons::get(name)` 之外支持「字体 + codepoint / ligature」图标解析，
//! 强制要求携带字体许可元数据（关联 #71），并在字体缺字时自动回退到矢量图标路径。

use alloc::string::String;
use alloc::vec::Vec;

/// 字体图标许可与来源元数据（强制字段，防止未审计字体入仓）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IconFontLicense {
    spdx: &'static str,
    source_url: &'static str,
}

impl IconFontLicense {
    /// 构造字体许可元数据。
    #[must_use]
    pub const fn new(spdx: &'static str, source_url: &'static str) -> Self {
        Self { spdx, source_url }
    }

    /// SPDX 许可证标识（例如 `"MIT"` / `"OFL-1.1"` / `"ISC"`）。
    #[must_use]
    pub const fn spdx(&self) -> &'static str {
        self.spdx
    }

    /// 上游来源地址。
    #[must_use]
    pub const fn source_url(&self) -> &'static str {
        self.source_url
    }
}

/// 单个字体图标家族描述符（同时支持 Unicode codepoint 与 ligature 文本）。
#[derive(Debug, Clone, Copy)]
pub struct IconFont {
    family: &'static str,
    license: IconFontLicense,
    glyphs: &'static [(&'static str, char)],
    ligatures: &'static [(&'static str, &'static str)],
}

impl IconFont {
    /// 构造字体图标家族。
    #[must_use]
    pub const fn new(
        family: &'static str,
        license: IconFontLicense,
        glyphs: &'static [(&'static str, char)],
        ligatures: &'static [(&'static str, &'static str)],
    ) -> Self {
        Self {
            family,
            license,
            glyphs,
            ligatures,
        }
    }

    /// 字体族名。
    #[must_use]
    pub const fn family(&self) -> &'static str {
        self.family
    }

    /// 字体许可元数据。
    #[must_use]
    pub const fn license(&self) -> IconFontLicense {
        self.license
    }

    /// 按图标名查找 Unicode codepoint。
    #[must_use]
    pub fn glyph_codepoint(&self, name: &str) -> Option<char> {
        self.glyphs
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, ch)| *ch)
    }

    /// 按图标名查找连字（ligature）名称。
    #[must_use]
    pub fn ligature(&self, name: &str) -> Option<&'static str> {
        self.ligatures
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, lig)| *lig)
    }
}

/// 图标解析结果：优先命中字体图标，缺字时回退矢量 SVG 图标。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolvedIcon {
    /// 字体 codepoint 字形。
    FontCodepoint {
        /// 字体族名。
        family: &'static str,
        /// Unicode 码位。
        codepoint: char,
    },
    /// 字体连字文本。
    FontLigature {
        /// 字体族名。
        family: &'static str,
        /// 连字文本。
        ligature: &'static str,
    },
    /// 自动回退到内置 Lucide 矢量图标 SVG。
    VectorSvg(String),
}

/// 统一图标目录（管理已注册字体图标家族 + 内置矢量回退 + 名称搜索）。
#[derive(Debug, Default)]
pub struct IconCatalog {
    fonts: Vec<IconFont>,
}

impl IconCatalog {
    /// 注册一个字体图标家族。
    pub fn register_font(&mut self, font: IconFont) {
        self.fonts.push(font);
    }

    /// 按名称解析图标（先查指定字体或已注册字体 codepoint/ligature，缺字回退内置矢量 SVG）。
    #[must_use]
    pub fn resolve(&self, preferred_family: Option<&str>, name: &str) -> Option<ResolvedIcon> {
        for font in &self.fonts {
            if let Some(req) = preferred_family
                && font.family != req
            {
                continue;
            }
            if let Some(cp) = font.glyph_codepoint(name) {
                return Some(ResolvedIcon::FontCodepoint {
                    family: font.family,
                    codepoint: cp,
                });
            }
            if let Some(lig) = font.ligature(name) {
                return Some(ResolvedIcon::FontLigature {
                    family: font.family,
                    ligature: lig,
                });
            }
        }
        crate::icons::to_svg(name).map(ResolvedIcon::VectorSvg)
    }

    /// 枚举已注册字体中的所有图标名称。
    #[must_use]
    pub fn list_font_icon_names(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        for font in &self.fonts {
            for (name, _) in font.glyphs {
                out.push(*name);
            }
            for (name, _) in font.ligatures {
                out.push(*name);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_catalog_resolves_codepoint_ligature_and_vector_fallback() {
        static GLYPHS: &[(&str, char)] = &[("spark", '\u{E001}')];
        static LIGATURES: &[(&str, &str)] = &[("home_alt", "home")];
        let mut cat = IconCatalog::default();
        cat.register_font(IconFont::new(
            "ApexSymbols",
            IconFontLicense::new("MIT", "https://apex.dev/symbols"),
            GLYPHS,
            LIGATURES,
        ));
        assert_eq!(
            cat.resolve(Some("ApexSymbols"), "spark"),
            Some(ResolvedIcon::FontCodepoint {
                family: "ApexSymbols",
                codepoint: '\u{E001}',
            })
        );
        assert_eq!(
            cat.resolve(None, "home_alt"),
            Some(ResolvedIcon::FontLigature {
                family: "ApexSymbols",
                ligature: "home",
            })
        );
        // 字体缺字时自动回退到内置 Lucide 矢量图标（例如 "airplay"）。
        assert!(matches!(
            cat.resolve(None, "airplay"),
            Some(ResolvedIcon::VectorSvg(_))
        ));
        assert_eq!(cat.list_font_icon_names().len(), 2);
    }
}
