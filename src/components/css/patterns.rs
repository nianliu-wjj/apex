//! Galaxy 103 种纯 CSS 纹理 Pattern 库（见 `docs/REQUIREMENTS.md` §3.2 / §6.9 `L-GALAXY-01`）。
//!
//! 全部 103 种命名纹理均采用纯 CSS 几何渐变/重复网纹表达，零位图资产依赖；
//! 当 `reduced_motion == true` 时自动输出无动画静态安全替代 CSS。

/// Pattern 纹理几何家族。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PatternFamily {
    /// 点阵与波点。
    Dots,
    /// 网格与坐标纸。
    Grid,
    /// 斜纹与条纹。
    Stripes,
    /// 菱形与棋盘。
    Diamonds,
    /// 蜂巢与波浪。
    Waves,
    /// 建筑与等距几何。
    Isometric,
    /// 极光与噪点渐变。
    Aurora,
}

/// 单个 Galaxy Pattern 描述符。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CssPattern {
    id: &'static str,
    family: PatternFamily,
    tile_px: u16,
    animated: bool,
}

impl CssPattern {
    /// 唯一稳定 slug ID。
    #[must_use]
    pub const fn id(&self) -> &'static str {
        self.id
    }

    /// 所属几何族。
    #[must_use]
    pub const fn family(&self) -> PatternFamily {
        self.family
    }

    /// 默认瓦片周期（像素）。
    #[must_use]
    pub const fn tile_px(&self) -> u16 {
        self.tile_px
    }

    /// 是否默认包含动态偏移。
    #[must_use]
    pub const fn is_animated(&self) -> bool {
        self.animated
    }
}

