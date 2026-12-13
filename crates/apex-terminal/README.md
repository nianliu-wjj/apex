# apex-terminal

Apex 的终端模拟器内核与终端产品层：12 字节紧凑单元格、有界 Scrollback、表驱动 VT/ANSI 解析、备用屏、脏行增量渲染、多窗格工作区与宿主 UI 入口。

## 模块作用

- **定位**：同时承担两件事——`TerminalModel` 把 PTY 字节流解释为单元格矩阵（模拟器内核），`TerminalHost` / `TerminalCanvas` / `workspace` 系列类型把宿主 UI 落到字符终端（产品层）。
- **依赖**：`apex-macros`（`Cell` 的 Getter/Setter 派生）；可选 `logging` feature 启用 `apex-log`，在字节流摄入与背压丢弃处打点。
- **边界**：`PipeSession` 用标准进程管道而非真实 TTY；`MockPtySession` 是测试替身；`SshSessionModel` 只是连接状态机，不做 SSH 传输。

## 已实现功能

### 单元格与缓冲区（`cell.rs`、`grid.rs`、`circular.rs`）

- `Cell`：`#[repr(C)]` 3 × `u32`，编译期断言 `size_of::<Cell>() == 12`；`content` 打包 u21 码点、2 位宽度、扩展位与 8 位 `CellFlags`（`BOLD`/`ITALIC`/`UNDERLINE`/`INVERSE`）；`blank`、`from_char`、`ch`、`width`、`has_extended`、`with_extended`、`flags`。
- `ExtendedCell` 保存组合字素串与 OSC-8 超链接（`grapheme` / `hyperlink`），移出热路径矩阵。
- `Grid::{new, rows, cols, line_id, scrollback_line_id, row_for_line_id, cell, set_cell, set_extended, extended, attach_image, image_anchors, scroll_up, clear_line_from, clear_screen, row_text, select_text, search, scrollback_len, scrollback_line, take_dirty_rows}`；宽字符与续格成对维护。
- `BufferLineId` 为每行分配单调稳定 id；`ImageAnchor` 锚定到 `BufferLineId` 而非易变行号。
- `DirtyRows::{mark, mark_all, take, is_dirty}` 合并一帧变更；`TerminalImeOverlay::{new, row, col, preedit, set_cursor, pixel_anchor}`。
- `CircularList::{with_capacity, capacity, len, is_empty, push, get, clear}`：满员时 O(1) 驱逐并返回旧值。

### VT/ANSI 解析与输入（`parser.rs`、`input.rs`）

- `TerminalModel::feed(&[u8])` 以 `Ground / Escape / Csi / DiscardCsi / Osc` 状态机摄入；跨块截断的 UTF-8 码点最多缓存 3 字节到 `utf8_tail`。
- CSI：光标 `A/B/C/D/G/H/f/d`、滚动区 `r`、行插删 `L/M`、擦除 `J/K`（0/1/2）、SGR `m`（16/256/真彩、分号与冒号两种 RGB 写法）；`?1049h/l` 切换备用屏并保存/恢复光标，`?2026h/l` 进入/退出同步刷新；`ESC D/E/M` 执行索引、下一行、反向索引。
- `is_wide_char` 覆盖 CJK、Hangul、全角与 Emoji；组合标记并入上一单元格的 `ExtendedCell`。
- OSC：`0/2` 标题、`7` 工作目录、`8` 超链接（仅 https/http/mailto）、`9/99/777` 通知、`52/5522` Base64 剪贴板、`133` 语义 Shell 标记（`ShellPromptMarker::{PromptStart, CommandInputStart, CommandExecuted, CommandFinished}`）、`7501` 程序状态。
- `register_osc_handler`、`take_presentable_dirty_rows`（同步刷新期间返回 `None`）、`attach_image_at_cursor`、`set_ime_preedit`、`ime_overlay`、`take_clipboard_writes`、`take_notifications`、`cwd`、`last_exit_code`、`shell_markers`、`is_alt_screen`。
- `encode_key(key, ctrl, alt, app_cursor)` 编码 Ctrl 字母、Alt 前缀与 `\x1b[A` / `\x1bOA` 两种方向键；`encode_mouse_sgr` 输出 SGR-1006 序列。

### 宿主、进程与工作区（`host.rs`、`pump.rs`、`terminal_v3.rs`、`workspace.rs`）

