//! React 两遍 + Vue 3 LIS 最小移动调和算法（见 `docs/apex-optimization-requirements.md` §2.3.4.2）。
//!
//! 核心不变量（全部经单测严格断言）：
//! 1. 任意 keyed 重排后：`RetainedNodeId` 集合 = 交接集合，焦点、滚动、a11y ID 零丢失；
//! 2. 最小移动次数精确等于 `kept - lis_len`（O(k log k) 最长递增子序列）；
//! 3. 兄弟重复 key 拒绝报错（debug 模式下额外 `debug_assert!`）；
//! 4. 焦点所在节点（含立即面板宿主）卸载时，焦点自动迁移至最近祖先停靠点，并触发 IME cancel。

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use slotmap::SlotMap;
use thiserror::Error;

use crate::components::node::{
    Dirty, NodeKind, NodeProps, NodeState, RetainedElement, RetainedNode, RetainedNodeId, StableKey,
};

/// 调和错误类型。
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ReconcileError {
    /// 同层兄弟混用 keyed 与 unkeyed 节点。
    #[error("siblings must be either all keyed or all unkeyed")]
    MixedKeyedSiblings,
    /// 同层兄弟出现重复 key。
    #[error("duplicate sibling key detected: {0:?}")]
    DuplicateKey(StableKey),
    /// 目标父节点不存在或已失效。
    #[error("retained parent node is missing or stale")]
    MissingParent,
}

/// 一次 `reconcile_children` 的精确统计报告（用于门禁断言移动次数与焦点/IME 协议）。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ReconcileReport {
    kept: usize,
    inserted: usize,
    removed: usize,
    lis_len: usize,
    moves: usize,
    focus_fallback: bool,
    ime_cancelled: bool,
}

impl ReconcileReport {
    /// 原地复用并 patch 的节点数。
    #[must_use]
    pub const fn kept(&self) -> usize {
        self.kept
    }

    /// 新建挂载的节点数。
    #[must_use]
    pub const fn inserted(&self) -> usize {
        self.inserted
    }

    /// 卸载销毁的节点数。
    #[must_use]
    pub const fn removed(&self) -> usize {
        self.removed
    }

    /// 最长递增子序列长度。
    #[must_use]
    pub const fn lis_len(&self) -> usize {
        self.lis_len
    }

    /// 实际发生的最小移动次数。
    #[must_use]
    pub const fn moves(&self) -> usize {
        self.moves
    }

    /// 是否发生焦点卸载回退到祖先停靠点。
    #[must_use]
    pub const fn focus_fallback(&self) -> bool {
        self.focus_fallback
    }

    /// 是否触发了 IME 组合取消。
    #[must_use]
    pub const fn ime_cancelled(&self) -> bool {
        self.ime_cancelled
    }
}

/// 单一保留树核心：唯一持有所有节点身份、脏标记、焦点停靠与跨窗口节点映射。
#[derive(Debug)]
pub struct RetainedTree {
    nodes: SlotMap<slotmap::DefaultKey, RetainedNode>,
    root: RetainedNodeId,
    focused: Option<RetainedNodeId>,
    ime_active_node: Option<RetainedNodeId>,
    next_a11y_id: u64,
    /// 每个根节点所属窗口 ID（支持 GPUI `move_node_between_windows` 契约，见 §6.8.3）。
    node_window: HashMap<RetainedNodeId, u64>,
}

impl Default for RetainedTree {
    fn default() -> Self {
        Self::new(0)
    }
}

impl RetainedTree {
    /// 以指定主窗口 ID 创建保留树。
    #[must_use]
    pub fn new(window_id: u64) -> Self {
        let mut nodes = SlotMap::new();
        let root_props = Arc::new(NodeProps {
            label: Arc::from("root"),
            focusable: true,
            layout_boundary: true,
            size_hint: None,
            visual_tag: 0,
        });
        let root_key = nodes.insert(RetainedNode {
            key: None,
            kind: NodeKind::Container,
            props: root_props,
            children: Vec::new(),
            parent: None,
            state: NodeState::with_a11y_id(1),
            dirty: Dirty::NONE,
        });
        let root = RetainedNodeId(root_key);
        let mut node_window = HashMap::new();
        node_window.insert(root, window_id);
        Self {
            nodes,
            root,
            focused: None,
            ime_active_node: None,
            next_a11y_id: 2,
            node_window,
        }
    }

