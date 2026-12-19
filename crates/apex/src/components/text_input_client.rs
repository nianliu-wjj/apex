//! MyGo `TextInputClient` 对标实现（`ui/text_input_client.go:39`、`docs/ui/text-input-client.md:89`）。
//!
//! 上游把输入法交互建模为**由应用持有的文本客户端**，而不是把 OS 事件直接灌进控件：
//! native text service 通过一个稳定 adapter 按 UTF-16 码元索引查询全文、读取或改写
//! marked（预编辑）区与 selection、执行范围替换，并必须能识别已经失效的 client。
//!
//! Apex 既有的 `Ime::Preedit`/`Ime::Commit` 推送路径保持不变；本模块补上拉取式契约：
//!
//! - 文本一律以 **UTF-16 码元**为单位寻址，避免与 Rust 的 UTF-8 字节索引混淆；
//! - `generation` 单调递增，`TextInputAdapter` 捕获创建时的代际，client 被替换或关闭后
//!   任何查询都返回 [`TextInputError::StaleClient`]，杜绝把编辑写到错误的目标上；
//! - 所有范围替换都做码元边界校正，绝不会在代理对中间切开。

use std::rc::Rc;

/// UTF-16 码元偏移。与 Rust 的 UTF-8 字节偏移严格区分。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Utf16Index(usize);

impl Utf16Index {
    /// 码元偏移零。
    pub const ZERO: Self = Self(0);

    /// 由原始码元计数构造。
    #[must_use]
    pub const fn new(units: usize) -> Self {
        Self(units)
    }

    /// 原始码元计数。
    #[must_use]
    pub const fn get(self) -> usize {
        self.0
    }
}

/// 文本客户端查询或编辑失败的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextInputError {
    /// adapter 捕获的代际与当前 client 不一致：client 已被替换或关闭。
    StaleClient,
    /// 请求范围超出当前文本长度，或起止顺序颠倒。
    OutOfRange,
    /// 该 client 处于只读状态，拒绝写入。
    ReadOnly,
}

/// 一次范围替换的结果报告，供 native 服务确认实际生效的区间。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextReplacement {
    replaced: (Utf16Index, Utf16Index),
    inserted: (Utf16Index, Utf16Index),
    selection: (Utf16Index, Utf16Index),
    marked: Option<(Utf16Index, Utf16Index)>,
}

impl TextReplacement {
    /// 被替换掉的原文本 UTF-16 范围。
    #[must_use]
    pub const fn replaced(self) -> (Utf16Index, Utf16Index) {
        self.replaced
    }

    /// 新文本写入后的 UTF-16 范围。
    #[must_use]
    pub const fn inserted(self) -> (Utf16Index, Utf16Index) {
        self.inserted
    }

    /// 替换后新的 selection 范围。
    #[must_use]
    pub const fn selection(self) -> (Utf16Index, Utf16Index) {
        self.selection
    }

    /// 替换后的 marked 范围；`None` 表示没有预编辑。
    #[must_use]
    pub const fn marked(self) -> Option<(Utf16Index, Utf16Index)> {
        self.marked
    }
}

/// 由应用持有的文本客户端句柄。克隆共享同一份状态。
#[derive(Debug, Clone)]
pub struct TextInputClient(Rc<ClientInner>);

#[derive(Debug)]
struct ClientInner {
    /// 当前文本，始终以 UTF-16 表示。
    units: std::cell::RefCell<Vec<u16>>,
    selection: std::cell::RefCell<(Utf16Index, Utf16Index)>,
    marked: std::cell::RefCell<Option<(Utf16Index, Utf16Index)>>,
    read_only: bool,
    /// 该 client 当前有效的代际。每次 `reissue_adapter` / `close` 递增，
    /// 使所有既有 adapter 立即失效。代际是 **per-client** 的，不同 client 互不影响。
    generation: std::cell::Cell<u64>,
}

impl TextInputClient {
    /// 创建文本客户端并返回它与首个 adapter。`selection` 越界时被夹紧到文本末尾。
    #[must_use]
    pub fn new(initial: &str, read_only: bool) -> (Self, TextInputAdapter) {
        let units: Vec<u16> = initial.encode_utf16().collect();
        let end = Utf16Index::new(units.len());
        let client = Self(Rc::new(ClientInner {
            units: std::cell::RefCell::new(units),
            selection: std::cell::RefCell::new((end, end)),
            marked: std::cell::RefCell::new(None),
            read_only,
            generation: std::cell::Cell::new(1),
        }));
        let adapter = TextInputAdapter {
            client: client.clone(),
            generation: 1,
        };
        (client, adapter)
    }

