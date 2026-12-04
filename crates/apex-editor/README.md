# apex-editor

面向大文档与代码编辑器的高性能文本编辑内核，提供持久化写时复制 `Rope`、不可变 `EditorState`、`ChangeSet` 坐标映射、装饰集合、多光标选区、逆操作撤销/重做、IME 组合隔离与百万行虚拟视口。

## 模块职责

- **`Rope`**：4 KiB 分块 `Arc<Chunk>` 写时复制结构 + 字节/换行前缀和索引；打开 100 万行文本仅需一次线性切分，局部编辑共享未改动块，行号↔字节互转均为 $O(\log n)$。
- **`ChangeSet`**：有序无重叠替换集合，提供 `apply`、`map_pos(pos, MapAssoc)`、`invert`（逆变更）与 `compose`（组合）。
- **`DecorationSet`**：文档坐标级语法高亮/诊断/搜索高亮集合，独立于文本存储并随任意 `ChangeSet` 自动重映射坐标。
- **`EditorState` & `Transaction`**：不可变文档事务、多光标同步编辑（`insert_at_cursors`）、有界逆步撤销/重做栈以及不污染模型的 `ImeComposition` 预编辑覆盖层。
- **`EditorViewport`**：复用 `apex-virtual::SizeTable` 管理百万行折行高度与滚动锚定。

## 快速使用

```rust
use apex_editor::{EditorState, Selection, SelectionRange};

fn main() -> Result<(), apex_editor::EditorError> {
    let state = EditorState::new("hello world")
        .with_selection(Selection::single(SelectionRange::caret(5)));
    let next = state.insert_at_cursors(", Apex")?;
    assert_eq!(next.doc().to_string_owned(), "hello, Apex world");
    let undone = next.undo()?.expect("undo step");
    assert_eq!(undone.doc().to_string_owned(), "hello world");
    Ok(())
}
```

## 实际效果

- 集成测试实测创建、打开、在第 50 万行写入并虚拟滚动 1,000,000 行文档，仅挂载视口内 < 40 行，且上方行增高时视口锚定零漂移。
- 多光标插入同步映射语法装饰区间，IME 预编辑不会写入文档模型。

## 测试验证

```sh
cargo test -p apex-editor --all-targets --all-features
cargo clippy -p apex-editor --all-targets --all-features -- -D warnings
```
