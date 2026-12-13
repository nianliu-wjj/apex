# apex-icons

360 个 24×24 描边图标的几何与元数据，`no_std` + `alloc`，零依赖。数据源自 [Lucide](https://lucide.dev)（ISC 许可，见 `LICENSE-LUCIDE`）。

## 模块作用

- **被依赖**：目前无。设计上由 `apex-components` 的 `IconRegistry`、`apex-canvas` 的 SVG 绘制路径或宿主应用直接消费。
- **边界**：只提供**几何字符串与元数据**，不解析 SVG、不光栅化。描边渲染由绘制层负责（Apex 的路径管线或 `currentColor` 驱动的 SVG 导出）。
- **不依赖**：无 `std`、无第三方 crate。`to_svg*` 需要 `alloc`，`get`/`search`/`collect_categories` 不需要。

## 实现原理

### 数据结构

每个图标是一个 `IconData`：

```rust
pub struct IconData {
    name: &'static str,      // kebab-case，如 "airplay"
    category: &'static str,  // 粗分类，如 "navigation"
    keywords: &'static str,  // '|' 分隔的搜索词
    path: &'static str,      // 24×24 viewBox 上的 SVG path d 属性
}
```

全部图标放在一个 `static ICONS: &[IconData]` 里，编译期常量，无运行时初始化。

### 为什么 `get` 是线性查找

图标表按**主题分批追加**生成，不是严格字典序。早期实现用 `binary_search_by` 并在测试里发现漏查（`chart-pie` 查不到）。现在改为线性 `find`：

```rust
pub fn get(name: &str) -> Option<&'static IconData> {
    ICONS.iter().find(|icon| icon.name == name)
}
```

360 条目的最坏代价可忽略。若将来需要频繁随机查找，应先加一个编译期生成的有序索引，而不是假定现有表有序。

### 搜索与分类

- `search(query)`：对 `name` 与 `keywords` 做 ASCII 大小写不敏感的子串匹配，返回迭代器，**不分配**。空查询返回全部。
- `in_category(category)`：按分类过滤。
- `collect_categories(buf)`：把去重后的分类名写入调用方缓冲区并返回数量。`no_std` 下不能返回 `Vec`，所以用写缓冲 + 计数；缓冲区不足时只写能容纳的部分。

### SVG 导出

`to_svg(name)` / `to_svg_with_stroke(name, width)` 生成完整的 `<svg>` 字符串：

```text
<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"
     fill="none" stroke="currentColor" stroke-width="2"
     stroke-linecap="round" stroke-linejoin="round"><path d="..."/></svg>
```

关键点是 `fill="none"` + `stroke="currentColor"`：这是 Lucide 图标的约定，颜色由使用方决定，图标本身不绑定调色板。未知图标返回 `None`，不返回空 SVG——空 SVG 在渲染时会静默变成空白，更难排查。

```mermaid
flowchart LR
    A["ICONS: &[IconData]"] --> B["get(name)"]
    A --> C["search(q)"]
    A --> D["in_category(cat)"]
    A --> E["collect_categories(buf)"]
    B --> F["to_svg / to_svg_with_stroke"]
    F --> G["String: 完整 svg 元素"]
```

### `no_std` 策略

`#![no_std]` + `extern crate alloc`。只有 SVG 渲染用到 `String`/`format!`；查找、搜索、分类收集全部只用 `core`。这样在嵌入式目标上只用查找能力时不会因为 `alloc` 而被迫引入堆。

## 功能清单

| 能力 | 入口 | 说明 |
| --- | --- | --- |
| 全量图标 | `ICONS` / `COUNT` | 360 个，`COUNT >= 297` 由编译期断言保证 |
| 按名查找 | `get` | 线性扫描，未知名返回 `None` |
| 关键字搜索 | `search` | ASCII 大小写不敏感，零分配，返回迭代器 |
| 分类过滤 | `in_category` | |
| 分类枚举 | `collect_categories` | 写缓冲 + 线性插入排序 |
| SVG 导出 | `to_svg` / `to_svg_with_stroke` | 描边样式，`currentColor` |

## 使用方式

```rust
use apex_icons::{COUNT, get, in_category, to_svg};

assert!(COUNT >= 297);
let icon = get("airplay").expect("bundled icon");
assert_eq!(icon.category(), "navigation");
assert!(icon.path().starts_with('M'));

// 导出为可直接嵌入 HTML/SVG 的字符串。
let svg = to_svg("airplay").expect("svg");
assert!(svg.starts_with("<svg "));

// 列出某分类下的名字。
let nav: Vec<_> = in_category("navigation").map(|i| i.name()).collect();
assert!(!nav.is_empty());
```

与 `apex-components` 的 `IconRegistry` 的关系：`IconRegistry` 负责「名字 → 绘制命令」的运行时注册与查找；本 crate 提供**内置数据**。两者可以互补——把 `apex-icons` 的 `path()` 批量注册进 `IconRegistry` 即可让内置图标走统一的绘制管线。

## 测试验证

```sh
cargo test -p apex-icons
cargo clippy -p apex-icons --all-targets -- -D warnings
```

5 项测试：全量元数据非空 + 编译期数量断言、每个图标都能被 `get` 查回、分类去重排序与缓冲区截断、搜索大小写不敏感与空查询、SVG 结构完整性与未知图标返回 `None`。

## 已知边界

- 只覆盖 Lucide 的 360 个子集，不是完整图标库；未收录的图标返回 `None`。
- 分类是粗粒度字符串（`navigation`/`files`/`actions` 等），没有更细的标签树。
- 不解析也不生成非描边（filled）图标。
- 不一致于台账早期记载：台账曾写「360 个图标已有几何」，但当时 `apex-icons` crate 在当前可构建树中并不存在，且 `IconRegistry` 的 211 个内置名共用同一条模板路径。本 crate 是从 `apex-src` 快照恢复的真实几何数据。
