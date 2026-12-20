//! TUI 宿主：把 Apex 的保留 UI 树绘制到字符网格（NSH `platform.tui` 对标）。
//!
//! NSH 除了原生窗口还有一个纯终端后端：应用逻辑不变，输出退化成字符单元格。
//! Apex 的 [`crate::terminal::host::TerminalCanvas`] 已经提供了单元格写入与脏行回写，
//! 本模块补上缺失的一环——**遍历 [`Ui`] 的保留节点树，按角色决定画什么**。
//!
//! # 映射规则
//!
//! | 角色 | 绘制内容 |
//! | --- | --- |
//! | `Button` | `[ label ]`，禁用时小写化并降饱和度 |
//! | `TextInput` / `CodeEditor` | `label`，聚焦时行尾加 `▏` 光标 |
//! | `Checkbox` / `Switch` | `[x]` / `[ ]` 前缀 + 标签 |
//! | `Dialog` / `Group` / `Scroll` 等容器 | 单线边框，有标题时嵌入上边框 |
//! | 其余 | `label`（若有） |
//!
//! 布局坐标由 `Ui` 的逻辑像素按「单元格尺寸」换算：终端没有 DPI，用固定字符宽高
//! 把逻辑像素除以单元格尺寸取整。这意味着非等宽缩放会失真——终端本来就只能近似。

use apex::components::{Role, Ui};
use apex::core::{NodeId, Rect};

use crate::terminal::host::TerminalCanvas;

/// 一个字符单元格的逻辑尺寸，用于把布局像素换算成行列。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CellMetrics {
    width: f32,
    height: f32,
}

impl Default for CellMetrics {
    fn default() -> Self {
        // 8×16 是终端字符的常见比例（宽约为高的一半）。
        Self {
            width: 8.0,
            height: 16.0,
        }
    }
}

impl CellMetrics {
    /// 用给定单元格尺寸创建；非有限或非正值回退到默认值。
    #[must_use]
    pub fn new(width: f32, height: f32) -> Self {
        let width = if width.is_finite() && width > 0.0 {
            width
        } else {
            8.0
        };
        let height = if height.is_finite() && height > 0.0 {
            height
        } else {
            16.0
        };
        Self { width, height }
    }

    /// 单元格宽度（逻辑像素）。
    #[must_use]
    pub const fn width(self) -> f32 {
        self.width
    }

    /// 单元格高度（逻辑像素）。
    #[must_use]
    pub const fn height(self) -> f32 {
        self.height
    }

    /// 逻辑像素矩形换算成半开区间 `[row_start, row_end) × [col_start, col_end)`。
    #[must_use]
    pub fn cell_span(self, bounds: Rect) -> (usize, usize, usize, usize) {
        let [left, top, right, bottom] = bounds.edges();
        let col_start = (left / self.width).floor().max(0.0) as usize;
        let row_start = (top / self.height).floor().max(0.0) as usize;
        // 至少占一个单元格，否则细边框/小控件会消失。
        let col_end = ((right / self.width).ceil().max(0.0) as usize).max(col_start + 1);
        let row_end = ((bottom / self.height).ceil().max(0.0) as usize).max(row_start + 1);
        (row_start, row_end, col_start, col_end)
    }
}

/// 绘制统计。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TuiPaintStats {
    nodes: usize,
    clipped: usize,
    characters: usize,
}

impl TuiPaintStats {
    /// 绘制过的节点数。
    #[must_use]
    pub const fn nodes(self) -> usize {
        self.nodes
    }

    /// 完全落在画布外的节点数（被裁剪）。
    #[must_use]
    pub const fn clipped(self) -> usize {
        self.clipped
    }

    /// 写入的字符数。
    #[must_use]
    pub const fn characters(self) -> usize {
        self.characters
    }
}

/// 把 `ui` 的保留树绘制到 `canvas`。
///
/// `fg`/`bg` 是按角色区的调色板索引由调用方决定；这里只用两组中性色，
/// 因为终端色深差异很大，用固定语义色反而更容易在浅色终端里不可读。
pub fn paint_ui(ui: &Ui, canvas: &mut TerminalCanvas, fg: u32, bg: u32) -> TuiPaintStats {
    let mut stats = TuiPaintStats::default();
    let Some(root) = ui.view() else {
        return stats;
    };
    let metrics = CellMetrics::default();
    // 深度优先，父先于子，保证容器的边框先落，子内容后覆盖。
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        let Some(bounds) = ui.bounds(id) else {
            continue;
        };
        let Some(role) = ui.role(id) else {
            continue;
        };
        let (row0, row1, col0, col1) = metrics.cell_span(bounds);
        if row0 >= canvas.rows() || col0 >= canvas.cols() {
            stats.clipped += 1;
        } else {
            stats.nodes += 1;
            stats.characters += paint_node(ui, id, role, canvas, row0, row1, col0, col1, fg, bg);
        }
        // 子节点先入栈使先序输出；逆序压栈保持声明顺序。
        if let Some(children) = ui.children(id) {
            for &child in children.iter().rev() {
                stack.push(child);
            }
        }
    }
    stats
}

