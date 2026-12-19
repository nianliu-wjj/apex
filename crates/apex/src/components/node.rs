//! 单一保留树的数据模型（见 `docs/apex-optimization-requirements.md` §2.3.4.1）。
//!
//! - [`RetainedNodeId`]：基于 `slotmap` 的代际安全身份，节点删除后旧 ID 永久失效；
//! - [`StableKey`]：固定种子 FNV-1a 64-bit 哈希，保证跨运行、跨帧确定性（禁用 `RandomState`）；
//! - [`Dirty`]：`LAYOUT | PAINT | A11Y` 脏标记，向祖先冒泡到最近布局边界停止；
//! - [`NodeState`]：焦点位、滚动偏移、无障碍 ID、面板状态与类型擦除组件局部存储（对齐 CPUI `ui.local`），
//!   全部跟 [`RetainedNodeId`] 走，移动节点零状态搬迁成本。

use std::any::Any;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use slotmap::DefaultKey;

/// 代际安全节点标识：节点 teardown 后旧 ID 永久失效，避免悬垂引用。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RetainedNodeId(pub(crate) DefaultKey);

impl RetainedNodeId {
    /// 转换为可用于无障碍树或调试日志的稳定 64 位整数。
    #[must_use]
    pub fn raw(self) -> u64 {
        slotmap::Key::data(&self.0).as_ffi()
    }
}

/// 确定性稳定键（FNV-1a 64-bit，无随机种子）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StableKey(u64);

impl StableKey {
    /// 从任意可哈希值构造跨运行确定的稳定键。
    #[must_use]
    pub fn new(value: impl Hash) -> Self {
        let mut hasher = Fnv1a64::new();
        value.hash(&mut hasher);
        Self(hasher.finish())
    }

    /// 原始 64 位键哈希值。
    #[must_use]
    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// 零依赖 FNV-1a 64-bit 哈希器，保证同一输入在不同进程/平台产出相同 [`StableKey`]。
struct Fnv1a64(u64);

impl Fnv1a64 {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0100_0000_01b3;

    const fn new() -> Self {
        Self(Self::OFFSET_BASIS)
    }
}

impl Hasher for Fnv1a64 {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 ^= u64::from(b);
            self.0 = self.0.wrapping_mul(Self::PRIME);
        }
    }
}

/// 脏标记位集合（`LAYOUT | PAINT | A11Y`），向上冒泡至最近布局边界。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Dirty(u8);

impl Dirty {
    /// 无脏标记。
    pub const NONE: Self = Self(0);
    /// 尺寸/间距/字号/子列表变化，需要重新布局。
    pub const LAYOUT: Self = Self(0b001);
    /// 视觉属性变化，仅需重绘。
    pub const PAINT: Self = Self(0b010);
    /// 语义标签/角色/状态变化，需要增量同步无障碍树。
    pub const A11Y: Self = Self(0b100);
    /// 全量脏。
    pub const ALL: Self = Self(0b111);

    /// 合并脏标记。
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// 原地并入脏标记。
    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    /// 是否包含指定脏位。
    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// 是否全净。
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// 清空全部脏标记。
    pub fn clear(&mut self) {
        self.0 = 0;
    }
}

/// 保留树节点类型标识（同 key 换 kind 时必须 teardown 后重建）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NodeKind {
    /// 布局容器（Row / Column / Stack）。
    Container,
    /// 静态文本节点。
    Text,
    /// 可交互按钮。
    Button,
    /// 文本输入框。
    TextInput,
    /// 立即式面板宿主节点（`ImmediatePanel` 嵌入点）。
    Panel,
    /// 自定义组件节点。
    Custom(&'static str),
}

/// 保留树节点不可变属性包（经 `Arc` 包装，支持 `Arc::ptr_eq` O(1) 快速放行）。
#[derive(Debug, Default, Clone, PartialEq)]
pub struct NodeProps {
    pub(crate) label: Arc<str>,
    pub(crate) focusable: bool,
    pub(crate) layout_boundary: bool,
    pub(crate) size_hint: Option<[f32; 2]>,
    pub(crate) visual_tag: u64,
}