- `ColorDepth::{detect, quantize, foreground_sgr}` 按 `COLORTERM`/`TERM` 推断真彩→256→16 色并生成 SGR；`TerminalCanvas::{put, put_str, fill, draw_box, resize, set_depth, clear, cell, row_text, is_dirty}`；`render_to_grid` 只写回脏行。
- `TerminalHost::{canvas, canvas_mut, set_depth, resize, present, decode_key}`；`HostInput::{Ignored, Bytes, Quit}`，`Ctrl+Q` 退出。
- `TerminalPump::{new, push_bytes, pump, dropped_chunks, has_pending}` 在有界队列与时间预算内喂模型；`PipeSession::{spawn, write_input, drain_into, try_wait}` 用命名线程读 stdout 经 `mpsc::sync_channel(64)` 送入泵。
- `PtyTransport` trait（`write_all`/`resize`/`size`）、`PtySize`、`MockPtySession`（记录写入字节与 `sigwinch_count`）；`LigatureDetector::detect_runs`、`decode_sixel_header`、`ensure_minimum_contrast`；`BroadcastInputGroup`、`TerminalLiveFeed`、`TerminalSearchUi`、`SshSessionModel::{connect, on_disconnect, endpoint}`。
- `TerminalRenderer` trait（`dimensions`/`render_rows`/`resize`/`set_dpr`）与可断言的 `RecordingTerminalRenderer`；`SmoothScrollViewport` 配 `OverviewRulerMarker`；`TerminalAccessibilityBridge::describe_focused_row`；`reflow_lines`。
- `PaneTree::{new, split, pane_count, session, to_sessions_json, restore_from_sessions_json}`，上限 `MAX_TERMINAL_PANES = 12`；`ControlGate`（默认关闭、常量时间 token 比较）处理 `ControlRequest::{ListSessions, Read, Send, Key}`。
- `KittyGraphicsStore::{place_image, tick_animations, set_pane_visible, current_frame, layer_of, resident_gpu_bytes}` 与 `KittyImageLayer::{Under, Between, Over}`；`AgentStateDetector::with_builtin_24()` 内置 24 个 CLI 代理名，`detect_and_explain` 返回命中的 `AgentDetection::matched_rule`。

## 实现原理

`Cell` 的位布局让整个视口可一次拷贝进 GPU 实例缓冲，组合字符与超链接不污染热路径：

```text
 content: u32
  31        24 23   21 20                     0
 ┌───────────┬──────┬───────┬──────────────────┐
 │ CellFlags │ ext  │ width │   Unicode u21    │
 └───────────┴──────┴───────┴──────────────────┘
 fg: u32 (0xRRGGBBAA)   bg: u32 (0xRRGGBBAA)
```

```mermaid
flowchart LR
    subgraph GRID["Grid（rows × cols）"]
        R0["row0: Cell Cell Cell ..."]
        R1["row1: Cell Cell Cell ..."]
    end
    SB["CircularList 有界 Scrollback"] -.->|"scroll_up 驱逐最旧行"| GRID
    EXT["HashMap<(BufferLineId, col), ExtendedCell>"] -.->|"仅 has_extended 时查询"| GRID
    D["DirtyRows"] -->|"take_dirty_rows"| RR["TerminalRenderer::render_rows"]
```

宽字符成对写入，并清掉相邻残留的半宽格：

```rust
// crates/apex-terminal/src/grid.rs
if old.width() == 0 && col > 0 {
    self.write_cell(row, col - 1, blank);
}
if self.screen[row][end - 1].width() == 2 {
    self.write_cell(row, end, blank);
}
self.write_cell(row, col, cell);
if cell.width() == 2 {
    let continuation = Cell::from_char(' ', 0, cell.flags(), *cell.fg(), *cell.bg());
    self.write_cell(row, col + 1, continuation);
}
```

字节流到屏幕有两级背压：命名线程按 4 KiB 读 stdout → `mpsc::sync_channel(64)` → `TerminalPump::push_bytes` 做字节配额检查（超限则计数丢弃并返回 `false`）→ `pump(model, budget)` 在 `Instant::elapsed()` 超预算时让出，剩余块留给下一帧 → `model.feed` 解析并合并脏行 → `take_presentable_dirty_rows` 交给 `TerminalRenderer::render_rows` 只重绘 `[min..=max]`。

DEC 2026 同步刷新把帧内多次脏行合并为一次提交：

```rust
// crates/apex-terminal/src/parser.rs
pub fn take_presentable_dirty_rows(&mut self) -> Option<(usize, usize)> {
    if self.sync_update {
        return None;
    }
    self.active_grid_mut().take_dirty_rows()
}
```

## 使用方式