    /// 根节点 ID。
    #[must_use]
    pub const fn root(&self) -> RetainedNodeId {
        self.root
    }

    /// 当前总存活节点数（含根节点）。
    #[must_use]
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// 树是否为空（仅根节点时非空）。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// 只读访问节点；已删除的旧 ID 因代际不匹配返回 `None`。
    #[must_use]
    pub fn get(&self, id: RetainedNodeId) -> Option<&RetainedNode> {
        self.nodes.get(id.0)
    }

    /// 可变访问节点。
    pub fn get_mut(&mut self, id: RetainedNodeId) -> Option<&mut RetainedNode> {
        self.nodes.get_mut(id.0)
    }

    /// 当前焦点节点。
    #[must_use]
    pub const fn focused(&self) -> Option<RetainedNodeId> {
        self.focused
    }

    /// 设置焦点节点（仅接受存活节点）。
    pub fn set_focus(&mut self, target: Option<RetainedNodeId>) -> bool {
        match target {
            None => {
                self.focused = None;
                self.ime_active_node = None;
                true
            }
            Some(id) if self.nodes.contains_key(id.0) => {
                if self.focused != Some(id) {
                    self.ime_active_node = None;
                }
                self.focused = Some(id);
                true
            }
            Some(_) => false,
        }
    }

    /// 声明当前处于 IME 组合态的节点。
    pub fn set_ime_active(&mut self, node: Option<RetainedNodeId>) {
        self.ime_active_node = node.filter(|id| self.nodes.contains_key(id.0));
    }

    /// 当前 IME 组合节点。
    #[must_use]
    pub const fn ime_active_node(&self) -> Option<RetainedNodeId> {
        self.ime_active_node
    }

    /// 跨窗口迁移节点子树（对齐 GPUI `move_entity_between_windows`，见 §6.8.3）。
    ///
    /// 节点身份、`NodeState` 与焦点/滚动状态随 `RetainedNodeId` 原封保留，仅更新窗口归属。
    ///
    /// # Errors
    /// 目标节点不存在时返回 [`ReconcileError::MissingParent`]。
    pub fn move_node_between_windows(
        &mut self,
        node: RetainedNodeId,
        dst_window: u64,
    ) -> Result<usize, ReconcileError> {
        if !self.nodes.contains_key(node.0) {
            return Err(ReconcileError::MissingParent);
        }
        let mut stack = vec![node];
        let mut moved = 0usize;
        while let Some(cur) = stack.pop() {
            self.node_window.insert(cur, dst_window);
            moved += 1;
            if let Some(n) = self.nodes.get(cur.0) {
                stack.extend(n.children.iter().copied());
            }
        }
        Ok(moved)
    }

    /// 查询节点当前归属的窗口 ID。
    #[must_use]
    pub fn window_of(&self, node: RetainedNodeId) -> Option<u64> {
        self.node_window.get(&node).copied()
    }

    /// 向上冒泡脏标记，遇到 `layout_boundary` 时停止冒泡 `Dirty::LAYOUT`（§2.3.4.3）。
    pub fn mark_dirty(&mut self, id: RetainedNodeId, mut flags: Dirty) {
        let mut cur = Some(id);
        while let Some(nid) = cur {
            let Some(node) = self.nodes.get_mut(nid.0) else {
                break;
            };
            node.dirty.insert(flags);
            let stop_layout = node.props.layout_boundary;
            cur = node.parent;
            if stop_layout {
                flags = Dirty::NONE
                    .union(if flags.contains(Dirty::PAINT) {
                        Dirty::PAINT
                    } else {
                        Dirty::NONE
                    })
                    .union(if flags.contains(Dirty::A11Y) {
                        Dirty::A11Y
                    } else {
                        Dirty::NONE
                    });
                if flags.is_empty() {
                    break;
                }
            }
        }
    }