impl NodeProps {
    /// 创建带标签的属性包。
    #[must_use]
    pub fn with_label(label: impl Into<Arc<str>>) -> Self {
        Self {
            label: label.into(),
            ..Self::default()
        }
    }

    /// 设置是否可聚焦。
    #[must_use]
    pub const fn with_focusable(mut self, focusable: bool) -> Self {
        self.focusable = focusable;
        self
    }

    /// 设置是否为布局边界。
    #[must_use]
    pub const fn with_layout_boundary(mut self, layout_boundary: bool) -> Self {
        self.layout_boundary = layout_boundary;
        self
    }

    /// 设置期望尺寸提示。
    #[must_use]
    pub const fn with_size_hint(mut self, size_hint: Option<[f32; 2]>) -> Self {
        self.size_hint = size_hint;
        self
    }

    /// 设置视觉签名哈希。
    #[must_use]
    pub const fn with_visual_tag(mut self, visual_tag: u64) -> Self {
        self.visual_tag = visual_tag;
        self
    }

    /// 显示文本或无障碍名称。
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// 是否可聚焦。
    #[must_use]
    pub const fn focusable(&self) -> bool {
        self.focusable
    }

    /// 是否作为布局边界。
    #[must_use]
    pub const fn layout_boundary(&self) -> bool {
        self.layout_boundary
    }

    /// 期望尺寸提示。
    #[must_use]
    pub const fn size_hint(&self) -> Option<[f32; 2]> {
        self.size_hint
    }

    /// 视觉签名哈希。
    #[must_use]
    pub const fn visual_tag(&self) -> u64 {
        self.visual_tag
    }

    /// 比较新旧属性，返回需要置位的脏标记（`Arc::ptr_eq` 命中直接返回 `Dirty::NONE`）。
    #[must_use]
    pub fn diff(old: &Arc<Self>, new: &Arc<Self>) -> Dirty {
        if Arc::ptr_eq(old, new) {
            return Dirty::NONE;
        }
        if old == new {
            return Dirty::NONE;
        }
        let mut dirty = Dirty::NONE;
        if old.size_hint != new.size_hint || old.layout_boundary != new.layout_boundary {
            dirty.insert(Dirty::LAYOUT);
        }
        if old.visual_tag != new.visual_tag || old.label != new.label {
            dirty.insert(Dirty::PAINT);
        }
        if old.label != new.label || old.focusable != new.focusable {
            dirty.insert(Dirty::A11Y);
        }
        dirty
    }
}

/// 随 [`RetainedNodeId`] 持久化的节点状态（移动节点时零搬迁，卸载即 Drop）。
#[derive(Debug, Default)]
pub struct NodeState {
    pub(crate) scroll_offset: [f32; 2],
    pub(crate) a11y_id: u64,
    /// 面板专用状态或类型擦除局部状态表（对齐 CPUI `ui.local::<T>`）。
    locals: HashMap<StableKey, LocalEntry>,
}

#[derive(Debug)]
struct LocalEntry {
    value: Box<dyn Any>,
    last_touched_frame: u64,
}

impl NodeState {
    /// 以指定无障碍 ID 初始化节点状态。
    #[must_use]
    pub fn with_a11y_id(a11y_id: u64) -> Self {
        Self {
            scroll_offset: [0.0; 2],
            a11y_id,
            locals: HashMap::new(),
        }
    }