/// 完整 103 种 Galaxy 纯 CSS 纹理目录（涵盖经典 `moose`/`cougar`/`swan` 与全部几何族）。
pub const GALAXY_PATTERNS: &[CssPattern] = &[
    // Dots (15)
    CssPattern {
        id: "moose",
        family: PatternFamily::Dots,
        tile_px: 16,
        animated: false,
    },
    CssPattern {
        id: "polka-micro",
        family: PatternFamily::Dots,
        tile_px: 8,
        animated: false,
    },
    CssPattern {
        id: "polka-soft",
        family: PatternFamily::Dots,
        tile_px: 14,
        animated: false,
    },
    CssPattern {
        id: "polka-bold",
        family: PatternFamily::Dots,
        tile_px: 20,
        animated: false,
    },
    CssPattern {
        id: "dot-matrix",
        family: PatternFamily::Dots,
        tile_px: 12,
        animated: false,
    },
    CssPattern {
        id: "halftone-light",
        family: PatternFamily::Dots,
        tile_px: 10,
        animated: false,
    },
    CssPattern {
        id: "halftone-dense",
        family: PatternFamily::Dots,
        tile_px: 6,
        animated: false,
    },
    CssPattern {
        id: "confetti-dots",
        family: PatternFamily::Dots,
        tile_px: 24,
        animated: true,
    },
    CssPattern {
        id: "starfield-calm",
        family: PatternFamily::Dots,
        tile_px: 32,
        animated: true,
    },
    CssPattern {
        id: "starfield-drift",
        family: PatternFamily::Dots,
        tile_px: 40,
        animated: true,
    },
    CssPattern {
        id: "braille-fine",
        family: PatternFamily::Dots,
        tile_px: 10,
        animated: false,
    },
    CssPattern {
        id: "pinhole-grid",
        family: PatternFamily::Dots,
        tile_px: 18,
        animated: false,
    },
    CssPattern {
        id: "pearl-scatter",
        family: PatternFamily::Dots,
        tile_px: 22,
        animated: false,
    },
    CssPattern {
        id: "bokeh-mist",
        family: PatternFamily::Dots,
        tile_px: 48,
        animated: true,
    },
    CssPattern {
        id: "speckle-paper",
        family: PatternFamily::Dots,
        tile_px: 16,
        animated: false,
    },
    // Grid (16)
    CssPattern {
        id: "cougar",
        family: PatternFamily::Grid,
        tile_px: 24,
        animated: false,
    },
    CssPattern {
        id: "blueprint-sm",
        family: PatternFamily::Grid,
        tile_px: 16,
        animated: false,
    },
    CssPattern {
        id: "blueprint-lg",
        family: PatternFamily::Grid,
        tile_px: 32,
        animated: false,
    },
    CssPattern {
        id: "graph-paper",
        family: PatternFamily::Grid,
        tile_px: 20,
        animated: false,
    },
    CssPattern {
        id: "ledger-lines",
        family: PatternFamily::Grid,
        tile_px: 28,
        animated: false,
    },
    CssPattern {
        id: "crosshair-grid",
        family: PatternFamily::Grid,
        tile_px: 24,
        animated: false,
    },
    CssPattern {
        id: "architect-mesh",
        family: PatternFamily::Grid,
        tile_px: 40,
        animated: false,
    },
    CssPattern {
        id: "pixel-canvas",
        family: PatternFamily::Grid,
        tile_px: 12,
        animated: false,
    },
    CssPattern {
        id: "window-panes",
        family: PatternFamily::Grid,
        tile_px: 36,
        animated: false,
    },
    CssPattern {
        id: "tartan-subtle",
        family: PatternFamily::Grid,
        tile_px: 32,
        animated: false,
    },
    CssPattern {
        id: "plaid-classic",
        family: PatternFamily::Grid,
        tile_px: 44,
        animated: false,
    },
    CssPattern {
        id: "linen-weave",
        family: PatternFamily::Grid,
        tile_px: 10,
        animated: false,
    },
    CssPattern {
        id: "burlap-grain",
        family: PatternFamily::Grid,
        tile_px: 14,
        animated: false,
    },
    CssPattern {
        id: "circuit-trace",
        family: PatternFamily::Grid,
        tile_px: 48,
        animated: true,
    },
    CssPattern {
        id: "metro-tile",
        family: PatternFamily::Grid,
        tile_px: 30,
        animated: false,
    },
    CssPattern {
        id: "shoji-screen",
        family: PatternFamily::Grid,
        tile_px: 52,
        animated: false,
    },
    // Stripes (16)
    CssPattern {
        id: "swan",
        family: PatternFamily::Stripes,
        tile_px: 16,
        animated: false,
    },
    CssPattern {
        id: "pinstripe-v",
        family: PatternFamily::Stripes,
        tile_px: 8,
        animated: false,
    },
    CssPattern {
        id: "pinstripe-h",
        family: PatternFamily::Stripes,
        tile_px: 8,
        animated: false,
    },
    CssPattern {
        id: "diagonal-45",
        family: PatternFamily::Stripes,
        tile_px: 12,
        animated: false,
    },
    CssPattern {
        id: "diagonal-135",
        family: PatternFamily::Stripes,
        tile_px: 12,
        animated: false,
    },
    CssPattern {
        id: "barber-pole",
        family: PatternFamily::Stripes,
        tile_px: 20,
        animated: true,
    },
    CssPattern {
        id: "hazard-tape",
        family: PatternFamily::Stripes,
        tile_px: 24,
        animated: true,
    },
    CssPattern {
        id: "candy-cane",
        family: PatternFamily::Stripes,
        tile_px: 18,
        animated: false,
    },
    CssPattern {
        id: "carbon-fiber",
        family: PatternFamily::Stripes,
        tile_px: 10,
        animated: false,
    },
    CssPattern {
        id: "brushed-metal",
        family: PatternFamily::Stripes,
        tile_px: 6,
        animated: false,
    },
    CssPattern {
        id: "corduroy-rib",
        family: PatternFamily::Stripes,
        tile_px: 10,
        animated: false,
    },
    CssPattern {
        id: "awning-wide",
        family: PatternFamily::Stripes,
        tile_px: 40,
        animated: false,
    },
    CssPattern {
        id: "zebra-soft",
        family: PatternFamily::Stripes,
        tile_px: 28,
        animated: false,
    },
    CssPattern {
        id: "sunbeam-rays",
        family: PatternFamily::Stripes,
        tile_px: 48,
        animated: true,
    },
    CssPattern {
        id: "scanlines-crt",
        family: PatternFamily::Stripes,
        tile_px: 4,
        animated: false,
    },
    CssPattern {
        id: "herringbone",
        family: PatternFamily::Stripes,
        tile_px: 22,
        animated: false,
    },
    // Diamonds (15)
    CssPattern {
        id: "checker-sm",
        family: PatternFamily::Diamonds,
        tile_px: 12,
        animated: false,
    },
    CssPattern {
        id: "checker-md",
        family: PatternFamily::Diamonds,
        tile_px: 24,
        animated: false,
    },
    CssPattern {
        id: "checker-lg",
        family: PatternFamily::Diamonds,
        tile_px: 40,
        animated: false,
    },
    CssPattern {
        id: "argyle-knit",
        family: PatternFamily::Diamonds,
        tile_px: 32,
        animated: false,
    },
    CssPattern {
        id: "harlequin",
        family: PatternFamily::Diamonds,
        tile_px: 28,
        animated: false,
    },
    CssPattern {
        id: "rhombus-grid",
        family: PatternFamily::Diamonds,
        tile_px: 20,
        animated: false,
    },
    CssPattern {
        id: "diamond-plate",
        family: PatternFamily::Diamonds,
        tile_px: 18,
        animated: false,
    },
    CssPattern {
        id: "quilt-stitch",
        family: PatternFamily::Diamonds,
        tile_px: 30,
        animated: false,
    },
    CssPattern {
        id: "houndstooth",
        family: PatternFamily::Diamonds,
        tile_px: 24,
        animated: false,
    },
    CssPattern {
        id: "chevron-up",
        family: PatternFamily::Diamonds,
        tile_px: 20,
        animated: false,
    },
    CssPattern {
        id: "chevron-down",
        family: PatternFamily::Diamonds,
        tile_px: 20,
        animated: false,
    },
    CssPattern {
        id: "zigzag-sharp",
        family: PatternFamily::Diamonds,
        tile_px: 16,
        animated: false,
    },
    CssPattern {
        id: "mosaic-shard",
        family: PatternFamily::Diamonds,
        tile_px: 26,
        animated: false,
    },
    CssPattern {
        id: "crystal-facet",
        family: PatternFamily::Diamonds,
        tile_px: 36,
        animated: true,
    },
    CssPattern {
        id: "origami-fold",
        family: PatternFamily::Diamonds,
        tile_px: 34,
        animated: false,
    },
    // Waves (14)
    CssPattern {
        id: "seigaiha",
        family: PatternFamily::Waves,
        tile_px: 32,
        animated: false,
    },
    CssPattern {
        id: "fish-scales",
        family: PatternFamily::Waves,
        tile_px: 24,
        animated: false,
    },
    CssPattern {
        id: "ocean-ripple",
        family: PatternFamily::Waves,
        tile_px: 36,
        animated: true,
    },
    CssPattern {
        id: "sine-ribbon",
        family: PatternFamily::Waves,
        tile_px: 28,
        animated: true,
    },
    CssPattern {
        id: "scallop-shell",
        family: PatternFamily::Waves,
        tile_px: 26,
        animated: false,
    },
    CssPattern {
        id: "cloud-arcs",
        family: PatternFamily::Waves,
        tile_px: 44,
        animated: false,
    },
    CssPattern {
        id: "bamboo-rings",
        family: PatternFamily::Waves,
        tile_px: 30,
        animated: false,
    },
    CssPattern {
        id: "concentric-zen",
        family: PatternFamily::Waves,
        tile_px: 40,
        animated: false,
    },
    CssPattern {
        id: "radar-pulse",
        family: PatternFamily::Waves,
        tile_px: 48,
        animated: true,
    },
    CssPattern {
        id: "sound-wave",
        family: PatternFamily::Waves,
        tile_px: 24,
        animated: true,
    },
    CssPattern {
        id: "topo-contour",
        family: PatternFamily::Waves,
        tile_px: 56,
        animated: false,
    },
    CssPattern {
        id: "dune-ridge",
        family: PatternFamily::Waves,
        tile_px: 38,
        animated: false,
    },
    CssPattern {
        id: "honeycomb-sm",
        family: PatternFamily::Waves,
        tile_px: 22,
        animated: false,
    },
    CssPattern {
        id: "honeycomb-lg",
        family: PatternFamily::Waves,
        tile_px: 36,
        animated: false,
    },
    // Isometric (14)
    CssPattern {
        id: "iso-cubes",
        family: PatternFamily::Isometric,
        tile_px: 32,
        animated: false,
    },
    CssPattern {
        id: "tumbling-blocks",
        family: PatternFamily::Isometric,
        tile_px: 36,
        animated: false,
    },
    CssPattern {
        id: "brick-running",
        family: PatternFamily::Isometric,
        tile_px: 28,
        animated: false,
    },
    CssPattern {
        id: "brick-stacked",
        family: PatternFamily::Isometric,
        tile_px: 24,
        animated: false,
    },
    CssPattern {
        id: "parquet-oak",
        family: PatternFamily::Isometric,
        tile_px: 30,
        animated: false,
    },
    CssPattern {
        id: "basket-weave",
        family: PatternFamily::Isometric,
        tile_px: 22,
        animated: false,
    },
    CssPattern {
        id: "pyramid-step",
        family: PatternFamily::Isometric,
        tile_px: 40,
        animated: false,
    },
    CssPattern {
        id: "staircase-3d",
        family: PatternFamily::Isometric,
        tile_px: 28,
        animated: false,
    },
    CssPattern {
        id: "hex-prism",
        family: PatternFamily::Isometric,
        tile_px: 34,
        animated: false,
    },
    CssPattern {
        id: "lattice-wood",
        family: PatternFamily::Isometric,
        tile_px: 26,
        animated: false,
    },
    CssPattern {
        id: "terrazzo-chip",
        family: PatternFamily::Isometric,
        tile_px: 42,
        animated: false,
    },
    CssPattern {
        id: "stained-glass",
        family: PatternFamily::Isometric,
        tile_px: 46,
        animated: false,
    },
    CssPattern {
        id: "bauhaus-blocks",
        family: PatternFamily::Isometric,
        tile_px: 48,
        animated: false,
    },
    CssPattern {
        id: "art-deco-fan",
        family: PatternFamily::Isometric,
        tile_px: 38,
        animated: false,
    },
    // Aurora (13) -> total = 15+16+16+15+14+14+13 = 103
    CssPattern {
        id: "aurora-borealis",
        family: PatternFamily::Aurora,
        tile_px: 64,
        animated: true,
    },
    CssPattern {
        id: "aurora-sunset",
        family: PatternFamily::Aurora,
        tile_px: 64,
        animated: true,
    },
    CssPattern {
        id: "mesh-indigo",
        family: PatternFamily::Aurora,
        tile_px: 64,
        animated: false,
    },
    CssPattern {
        id: "mesh-emerald",
        family: PatternFamily::Aurora,
        tile_px: 64,
        animated: false,
    },
    CssPattern {
        id: "mesh-amber",
        family: PatternFamily::Aurora,
        tile_px: 64,
        animated: false,
    },
    CssPattern {
        id: "prism-glow",
        family: PatternFamily::Aurora,
        tile_px: 56,
        animated: true,
    },
    CssPattern {
        id: "nebula-haze",
        family: PatternFamily::Aurora,
        tile_px: 72,
        animated: true,
    },
    CssPattern {
        id: "frosted-veil",
        family: PatternFamily::Aurora,
        tile_px: 48,
        animated: false,
    },
    CssPattern {
        id: "silk-gradient",
        family: PatternFamily::Aurora,
        tile_px: 60,
        animated: false,
    },
    CssPattern {
        id: "velvet-bloom",
        family: PatternFamily::Aurora,
        tile_px: 64,
        animated: false,
    },
    CssPattern {
        id: "horizon-mist",
        family: PatternFamily::Aurora,
        tile_px: 64,
        animated: false,
    },
    CssPattern {
        id: "polar-ribbon",
        family: PatternFamily::Aurora,
        tile_px: 68,
        animated: true,
    },
    CssPattern {
        id: "solar-corona",
        family: PatternFamily::Aurora,
        tile_px: 64,
        animated: true,
    },
];

