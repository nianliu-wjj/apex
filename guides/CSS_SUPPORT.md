# Apex CSS 支持矩阵（CSS_SUPPORT）

> 更新日期：2026-12-16 · 对应路线图 §12.1

| 类别 | 已支持并验证 | 部分/待扩展 | 对应测试 |
|---|---|---|---|
| **选择器** | `type` / `#id` / `.class` / `[attr]` / 组合子（` ` `>` `+` `~`）/ `:hover` `:focus` `:disabled` / `:is` `:where` `:not` `:has` `:nth-child` `:only-child` `:empty` | `:visited`（按安全约束限制）、`::before`/`::after`、`:placeholder-shown` | `css_selector.rs`, `css_runtime_applied.rs` |
| **级联与优先级** | W3C 特异性、`!important`、自定义属性 `--var`/`var()`、`:root`、优先级链：`链式/内联 API > StyleEngine 作者规则 > Utility 原子类 > 主题默认` | `@layer` 完整运行时层叠、逻辑属性全量 | `d1_style_engine_parity.rs`, `tw_chained_api.rs` |
| **原子工具类与设计系统** | Tailwind v4 288 OKLCH 色板 + OKLab 混合、Shadcn/ElementPlus/NaiveUI/UnoCSS 预设、`@theme`/`@utility`/`@custom-variant`/`@apply`、`prose`、103 种 Galaxy Pattern | 全量 OKLCH/color-mix CSS 语法函数 | `p6_tailwind_unocss_engine.rs`, `d1_style_engine_parity.rs` |
| **预处理器与格式化** | 纯 Rust SCSS（`$var`/`@mixin`/`@include`/`&` 嵌套）、Less 4.9（父选择器/Maps/Detached Ruleset/Namespaces/可变参数 Mixin）、确定性 `format_css` | Less 完整内置函数库 | `d1_style_engine_parity.rs` |
| **布局与视觉属性** | `width`/`height`/`padding`/`gap`/`border-radius`/`color`/`background`/`font-size`/`opacity`/`border-width`/`border-color`/渐变/阴影/环/变换 | `calc()/min()/max()/clamp()` 数学求值（Batch J+K+L 落地）、离屏子节点滤镜 | `css_runtime_applied.rs`, `css_stylesheet.rs` |
| **动画与媒体查询** | `@media (prefers-color-scheme / prefers-reduced-motion / width)`、`@keyframes`、`StyleTransition`、Spring、`ScrollObserver` | `@container` 完整运行时布局反馈 | `css_animation.rs` |