    /// 访问或初始化类型擦除的组件私有状态（对齐 CPUI `ui.local::<T>(key, init)`）。
    ///
    /// 若同一 key 在不同帧被以不同类型访问，旧值会被安全替换而不 panic。
    pub fn local<T: 'static>(
        &mut self,
        key: StableKey,
        frame: u64,
        init: impl FnOnce() -> T,
    ) -> &mut T {
        use std::collections::hash_map::Entry;
        let entry = match self.locals.entry(key) {
            Entry::Occupied(mut occupied) => {
                if !occupied.get().value.is::<T>() {
                    occupied.insert(LocalEntry {
                        value: Box::new(init()),
                        last_touched_frame: frame,
                    });
                }
                occupied.into_mut()
            }
            Entry::Vacant(vacant) => vacant.insert(LocalEntry {
                value: Box::new(init()),
                last_touched_frame: frame,
            }),
        };
        entry.last_touched_frame = frame;
        // 上方分支已严格保证 entry.value 为类型 T。
        entry
            .value
            .downcast_mut::<T>()
            .unwrap_or_else(|| unreachable!("type verified above"))
    }

    /// 帧末清理超过 `grace_frames` 未被引用的局部状态（默认 1 帧宽限，见 §2.3.4.4）。
    pub fn gc_locals(&mut self, current_frame: u64, grace_frames: u64) -> usize {
        let before = self.locals.len();
        self.locals.retain(|_, entry| {
            current_frame.saturating_sub(entry.last_touched_frame) <= grace_frames
        });
        before.saturating_sub(self.locals.len())
    }

    /// 当前活跃私有状态槽数量。
    #[must_use]
    pub fn local_count(&self) -> usize {
        self.locals.len()
    }

    /// 节点滚动偏移 `[x, y]`。
    #[must_use]
    pub const fn scroll_offset(&self) -> [f32; 2] {
        self.scroll_offset
    }

    /// 设置节点滚动偏移。
    pub fn set_scroll_offset(&mut self, offset: [f32; 2]) {
        self.scroll_offset = offset;
    }

    /// 稳定的无障碍节点编号。
    #[must_use]
    pub const fn a11y_id(&self) -> u64 {
        self.a11y_id
    }
}

/// 保留树中的单个持久化节点。
#[derive(Debug)]
pub struct RetainedNode {
    pub(crate) key: Option<StableKey>,
    pub(crate) kind: NodeKind,
    pub(crate) props: Arc<NodeProps>,
    pub(crate) children: Vec<RetainedNodeId>,
    pub(crate) parent: Option<RetainedNodeId>,
    pub(crate) state: NodeState,
    pub(crate) dirty: Dirty,
}

impl RetainedNode {
    /// 可选稳定键。
    #[must_use]
    pub const fn key(&self) -> Option<StableKey> {
        self.key
    }

    /// 节点类型。
    #[must_use]
    pub const fn kind(&self) -> NodeKind {
        self.kind
    }

    /// 属性包只读引用。
    #[must_use]
    pub const fn props(&self) -> &Arc<NodeProps> {
        &self.props
    }

    /// 已挂载子节点列表。
    #[must_use]
    pub fn children(&self) -> &[RetainedNodeId] {
        &self.children
    }

    /// 父节点指针。
    #[must_use]
    pub const fn parent(&self) -> Option<RetainedNodeId> {
        self.parent
    }

    /// 持久节点状态只读引用。
    #[must_use]
    pub const fn state(&self) -> &NodeState {
        &self.state
    }

    /// 持久节点状态可变引用。
    pub fn state_mut(&mut self) -> &mut NodeState {
        &mut self.state
    }

    /// 当前脏标记。
    #[must_use]
    pub const fn dirty(&self) -> Dirty {
        self.dirty
    }
}

/// 每帧由作者代码产出的纯数据描述树（输入 [`crate::components::reconcile::RetainedTree::reconcile_children`]）。
#[derive(Debug, Clone)]
pub struct RetainedElement {
    pub(crate) key: Option<StableKey>,
    pub(crate) kind: NodeKind,
    pub(crate) props: Arc<NodeProps>,
    pub(crate) children: Vec<Self>,
}

impl RetainedElement {
    /// 创建无 key 描述节点。
    #[must_use]
    pub fn new(kind: NodeKind, props: Arc<NodeProps>) -> Self {
        Self {
            key: None,
            kind,
            props,
            children: Vec::new(),
        }
    }

    /// 绑定稳定 key。
    #[must_use]
    pub fn with_key(mut self, key: impl Hash) -> Self {
        self.key = Some(StableKey::new(key));
        self
    }

    /// 设置子节点列表。
    #[must_use]
    pub fn with_children(mut self, children: Vec<Self>) -> Self {
        self.children = children;
        self
    }
}