#[allow(clippy::too_many_arguments)]
fn paint_node(
    ui: &Ui,
    id: NodeId,
    role: Role,
    canvas: &mut TerminalCanvas,
    row0: usize,
    row1: usize,
    col0: usize,
    col1: usize,
    fg: u32,
    bg: u32,
) -> usize {
    let label = ui.label(id).unwrap_or_default();
    let disabled = ui.is_disabled(id).unwrap_or(false);
    let last_col = col1.saturating_sub(1).min(canvas.cols().saturating_sub(1));

    if is_container(role) {
        draw_box(canvas, row0, row1, col0, col1, fg, bg);
        if !label.is_empty() {
            let inner = col0 + 2;
            if inner < last_col {
                return canvas.put_str(row0, inner, label, fg, bg);
            }
        }
        return if row1 > row0 && col1 > col0 { 1 } else { 0 };
    }

    if label.is_empty() {
        return 0;
    }

    let text = match role {
        // 复选框/开关在 Apex 里是 button_view 的一种（勾选标记已写进 label），
        // 因此这里不需要单独分支。
        Role::Button | Role::MenuItem | Role::Tab => format!("[ {label} ]"),
        Role::TextInput | Role::CodeEditor | Role::SearchInput => {
            let focused = ui.response(id).is_some_and(|response| response.focused());
            if focused {
                format!("{label}\u{258F}")
            } else {
                label.to_owned()
            }
        }
        _ => label.to_owned(),
    };
    // 禁用态在字符界面里用小写表示：没有颜色可用时不至于与正常态混淆。
    let text = if disabled { text.to_lowercase() } else { text };

    // 按「可用列数」截断，而不是按字节：直接按字节切片会在多字节 UTF-8 上 panic。
    let available = (last_col + 1).saturating_sub(col0);
    let clipped: String = text.chars().take(available).collect();
    canvas.put_str(row0, col0, &clipped, fg, bg)
}

/// 是否需要画边框的角色集合。
const fn is_container(role: Role) -> bool {
    matches!(
        role,
        Role::Group
            | Role::Dialog
            | Role::Scroll
            | Role::VirtualList
            | Role::TableBody
            | Role::VirtualGrid
            | Role::VirtualTree
            | Role::Table
            | Role::TabPanel
    )
}

/// 用单线字符画一个矩形边框，自动裁剪到画布。
fn draw_box(
    canvas: &mut TerminalCanvas,
    row0: usize,
    row1: usize,
    col0: usize,
    col1: usize,
    fg: u32,
    bg: u32,
) {
    if row1 <= row0 + 1 || col1 <= col0 + 1 {
        return;
    }
    let last_row = row1 - 1;
    let last_col = col1 - 1;
    for col in col0..=last_col {
        canvas.put(row0, col, '─', 1, fg, bg);
        canvas.put(last_row, col, '─', 1, fg, bg);
    }
    for row in row0..=last_row {
        canvas.put(row, col0, '│', 1, fg, bg);
        canvas.put(row, last_col, '│', 1, fg, bg);
    }
    canvas.put(row0, col0, '┌', 1, fg, bg);
    canvas.put(row0, last_col, '┐', 1, fg, bg);
    canvas.put(last_row, col0, '└', 1, fg, bg);
    canvas.put(last_row, last_col, '┘', 1, fg, bg);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cell_span_rounds_outward_and_never_collapses() {
        let metrics = CellMetrics::new(8.0, 16.0);
        let rect = match Rect::from_xywh(4.0, 8.0, 20.0, 20.0) {
            Some(rect) => rect,
            None => return,
        };
        let (row0, row1, col0, col1) = metrics.cell_span(rect);
        assert_eq!((row0, col0), (0, 0));
        // 20px 宽 → 2.5 列 → 向上取整 3 列；20px 高 → 1.25 行 → 2 行。
        assert_eq!((col1, row1), (3, 2));
    }

    #[test]
    fn tiny_rect_still_occupies_one_cell() {
        let metrics = CellMetrics::default();
        let rect = match Rect::from_xywh(0.0, 0.0, 1.0, 1.0) {
            Some(rect) => rect,
            None => return,
        };
        let (row0, row1, col0, col1) = metrics.cell_span(rect);
        assert_eq!(row1 - row0, 1);
        assert_eq!(col1 - col0, 1);
    }

    #[test]
    fn metrics_reject_invalid_dimensions() {
        let metrics = CellMetrics::new(f32::NAN, -1.0);
        assert_eq!(metrics.width(), 8.0);
        assert_eq!(metrics.height(), 16.0);
        let metrics = CellMetrics::new(0.0, 0.0);
        assert_eq!(metrics.width(), 8.0);
    }

    #[test]
    fn draw_box_writes_corners_and_edges() {
        let mut canvas = TerminalCanvas::new(
            6,
            20,
            0xFF_FFFF,
            0x000000,
            crate::terminal::host::ColorDepth::TrueColor,
        );
        draw_box(&mut canvas, 1, 5, 2, 12, 0xFF_FFFF, 0x000000);
        let row = canvas.row_text(1);
        assert!(row.contains('┌'), "top-left corner missing: {row:?}");
        assert!(row.contains('┐'), "top-right corner missing: {row:?}");
        assert!(canvas.row_text(4).contains('└'));
    }

    #[test]
    fn box_is_cropped_when_outside_the_canvas() {
        let mut canvas = TerminalCanvas::new(
            4,
            8,
            0xFF_FFFF,
            0x000000,
            crate::terminal::host::ColorDepth::TrueColor,
        );
        // 起点在画布外，写入必须被裁剪而不是 panic。
        draw_box(&mut canvas, 10, 20, 20, 30, 0xFF_FFFF, 0x000000);
        assert_eq!(canvas.rows(), 4);
    }
}