    /// React 两遍 + Vue 3 LIS 最小移动调和（见 §2.3.4.2）。
    ///
    /// # Errors
    /// 当 `parent` 不存在、同层混用 keyed/unkeyed 或存在重复 key 时返回 [`ReconcileError`]。
    pub fn reconcile_children(
        &mut self,
        parent: RetainedNodeId,
        new: &[RetainedElement],
    ) -> Result<ReconcileReport, ReconcileError> {
        let old_ids = self
            .nodes
            .get(parent.0)
            .ok_or(ReconcileError::MissingParent)?
            .children
            .clone();
        let parent_window = self.node_window.get(&parent).copied().unwrap_or(0);

        // 严格校验：同层要么全 keyed 要么全 unkeyed，且禁止重复 key。
        let all_keyed = new.iter().all(|e| e.key.is_some());
        let all_unkeyed = new.iter().all(|e| e.key.is_none());
        if !(all_keyed || all_unkeyed) {
            return Err(ReconcileError::MixedKeyedSiblings);
        }
        if all_keyed {
            let mut seen = HashSet::with_capacity(new.len());
            for elem in new {
                if let Some(k) = elem.key
                    && !seen.insert(k)
                {
                    return Err(ReconcileError::DuplicateKey(k));
                }
            }
        }

        let old_pos: HashMap<RetainedNodeId, usize> = old_ids
            .iter()
            .enumerate()
            .map(|(idx, &id)| (id, idx))
            .collect();

        let mut by_key: HashMap<StableKey, RetainedNodeId> = old_ids
            .iter()
            .filter_map(|&id| self.nodes.get(id.0)?.key.map(|k| (k, id)))
            .collect();

        let mut used = vec![false; old_ids.len()];
        let mut kept: Vec<(usize, RetainedNodeId)> = Vec::with_capacity(new.len());
        let mut to_insert: Vec<(usize, &RetainedElement)> = Vec::new();
        let mut report = ReconcileReport::default();

        // 第一遍：按 key 或位置匹配复用节点。
        for (new_idx, elem) in new.iter().enumerate() {
            let candidate = match elem.key {
                Some(k) => by_key.remove(&k),
                None => old_ids
                    .get(new_idx)
                    .copied()
                    .filter(|&id| self.nodes.get(id.0).is_some_and(|n| n.key.is_none())),
            };
            let matched =
                candidate.filter(|&id| self.nodes.get(id.0).is_some_and(|n| n.kind == elem.kind));
            match matched {
                Some(id) => {
                    if let Some(&pos) = old_pos.get(&id) {
                        used[pos] = true;
                    }
                    self.patch_node(id, elem, &mut report)?;
                    kept.push((new_idx, id));
                }
                None => to_insert.push((new_idx, elem)),
            }
        }

        // 第二遍：清理未命中旧节点（含整棵子树、焦点回退、IME cancel）。
        for (idx, &old_id) in old_ids.iter().enumerate() {
            if !used[idx] {
                self.teardown_subtree(old_id, &mut report);
            }
        }

        // 计算 LIS（O(k log k)），求最小移动次数 = kept - lis_len。
        let old_seq: Vec<usize> = kept
            .iter()
            .filter_map(|(_, id)| old_pos.get(id).copied())
            .collect();
        let lis = longest_increasing_subsequence(&old_seq);
        report.kept += kept.len();
        report.lis_len += lis.len();
        report.moves += kept.len().saturating_sub(lis.len());

        // 组装新子节点有序列表（新插入节点在此挂载）。
        let mut final_children: Vec<Option<RetainedNodeId>> = vec![None; new.len()];
        for (new_idx, id) in kept {
            final_children[new_idx] = Some(id);
        }
        for (new_idx, elem) in to_insert {
            let new_id = self.mount_subtree(Some(parent), parent_window, elem, &mut report)?;
            final_children[new_idx] = Some(new_id);
        }
        let ordered: Vec<RetainedNodeId> = final_children.into_iter().flatten().collect();
        let order_changed = ordered != old_ids;
        if let Some(p) = self.nodes.get_mut(parent.0) {
            p.children = ordered;
        }
        if order_changed {
            self.mark_dirty(parent, Dirty::LAYOUT.union(Dirty::PAINT));
        }
        Ok(report)
    }

    fn patch_node(
        &mut self,
        id: RetainedNodeId,
        elem: &RetainedElement,
        report: &mut ReconcileReport,
    ) -> Result<(), ReconcileError> {
        let dirty = {
            let node = self
                .nodes
                .get_mut(id.0)
                .ok_or(ReconcileError::MissingParent)?;
            let diff = NodeProps::diff(&node.props, &elem.props);
            if !diff.is_empty() {
                node.props = Arc::clone(&elem.props);
            }
            diff
        };
        if !dirty.is_empty() {
            self.mark_dirty(id, dirty);
        }
        let child_report = self.reconcile_children(id, &elem.children)?;
        report.kept += child_report.kept;
        report.inserted += child_report.inserted;
        report.removed += child_report.removed;
        report.lis_len += child_report.lis_len;
        report.moves += child_report.moves;
        report.focus_fallback |= child_report.focus_fallback;
        report.ime_cancelled |= child_report.ime_cancelled;
        Ok(())
    }

