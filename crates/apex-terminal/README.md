# apex-terminal

高性能原生终端模拟器内核：紧凑 12 字节 `Cell` + 稀疏扩展旁表、有界环形 Scrollback、备用缓冲（Alt Screen）、表驱动 VT/ANSI 解析器、脏行合并、键鼠输入编码器与 IME 覆盖层。

## 模块职责

- **终端颜色**：解析标准/高亮 ANSI 色、256 色索引和 24 位 RGB（分号或冒号写法）；直接复用单元格的 RGBA 字段，不增大单元格。

- **12 字节 `#[repr(C)] Cell`**：在 3 × `u32` 内紧密打包 Unicode 码点、显示宽度（支持 CJK 宽字符）、稀疏旁表标记与 Bold/Italic/Underline/Inverse 属性（编译期断言 `size_of::<Cell>() == 12`），适合 GPU 实例化一次合批上传。
- **稀疏扩展旁表（`ExtendedCell`）**：将多码点组合字素和 OSC-8 超链接移出热路径矩阵。
- **有界 `CircularList<T>`**：$O(1)$ 追加与驱逐的环形滚动历史；备用缓冲（`CSI ?1049h/l`）不保留 scrollback 并自动恢复主屏光标。
- **脏行合并（`DirtyRows`）**：将帧内多次屏幕变更合并为 `[min_row..=max_row]` 脏区间。
- **输入编码与 IME 隔离**：独立 `encode_key` / `encode_mouse_sgr` 编解码以及不污染单元格的 `TerminalImeOverlay`。

## 快速使用

```rust
use apex_terminal::{TerminalKey, TerminalModel, encode_key};

let mut term = TerminalModel::new(24, 80, 10_000);
term.feed(b"\x1b[1;32mApex\x1b[0m Terminal\r\n");
assert_eq!(term.active_grid().row_text(0), "Apex Terminal");
assert_eq!(encode_key(TerminalKey::Char('c'), true, false, false), vec![3]);
```

## 测试验证

```sh
cargo test -p apex-terminal --all-targets --all-features
cargo clippy -p apex-terminal --all-targets --all-features -- -D warnings
```