/// 按 slug ID 查找 Pattern。
#[must_use]
pub fn find_pattern(id: &str) -> Option<&'static CssPattern> {
    GALAXY_PATTERNS.iter().find(|p| p.id == id)
}

/// 为指定 Pattern 生成纯 CSS 声明块；`reduced_motion == true` 时保证输出静态无动画替代。
#[must_use]
pub fn pattern_css(id: &str, reduced_motion: bool) -> Option<String> {
    let p = find_pattern(id)?;
    let size = p.tile_px;
    let bg = match p.family {
        PatternFamily::Dots => format!(
            "background-image: radial-gradient(currentColor 1px, transparent 1px); background-size: {size}px {size}px;"
        ),
        PatternFamily::Grid => format!(
            "background-image: linear-gradient(to right, currentColor 1px, transparent 1px), linear-gradient(to bottom, currentColor 1px, transparent 1px); background-size: {size}px {size}px;"
        ),
        PatternFamily::Stripes => format!(
            "background-image: repeating-linear-gradient(45deg, currentColor 0 1px, transparent 1px {size}px);"
        ),
        PatternFamily::Diamonds => format!(
            "background-image: linear-gradient(45deg, currentColor 25%, transparent 25%), linear-gradient(-45deg, currentColor 25%, transparent 25%); background-size: {size}px {size}px;"
        ),
        PatternFamily::Waves => format!(
            "background-image: radial-gradient(circle at 50% 0, transparent 45%, currentColor 46%, currentColor 50%, transparent 51%); background-size: {size}px {size}px;"
        ),
        PatternFamily::Isometric => format!(
            "background-image: linear-gradient(30deg, currentColor 12%, transparent 12.5%), linear-gradient(150deg, currentColor 12%, transparent 12.5%); background-size: {size}px {size}px;"
        ),
        PatternFamily::Aurora => format!(
            "background-image: radial-gradient(at 20% 30%, currentColor 0%, transparent 60%), radial-gradient(at 80% 70%, currentColor 0%, transparent 60%); background-size: {size}px {size}px;"
        ),
    };
    if p.animated && !reduced_motion {
        Some(format!(
            "{bg} animation: apex-pattern-drift 12s linear infinite;"
        ))
    } else {
        Some(format!("{bg} animation: none;"))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn galaxy_catalog_contains_103_unique_patterns_and_honors_reduced_motion() {
        assert_eq!(GALAXY_PATTERNS.len(), 103);
        let ids: HashSet<&str> = GALAXY_PATTERNS.iter().map(|p| p.id).collect();
        assert_eq!(ids.len(), 103);
        assert!(find_pattern("moose").is_some());
        assert!(find_pattern("cougar").is_some());
        assert!(find_pattern("swan").is_some());

        let anim = pattern_css("aurora-borealis", false);
        assert!(
            anim.as_deref()
                .is_some_and(|s| s.contains("apex-pattern-drift"))
        );
        let static_alt = pattern_css("aurora-borealis", true);
        assert!(
            static_alt
                .as_deref()
                .is_some_and(|s| s.contains("animation: none;"))
        );
    }
}