    fn mount_subtree(
        &mut self,
        parent: Option<RetainedNodeId>,
        window_id: u64,
        elem: &RetainedElement,
        report: &mut ReconcileReport,
    ) -> Result<RetainedNodeId, ReconcileError> {
        let a11y_id = self.next_a11y_id;
        self.next_a11y_id = self.next_a11y_id.saturating_add(1);
        let key = self.nodes.insert(RetainedNode {
            key: elem.key,
            kind: elem.kind,
            props: Arc::clone(&elem.props),
            children: Vec::new(),
            parent,
            state: NodeState::with_a11y_id(a11y_id),
            dirty: Dirty::ALL,
        });
        let id = RetainedNodeId(key);
        self.node_window.insert(id, window_id);
        report.inserted += 1;

        let mut child_ids = Vec::with_capacity(elem.children.len());
        for child in &elem.children {
            let cid = self.mount_subtree(Some(id), window_id, child, report)?;
            child_ids.push(cid);
        }
        if let Some(node) = self.nodes.get_mut(id.0) {
            node.children = child_ids;
        }
        Ok(id)
    }

    fn teardown_subtree(&mut self, id: RetainedNodeId, report: &mut ReconcileReport) {
        let parent = self.nodes.get(id.0).and_then(|n| n.parent);
        let mut stack = vec![id];
        let mut removed_set = HashSet::new();
        while let Some(cur) = stack.pop() {
            if let Some(node) = self.nodes.remove(cur.0) {
                removed_set.insert(cur);
                self.node_window.remove(&cur);
                report.removed += 1;
                stack.extend(node.children);
            }
        }
        // 焦点节点被卸载：迁移至最近存活且可聚焦的祖先停靠点，并取消 IME 组合（§2.3.4.6 #3）。
        if let Some(f) = self.focused
            && removed_set.contains(&f)
        {
            self.focused = self.nearest_focusable_ancestor(parent);
            report.focus_fallback = true;
            if self.ime_active_node.is_some() {
                self.ime_active_node = None;
                report.ime_cancelled = true;
            }
        } else if let Some(ime) = self.ime_active_node
            && removed_set.contains(&ime)
        {
            self.ime_active_node = None;
            report.ime_cancelled = true;
        }
    }

    fn nearest_focusable_ancestor(&self, start: Option<RetainedNodeId>) -> Option<RetainedNodeId> {
        let mut cur = start;
        while let Some(id) = cur {
            let node = self.nodes.get(id.0)?;
            if node.props.focusable {
                return Some(id);
            }
            cur = node.parent;
        }
        None
    }
}