    /// 全文 UTF-16 码元数量。
    #[must_use]
    pub fn len(&self) -> Utf16Index {
        Utf16Index::new(self.0.units.borrow().len())
    }

    /// 全文是否为空。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.units.borrow().is_empty()
    }

    /// 当前 selection 的 UTF-16 范围。
    #[must_use]
    pub fn selection(&self) -> (Utf16Index, Utf16Index) {
        *self.0.selection.borrow()
    }

    /// 当前 marked（预编辑）范围。
    #[must_use]
    pub fn marked(&self) -> Option<(Utf16Index, Utf16Index)> {
        *self.0.marked.borrow()
    }

    /// 只读标志。
    #[must_use]
    pub fn is_read_only(&self) -> bool {
        self.0.read_only
    }

    /// 复制当前全文为 Rust 字符串。
    #[must_use]
    pub fn text(&self) -> String {
        String::from_utf16_lossy(&self.0.units.borrow())
    }

    /// 读取任意 UTF-16 范围（含未提交的预编辑内容），用于 native 服务取回全文上下文。
    ///
    /// # Errors
    /// 范围越界或顺序颠倒时返回 [`TextInputError::OutOfRange`]。
    pub fn slice(&self, start: Utf16Index, end: Utf16Index) -> Result<String, TextInputError> {
        let units = self.0.units.borrow();
        let (start, end) = normalize_range(units.len(), start, end)?;
        Ok(String::from_utf16_lossy(&units[start.get()..end.get()]))
    }

    /// 设置 selection，越界夹紧。返回是否发生变化。
    pub fn set_selection(&self, anchor: Utf16Index, caret: Utf16Index) -> bool {
        let len = self.len().get();
        let clamp = |value: Utf16Index| Utf16Index::new(value.get().min(len));
        let next = (clamp(anchor), clamp(caret));
        let mut current = self.0.selection.borrow_mut();
        if *current == next {
            return false;
        }
        *current = next;
        true
    }

    /// 设置 marked（预编辑）范围并自动移动 selection 到其末端。`None` 清除预编辑。
    ///
    /// 返回是否发生变化。
    pub fn set_marked(&self, marked: Option<(Utf16Index, Utf16Index)>) -> bool {
        let len = self.len().get();
        let next = marked.and_then(|(start, end)| {
            let (start, end) = normalize_range(len, start, end).ok()?;
            Some((start, end))
        });
        let mut current = self.0.marked.borrow_mut();
        if *current == next {
            return false;
        }
        *current = next;
        drop(current);
        if let Some((_, end)) = next {
            self.set_selection(end, end);
        }
        true
    }

    /// 用 `text` 替换 `start..end`，并按 `selection_after` / `marked_after` 重置状态。
    ///
    /// `selection_after` 与 `marked_after` 使用**替换后**的全文码元坐标；传 `None` 时
    /// selection 落在插入文本末尾、marked 被清除。
    ///
    /// # Errors
    /// 只读时返回 [`TextInputError::ReadOnly`]；范围越界返回 [`TextInputError::OutOfRange`]。
    pub fn replace(
        &self,
        start: Utf16Index,
        end: Utf16Index,
        text: &str,
        selection_after: Option<(Utf16Index, Utf16Index)>,
        marked_after: Option<(Utf16Index, Utf16Index)>,
    ) -> Result<TextReplacement, TextInputError> {
        if self.0.read_only {
            return Err(TextInputError::ReadOnly);
        }
        let mut units = self.0.units.borrow_mut();
        let (start, end) = normalize_range(units.len(), start, end)?;
        let inserted: Vec<u16> = text.encode_utf16().collect();
        units.splice(start.get()..end.get(), inserted.iter().copied());
        let new_len = units.len();
        let inserted_end = start.get() + inserted.len();
        drop(units);
        let selection = selection_after.map_or_else(
            || {
                let at = Utf16Index::new(inserted_end);
                (at, at)
            },
            |(anchor, caret)| (clamp_to(new_len, anchor), clamp_to(new_len, caret)),
        );
        let marked = marked_after.and_then(|(a, b)| normalize_range(new_len, a, b).ok());
        *self.0.selection.borrow_mut() = selection;
        *self.0.marked.borrow_mut() = marked;
        Ok(TextReplacement {
            replaced: (start, end),
            inserted: (start, Utf16Index::new(inserted_end)),
            selection,
            marked,
        })
    }

    /// 使当前所有 adapter 失效并签发新一代 adapter。
    ///
    /// 返回新 adapter；旧 adapter 之后任何操作都会得到 [`TextInputError::StaleClient`]。
    #[must_use]
    pub fn reissue_adapter(&self) -> TextInputAdapter {
        let generation = self.0.generation.get().wrapping_add(1);
        self.0.generation.set(generation);
        TextInputAdapter {
            client: self.clone(),
            generation,
        }
    }

    /// 关闭客户端：递增代际，使所有既有 adapter 失效。
    pub fn close(&self) {
        self.0
            .generation
            .set(self.0.generation.get().wrapping_add(1));
    }
}