```rust
use apex_terminal::{
    ColorDepth, Grid, HostInput, HostKey, TerminalHost, TerminalKey, TerminalModel, encode_key,
};

fn main() {
    // 1. 模拟器：喂入 ANSI 字节流并读回文本
    let mut term = TerminalModel::new(24, 80, 10_000);
    term.feed(b"\x1b[1;32mApex\x1b[0m Terminal\r\n");
    assert_eq!(term.active_grid().row_text(0), "Apex Terminal");

    // 2. 备用屏与语义 Shell 集成
    term.feed(b"\x1b[?1049h");
    assert!(term.is_alt_screen());
    term.feed(b"\x1b]133;D;0\x07");
    assert_eq!(term.last_exit_code(), Some(0));

    // 3. Ctrl+C -> 0x03
    assert_eq!(encode_key(TerminalKey::Char('c'), true, false, false), vec![3]);

    // 4. 宿主画布：写 UI 后只把脏行提交进 Grid
    let mut host = TerminalHost::new(24, 80, 0xE6ED_F3FF, 0x0D11_17FF, ColorDepth::TrueColor);
    host.canvas_mut().draw_box(0, 0, 3, 20, 0x58A6_FFFF);
    host.canvas_mut().put_str(1, 2, "Apex", 0xE6ED_F3FF, 0x0D11_17FF);
    let mut grid = Grid::new(24, 80, 0);
    assert!(host.present(&mut grid) > 0);
    assert_eq!(host.decode_key(HostKey::Char('q'), true), HostInput::Quit);
}
```

## 测试与校验

```sh
cargo test -p apex-terminal --all-targets
cargo clippy -p apex-terminal --all-targets -- -D warnings
```

`tests/parser_cases.rs`、`tests/grid_cases.rs`、`tests/cell_cases.rs`、`tests/circular_cases.rs`、`tests/pump_cases.rs`、`tests/terminal_host.rs`、`tests/v3_terminal_pro.rs`、`tests/domain7_terminal_product.rs` 覆盖解析、宽字符、环形缓冲、背压、宿主与产品层行为。

## TUI 宿主（`ui-host` feature）

`paint_ui(ui, canvas, fg, bg)` 把 Apex 的保留 UI 树画进字符网格，对应 NSH 的
`platform.tui` 后端：同一份应用代码，输出退化成字符单元格。

映射规则：

| 角色 | 绘制内容 |
| --- | --- |
| `Button` / `MenuItem` / `Tab` | `[ label ]` |
| `TextInput` / `CodeEditor` / `SearchInput` | `label`，聚焦时行尾加 `▏` |
| `Group` / `Dialog` / `Scroll` / `VirtualList` / `Table` / `TabPanel` 等容器 | 单线边框，有标签时嵌入上边框 |
| 其余 | `label`（若有） |

禁用态用小写表示——字符界面常常没有可靠的颜色通道，形态差异比颜色更稳。

布局像素按 `CellMetrics`（默认 8×16）换算成行列：向外取整且至少占一格，否则细边框
与小控件会消失。终端没有 DPI，非等宽缩放必然失真，这是字符界面的固有限制。

```rust
# #[cfg(feature = "ui-host")] {
use apex_components::Element;
use apex_terminal::{paint_ui, CellMetrics, ColorDepth, TerminalCanvas};

let mut canvas = TerminalCanvas::new(24, 80, 0xFF_FFFF, 0x000000, ColorDepth::TrueColor);
let stats = paint_ui(ui, &mut canvas, 0xFF_FFFF, 0x000000);
assert!(stats.nodes() > 0);
# }
```

该 feature 默认关闭：开启时 `apex-terminal` 才会依赖 `apex-components` 与 `apex-core`。

## 已知边界

- 未实现 DEC 原点模式（DECOM）；`CSI r` 设置滚动区，但原点始终跟随视口。
- 未支持 SGR 2/8/9（dim、conceal、strikethrough），`CellFlags` 只有 4 个标志位。
- 备用屏 `Grid` 的 scrollback 容量为 0；切回主屏通过 `invalidate` 整屏重绘。
- `PipeSession` 走匿名管道且丢弃 stderr，不是 PTY：子进程看不到 `isatty`，也没有窗口大小信号。
- `encode_key` 只覆盖 Ctrl 字母与基本键；`HostKey` 不含 Home/End/PageUp/PageDown。
- `Grid::search` 逐行线性扫描，未建索引；`ControlGate` 的会话缓冲是内存字符串，非真实 PTY 回放。
- `TerminalAccessibilityBridge::describe_focused_row` 只播报单行与退出码，未实现完整屏幕摘要。