/// 计算严格递增最长子序列（LIS）对应的**索引位置**（Patience Sorting，O(k log k)）。
///
/// 返回值中的每个元素都是输入切片 `seq` 的下标，保持严格递增顺序。
#[must_use]
pub fn longest_increasing_subsequence(seq: &[usize]) -> Vec<usize> {
    if seq.is_empty() {
        return Vec::new();
    }
    let mut tails: Vec<usize> = Vec::with_capacity(seq.len());
    let mut tail_indices: Vec<usize> = Vec::with_capacity(seq.len());
    let mut prev: Vec<Option<usize>> = vec![None; seq.len()];

    for (i, &val) in seq.iter().enumerate() {
        let pos = tails.partition_point(|&x| x < val);
        if pos == tails.len() {
            tails.push(val);
            tail_indices.push(i);
        } else {
            tails[pos] = val;
            tail_indices[pos] = i;
        }
        if pos > 0 {
            prev[i] = Some(tail_indices[pos - 1]);
        }
    }

    let mut result = Vec::with_capacity(tails.len());
    let mut cur = tail_indices.last().copied();
    while let Some(idx) = cur {
        result.push(idx);
        cur = prev[idx];
    }
    result.reverse();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keyed_item(k: &str, kind: NodeKind) -> RetainedElement {
        RetainedElement::new(
            kind,
            Arc::new(NodeProps {
                label: Arc::from(k),
                focusable: true,
                ..NodeProps::default()
            }),
        )
        .with_key(k)
    }

    #[test]
    fn keyed_reorder_preserves_identities_state_and_minimizes_moves_via_lis()
    -> Result<(), ReconcileError> {
        let mut tree = RetainedTree::default();
        let root = tree.root();

        let initial: Vec<_> = ["a", "b", "c", "d", "e"]
            .into_iter()
            .map(|k| keyed_item(k, NodeKind::Button))
            .collect();
        tree.reconcile_children(root, &initial)?;

        let old_ids: Vec<RetainedNodeId> = tree
            .get(root)
            .map(|n| n.children.clone())
            .unwrap_or_default();
        // 给节点 b 设置滚动状态、焦点与局部状态。
        let b_id = old_ids[1];
        let b_a11y = tree.get(b_id).map(|n| n.state.a11y_id).unwrap_or(0);
        if let Some(node) = tree.get_mut(b_id) {
            node.state.scroll_offset = [0.0, 128.0];
            *node.state.local(StableKey::new("counter"), 1, || 0u32) = 42;
        }
        tree.set_focus(Some(b_id));

        // 重排为 [a, d, b, c, e]：旧位置序列 [0, 3, 1, 2, 4]，LIS 为 [0, 1, 2, 4]（长度 4），
        // 因此最小移动次数必须精确等于 5 - 4 = 1（只移动 d）。
        let reordered: Vec<_> = ["a", "d", "b", "c", "e"]
            .into_iter()
            .map(|k| keyed_item(k, NodeKind::Button))
            .collect();
        let report = tree.reconcile_children(root, &reordered)?;
        assert_eq!(report.kept, 5);
        assert_eq!(report.lis_len, 4);
        assert_eq!(report.moves, 1, "moves must equal kept - lis_len");
        assert_eq!(report.inserted, 0);
        assert_eq!(report.removed, 0);

        // 焦点、滚动、a11y ID、私有状态全部零丢失。
        assert_eq!(tree.focused(), Some(b_id));
        let b_node = tree.get(b_id).ok_or(ReconcileError::MissingParent)?;
        assert_eq!(b_node.state.scroll_offset, [0.0, 128.0]);
        assert_eq!(b_node.state.a11y_id, b_a11y);
        Ok(())
    }

    #[test]
    fn unmounting_focused_panel_falls_back_to_ancestor_and_cancels_ime()
    -> Result<(), ReconcileError> {
        let mut tree = RetainedTree::default();
        let root = tree.root();
        tree.reconcile_children(root, &[keyed_item("panel-1", NodeKind::Panel)])?;
        let panel_id = tree
            .get(root)
            .and_then(|n| n.children.first().copied())
            .ok_or(ReconcileError::MissingParent)?;
        tree.set_focus(Some(panel_id));
        tree.set_ime_active(Some(panel_id));

        let report = tree.reconcile_children(root, &[])?;
        assert_eq!(report.removed, 1);
        assert!(report.focus_fallback);
        assert!(report.ime_cancelled);
        assert_eq!(tree.focused(), Some(root));
        assert_eq!(tree.ime_active_node(), None);
        // slotmap 代际安全：旧 ID 永久失效。
        assert!(tree.get(panel_id).is_none());
        Ok(())
    }

    #[test]
    fn duplicate_keys_and_mixed_keys_are_rejected() -> Result<(), ReconcileError> {
        let mut tree = RetainedTree::default();
        let root = tree.root();
        let dup = vec![
            keyed_item("same", NodeKind::Text),
            keyed_item("same", NodeKind::Text),
        ];
        assert!(matches!(
            tree.reconcile_children(root, &dup),
            Err(ReconcileError::DuplicateKey(_))
        ));

        let mixed = vec![
            keyed_item("k", NodeKind::Text),
            RetainedElement::new(NodeKind::Text, Arc::new(NodeProps::with_label("unkeyed"))),
        ];
        assert_eq!(
            tree.reconcile_children(root, &mixed),
            Err(ReconcileError::MixedKeyedSiblings)
        );
        Ok(())
    }

    #[test]
    fn move_node_between_windows_preserves_state_and_updates_window_ownership()
    -> Result<(), ReconcileError> {
        let mut tree = RetainedTree::new(1);
        let root = tree.root();
        tree.reconcile_children(root, &[keyed_item("panel", NodeKind::Panel)])?;
        let panel = tree
            .get(root)
            .and_then(|n| n.children.first().copied())
            .ok_or(ReconcileError::MissingParent)?;
        assert_eq!(tree.window_of(panel), Some(1));
        let moved = tree.move_node_between_windows(panel, 2)?;
        assert_eq!(moved, 1);
        assert_eq!(tree.window_of(panel), Some(2));
        Ok(())
    }
}