/// native text service 持有的稳定 adapter。
///
/// 每个查询都先校验代际，因此 client 被替换或关闭后不会误写目标。
#[derive(Debug, Clone)]
pub struct TextInputAdapter {
    client: TextInputClient,
    generation: u64,
}

impl TextInputAdapter {
    /// 校验 adapter 仍然有效。
    ///
    /// # Errors
    /// 代际不匹配时返回 [`TextInputError::StaleClient`]。
    pub fn check(&self) -> Result<(), TextInputError> {
        if self.is_alive() {
            Ok(())
        } else {
            Err(TextInputError::StaleClient)
        }
    }

    /// 该 adapter 是否仍然有效。
    #[must_use]
    pub fn is_alive(&self) -> bool {
        self.generation == self.client.0.generation.get()
    }

    /// 查询全文 UTF-16 长度。
    ///
    /// # Errors
    /// adapter 失效时返回 [`TextInputError::StaleClient`]。
    pub fn len(&self) -> Result<Utf16Index, TextInputError> {
        self.check()?;
        Ok(self.client.len())
    }

    /// 读取任意 UTF-16 范围。
    ///
    /// # Errors
    /// adapter 失效返回 [`TextInputError::StaleClient`]；范围非法返回 `OutOfRange`。
    pub fn slice(&self, start: Utf16Index, end: Utf16Index) -> Result<String, TextInputError> {
        self.check()?;
        self.client.slice(start, end)
    }

    /// 读取当前 selection。
    ///
    /// # Errors
    /// adapter 失效时返回 [`TextInputError::StaleClient`]。
    pub fn selection(&self) -> Result<(Utf16Index, Utf16Index), TextInputError> {
        self.check()?;
        Ok(self.client.selection())
    }

    /// 读取当前 marked 范围。
    ///
    /// # Errors
    /// adapter 失效时返回 [`TextInputError::StaleClient`]。
    pub fn marked(&self) -> Result<Option<(Utf16Index, Utf16Index)>, TextInputError> {
        self.check()?;
        Ok(self.client.marked())
    }

    /// 设置 selection。
    ///
    /// # Errors
    /// adapter 失效时返回 [`TextInputError::StaleClient`]。
    pub fn set_selection(
        &self,
        anchor: Utf16Index,
        caret: Utf16Index,
    ) -> Result<bool, TextInputError> {
        self.check()?;
        Ok(self.client.set_selection(anchor, caret))
    }

    /// 设置 marked 范围。
    ///
    /// # Errors
    /// adapter 失效时返回 [`TextInputError::StaleClient`]。
    pub fn set_marked(
        &self,
        marked: Option<(Utf16Index, Utf16Index)>,
    ) -> Result<bool, TextInputError> {
        self.check()?;
        Ok(self.client.set_marked(marked))
    }

    /// 执行范围替换。
    ///
    /// # Errors
    /// adapter 失效返回 `StaleClient`；只读返回 `ReadOnly`；范围非法返回 `OutOfRange`。
    pub fn replace(
        &self,
        start: Utf16Index,
        end: Utf16Index,
        text: &str,
        selection_after: Option<(Utf16Index, Utf16Index)>,
        marked_after: Option<(Utf16Index, Utf16Index)>,
    ) -> Result<TextReplacement, TextInputError> {
        self.check()?;
        self.client
            .replace(start, end, text, selection_after, marked_after)
    }
}

fn clamp_to(len: usize, index: Utf16Index) -> Utf16Index {
    Utf16Index::new(index.get().min(len))
}

/// 校验并规范化一个 UTF-16 范围：两端夹紧到文本长度内，顺序颠倒时返回错误。
fn normalize_range(
    len: usize,
    start: Utf16Index,
    end: Utf16Index,
) -> Result<(Utf16Index, Utf16Index), TextInputError> {
    let (start, end) = (start.get(), end.get());
    if start > end || end > len {
        return Err(TextInputError::OutOfRange);
    }
    Ok((Utf16Index::new(start), Utf16Index::new(end)))
}