#[cfg(all(test, feature = "ui-host"))]
mod ui_tests {
    use super::*;
    use apex::components::{Element, Ui};
    use apex::core::PhysicalSize;
    use apex::text::TextSystem;

    #[test]
    fn paints_a_real_ui_tree_into_the_character_grid() -> Result<(), Box<dyn std::error::Error>> {
        let mut scene = apex::scene::Scene::default();
        let mut ui = Ui::new(&mut scene, TextSystem::new())?;
        ui.set_view(
            &mut scene,
            Element::column([
                Element::text("Settings").key("title"),
                Element::button("Save", || {}).key("save"),
                Element::row([]).key("spacer").height(40.0),
            ])
            .padding(8.0)
            .gap(8.0)
            .key("panel"),
        )?;
        ui.sync(&mut scene, PhysicalSize::new(320, 240), 1.0)?;

        let mut canvas = TerminalCanvas::new(
            24,
            48,
            0xFF_FFFF,
            0x000000,
            crate::terminal::host::ColorDepth::TrueColor,
        );
        let stats = paint_ui(&ui, &mut canvas, 0xFF_FFFF, 0x000000);
        assert!(stats.nodes() > 0, "expected painted nodes");

        // 文本与按钮标签都应出现在网格里。
        let rendered: String = (0..canvas.rows())
            .map(|row| canvas.row_text(row))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(rendered.contains("Settings"), "title missing:\n{rendered}");
        assert!(
            rendered.contains("Save"),
            "button label missing:\n{rendered}"
        );
        // 按钮按 `[ label ]` 渲染。
        assert!(
            rendered.contains("[ Save ]"),
            "button chrome missing:\n{rendered}"
        );
        Ok(())
    }

    #[test]
    fn multi_byte_labels_are_truncated_on_char_boundaries() -> Result<(), Box<dyn std::error::Error>>
    {
        let mut scene = apex::scene::Scene::default();
        let mut ui = Ui::new(&mut scene, TextSystem::new())?;
        // 中文标签：按字节切片会在 3 字节字符中间切开并 panic。
        ui.set_view(
            &mut scene,
            Element::button("保存设置并退出", || {}).key("cjk"),
        )?;
        ui.sync(&mut scene, PhysicalSize::new(120, 60), 1.0)?;

        let mut canvas = TerminalCanvas::new(
            8,
            12,
            0xFF_FFFF,
            0x000000,
            crate::terminal::host::ColorDepth::TrueColor,
        );
        let stats = paint_ui(&ui, &mut canvas, 0xFF_FFFF, 0x000000);
        assert!(stats.nodes() > 0);
        // 不 panic 即为主要断言；同时确认确实写入了非空格字符。
        let rendered: String = (0..canvas.rows())
            .map(|row| canvas.row_text(row))
            .collect::<Vec<_>>()
            .join("");
        assert!(!rendered.trim().is_empty());
        Ok(())
    }

    #[test]
    fn containers_draw_single_line_borders() -> Result<(), Box<dyn std::error::Error>> {
        let mut scene = apex::scene::Scene::default();
        let mut ui = Ui::new(&mut scene, TextSystem::new())?;
        ui.set_view(
            &mut scene,
            Element::column([Element::text("inside")])
                .padding(12.0)
                .key("box"),
        )?;
        ui.sync(&mut scene, PhysicalSize::new(200, 120), 1.0)?;

        let mut canvas = TerminalCanvas::new(
            16,
            32,
            0xFF_FFFF,
            0x000000,
            crate::terminal::host::ColorDepth::TrueColor,
        );
        let _ = paint_ui(&ui, &mut canvas, 0xFF_FFFF, 0x000000);
        let rendered: String = (0..canvas.rows())
            .map(|row| canvas.row_text(row))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(rendered.contains('┌'), "top border missing:\n{rendered}");
        assert!(rendered.contains('└'), "bottom border missing:\n{rendered}");
        Ok(())
    }
}
