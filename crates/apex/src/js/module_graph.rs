//! NSH `nsh-js/src/modules.rs` 与 `hot.rs` 对标：模块解析与热更新契约。
//!
//! 上游 `modules.rs:949` 的 `Resolver` 遵循 **QuickJS 默认归一化**：
//!
//! - 裸名（不以 `.` 开头）原样保留，例如 `nsh/base`、`lodash`；
//! - 只有 `./` 与 `../` 会相对**导入方所在目录**展开；
//! - `../` 在目录已经是根或停在 `.`/`..` 时**停止上溯**，不做越界回退。
//!
//! 上游 `hot.rs` 的热更新模型：
//!
//! - 每个模块是一个工厂 `factory(module, exports, require)`（rolldown 的 CommonJS 输出，
//!   一模块一 chunk）；
//! - 更新脚本**重新定义**变化的模块，`update` 原地重跑它们，以及那些无法自行接受变化的
//!   导入方；
//! - **JS 上下文、原生视图与其它模块保持状态**；组件以「模块 + 名称」注册，通过稳定代理渲染；
//! - 上下文与顶层 signal/navigator 在更新间保持身份（bundler 标记 `keep`）；
//! - 用同一组件（代理）再次 `mount` 会保留已挂载内容，只有代码变化的组件重绘。
//!
//! 本模块实现解析与热更新的**状态机**，不依赖 QuickJS；引擎适配层据此驱动真实重跑。

use std::collections::{BTreeMap, BTreeSet};

/// 模块标识。归一化后的路径或裸包名。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModuleId(String);

impl ModuleId {
    /// 由归一化字符串构造。
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// 归一化字符串。
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ModuleId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// 按 QuickJS 默认规则归一化导入说明符。
///
/// 与上游 `modules.rs:963` 的 `normalize_chunk` 逐条对应：
/// 裸名原样返回；`./` 与 `../` 相对导入方目录展开；`../` 在越界时停止。
#[must_use]
pub fn normalize_module(base: &str, name: &str) -> ModuleId {
    if !name.starts_with('.') {
        return ModuleId::new(name);
    }
    // `base` 是**文件**路径，其目录才是相对基准；无 `/` 时基准目录为空。
    let mut directory = base.rsplit_once('/').map_or("", |(dir, _)| dir);
    let mut rest = name;
    loop {
        if let Some(next) = rest.strip_prefix("./") {
            rest = next;
        } else if let Some(next) = rest.strip_prefix("../") {
            // 上溯需要当前目录有可弹出的段。空目录时已到根：`../` 本身被消费掉，
            // 其后的路径留在根目录，避免产出 `../x` 这样的越界标识。
            if directory.is_empty() {
                rest = next;
                continue;
            }
            match directory.rsplit_once('/') {
                Some((parent, last)) if !matches!(last, "." | "..") => directory = parent,
                // 单段目录直接退到根；`.`/`..` 段视为边界，停止上溯。
                None => directory = "",
                Some((_, last)) => {
                    let _ = last;
                    break;
                }
            }
            rest = next;
        } else {
            break;
        }
    }
    if directory.is_empty() {
        ModuleId::new(rest)
    } else {
        ModuleId::new(format!("{directory}/{rest}"))
    }
}

/// 一个模块的当前状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleState {
    revision: u64,
    /// bundler 标记为 `keep` 的顶层绑定名（signal/navigator/context），更新间保持身份。
    kept: BTreeSet<String>,
    /// 该模块直接导入的模块，用于计算「无法自行接受变化的导入方」。
    imports: BTreeSet<ModuleId>,
}

impl ModuleState {
    /// 当前修订号，每次重跑递增。
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// 需要在更新间保持身份的顶层绑定。
    #[must_use]
    pub const fn kept(&self) -> &BTreeSet<String> {
        &self.kept
    }

    /// 该模块的导入。
    #[must_use]
    pub const fn imports(&self) -> &BTreeSet<ModuleId> {
        &self.imports
    }
}

/// 一次热更新的结果。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HotUpdate {
    /// 被重新执行的模块，按依赖顺序（被导入者在前）。
    rerun: Vec<ModuleId>,
    /// 因导入方无法接受变化而被一并重跑的模块。
    propagated: Vec<ModuleId>,
    /// 被移除的模块。
    removed: Vec<ModuleId>,
}

impl HotUpdate {
    /// 实际重跑的模块顺序。
    #[must_use]
    pub fn rerun(&self) -> &[ModuleId] {
        &self.rerun
    }

    /// 因依赖传播而重跑的模块。
    #[must_use]
    pub fn propagated(&self) -> &[ModuleId] {
        &self.propagated
    }

    /// 被移除的模块。
    #[must_use]
    pub fn removed(&self) -> &[ModuleId] {
        &self.removed
    }

    /// 本次更新影响的模块总数。
    #[must_use]
    pub fn affected(&self) -> usize {
        self.rerun.len() + self.removed.len()
    }

    /// 是否没有任何变化。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rerun.is_empty() && self.removed.is_empty()
    }
}

/// 模块图与热更新状态机。
///
/// 持有模块的修订号、`keep` 标记与导入关系；**不持有**任何 JS 值，因此可以独立测试。
/// 引擎适配层在执行 [`Self::apply_update`] 返回的列表后重新求值对应工厂。
#[derive(Debug, Default, Clone)]
pub struct ModuleGraph {
    modules: BTreeMap<ModuleId, ModuleState>,
    /// 被豁免重跑的模块（例如 rolldown 运行时）：它们永不重跑。
    fixed: BTreeSet<ModuleId>,
}

impl ModuleGraph {
    /// 创建空模块图。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 注册或更新一个模块的元信息：`keep` 标记与导入列表。
    ///
    /// 注册不会改变修订号；修订号只在 [`Self::apply_update`] 重跑时递增。
    pub fn register(&mut self, id: ModuleId, kept: BTreeSet<String>, imports: BTreeSet<ModuleId>) {
        let revision = self.modules.get(&id).map_or(0, |state| state.revision);
        self.modules.insert(
            id,
            ModuleState {
                revision,
                kept,
                imports,
            },
        );
    }

    /// 把模块标记为永不重跑（例如打包器运行时）。
    pub fn mark_fixed(&mut self, id: ModuleId) {
        self.fixed.insert(id);
    }

    /// 查询模块状态。
    #[must_use]
    pub fn get(&self, id: &ModuleId) -> Option<&ModuleState> {
        self.modules.get(id)
    }

    /// 已注册的模块数量。
    #[must_use]
    pub fn len(&self) -> usize {
        self.modules.len()
    }

    /// 是否没有注册任何模块。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.modules.is_empty()
    }

    /// 是否存在该模块。
    #[must_use]
    pub fn contains(&self, id: &ModuleId) -> bool {
        self.modules.contains_key(id)
    }

    /// 应用一次热更新。
    ///
    /// `changed` 是内容发生变化的模块；`removed` 是从 bundle 中消失的模块。
    ///
    /// 传播规则与上游一致：**变化模块的直接或间接导入方都必须重跑**，因为它们可能在模块
    /// 求值时就读取了导出值（例如 `const x = require('./a').value`）。`keep` 标记只保护
    /// 顶层绑定身份，不阻止重跑。
    ///
    /// 被标记为 fixed 的模块永不重跑，也不会被传播到。
    pub fn apply_update(&mut self, changed: &[ModuleId], removed: &[ModuleId]) -> HotUpdate {
        let mut update = HotUpdate::default();

        // 1. 移除：先从图中删除，再让导入方重跑。
        let mut removed_ids = Vec::new();
        for id in removed {
            if self.modules.remove(id).is_some() {
                removed_ids.push(id.clone());
            }
        }

        // 2. 计算需要重跑的集合：变化模块 + 全部导入方（传递闭包）。
        //    被移除的模块已不在图中，因此只作为「触发源」，不进入重跑列表。
        let mut triggers: BTreeSet<ModuleId> = changed
            .iter()
            .filter(|id| !self.fixed.contains(*id))
            .cloned()
            .collect();
        triggers.extend(removed_ids.iter().cloned());
        let mut to_rerun: BTreeSet<ModuleId> = triggers
            .into_iter()
            .filter(|id| self.modules.contains_key(id))
            .collect();
        // 迭代到不动点：导入方也要重跑，其导入方同样重跑。
        loop {
            let before = to_rerun.len();
            for (id, state) in &self.modules {
                if self.fixed.contains(id) || to_rerun.contains(id) {
                    continue;
                }
                if state.imports.iter().any(|dep| to_rerun.contains(dep)) {
                    to_rerun.insert(id.clone());
                }
            }
            if to_rerun.len() == before {
                break;
            }
        }
        // 被移除模块的导入方必须重跑：它们的 `require` 目标已消失。
        loop {
            let before = to_rerun.len();
            for (id, state) in &self.modules {
                if self.fixed.contains(id) || to_rerun.contains(id) {
                    continue;
                }
                if state
                    .imports
                    .iter()
                    .any(|dep| removed_ids.contains(dep) || to_rerun.contains(dep))
                {
                    to_rerun.insert(id.clone());
                }
            }
            if to_rerun.len() == before {
                break;
            }
        }

        // 3. 排序：被导入者先于导入方（拓扑序），保证重跑时依赖已是新版本。
        let ordered = self.topological_order(&to_rerun);

        // 4. 递增修订号并记录。
        for id in &ordered {
            if let Some(state) = self.modules.get_mut(id) {
                state.revision = state.revision.wrapping_add(1);
            }
            if changed.contains(id) {
                update.rerun.push(id.clone());
            } else {
                update.propagated.push(id.clone());
            }
        }
        update.removed = removed_ids;
        update
    }

    /// 在给定集合内做拓扑排序：被依赖者在前；存在环时按标识排序打破平局。
    fn topological_order(&self, set: &BTreeSet<ModuleId>) -> Vec<ModuleId> {
        let mut ordered = Vec::with_capacity(set.len());
        let mut visited: BTreeSet<ModuleId> = BTreeSet::new();
        let mut visiting: BTreeSet<ModuleId> = BTreeSet::new();

        fn visit(
            graph: &ModuleGraph,
            id: &ModuleId,
            set: &BTreeSet<ModuleId>,
            visited: &mut BTreeSet<ModuleId>,
            visiting: &mut BTreeSet<ModuleId>,
            ordered: &mut Vec<ModuleId>,
        ) {
            if visited.contains(id) || !set.contains(id) {
                return;
            }
            // 环：不重复进入，等待栈回退后自然结束。
            if !visiting.insert(id.clone()) {
                return;
            }
            if let Some(state) = graph.modules.get(id) {
                for dep in &state.imports {
                    visit(graph, dep, set, visited, visiting, ordered);
                }
            }
            visiting.remove(id);
            if visited.insert(id.clone()) {
                ordered.push(id.clone());
            }
        }

        for id in set {
            visit(self, id, set, &mut visited, &mut visiting, &mut ordered);
        }
        ordered
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(value: &str) -> ModuleId {
        ModuleId::new(value)
    }

    #[test]
    fn bare_specifiers_are_preserved_and_relative_ones_resolve() {
        // 裸名原样保留。
        assert_eq!(normalize_module("app/main", "nsh/base"), id("nsh/base"));
        assert_eq!(normalize_module("app/main", "lodash"), id("lodash"));
        // `./` 相对导入方目录。
        assert_eq!(normalize_module("app/main", "./util"), id("app/util"));
        assert_eq!(
            normalize_module("app/main", "./sub/util"),
            id("app/sub/util")
        );
        // 根级模块的 `./` 不产生前缀。
        assert_eq!(normalize_module("main", "./util"), id("util"));
    }

    #[test]
    fn parent_traversal_stops_at_the_root() {
        assert_eq!(normalize_module("app/ui/panel", "../util"), id("app/util"));
        assert_eq!(normalize_module("app/ui/panel", "../../util"), id("util"));
        // 已经到根时继续 `../` 停止上溯，不产生越界路径。
        assert_eq!(normalize_module("app", "../util"), id("util"));
        assert_eq!(normalize_module("main", "../util"), id("util"));
        // 混合形式：`a/b/c/d` 的目录是 `a/b/c`，上溯两级到 `a`。
        assert_eq!(normalize_module("a/b/c/d", "../../x/y"), id("a/x/y"));
    }

    #[test]
    fn changes_propagate_to_importers_in_dependency_order() {
        let mut graph = ModuleGraph::new();
        // entry → ui → theme；entry → util
        graph.register(id("theme"), BTreeSet::new(), BTreeSet::new());
        graph.register(
            id("ui"),
            BTreeSet::new(),
            [id("theme")].into_iter().collect(),
        );
        graph.register(id("util"), BTreeSet::new(), BTreeSet::new());
        graph.register(
            id("entry"),
            BTreeSet::new(),
            [id("ui"), id("util")].into_iter().collect(),
        );

        // 改动最底层的 theme：ui 与 entry 都必须重跑。
        let update = graph.apply_update(&[id("theme")], &[]);
        assert_eq!(update.rerun(), &[id("theme")]);
        assert_eq!(update.propagated().len(), 2);
        // 依赖顺序：theme 先于 ui，ui 先于 entry。
        let position = |target: &ModuleId| {
            update
                .rerun()
                .iter()
                .chain(update.propagated())
                .position(|m| m == target)
        };
        let theme = position(&id("theme")).unwrap_or(usize::MAX);
        let ui = position(&id("ui")).unwrap_or(usize::MAX);
        let entry = position(&id("entry")).unwrap_or(usize::MAX);
        assert!(theme < ui, "theme must rerun before ui");
        assert!(ui < entry, "ui must rerun before entry");
        // util 未受影响。
        assert!(!update.propagated().contains(&id("util")));
    }

    #[test]
    fn fixed_modules_never_rerun_and_do_not_propagate() {
        let mut graph = ModuleGraph::new();
        graph.register(id("runtime"), BTreeSet::new(), BTreeSet::new());
        graph.mark_fixed(id("runtime"));
        graph.register(
            id("app"),
            BTreeSet::new(),
            [id("runtime")].into_iter().collect(),
        );

        // 运行时变化被忽略：不会触发 app 重跑。
        let update = graph.apply_update(&[id("runtime")], &[]);
        assert!(
            update.is_empty(),
            "fixed module must be skipped: {update:?}"
        );

        // 应用自身变化仍然重跑。
        let update = graph.apply_update(&[id("app")], &[]);
        assert_eq!(update.rerun(), &[id("app")]);
        assert!(update.propagated().is_empty());
    }

    #[test]
    fn removed_modules_disappear_and_importers_rerun() {
        let mut graph = ModuleGraph::new();
        graph.register(id("dep"), BTreeSet::new(), BTreeSet::new());
        graph.register(
            id("main"),
            BTreeSet::new(),
            [id("dep")].into_iter().collect(),
        );

        let update = graph.apply_update(&[], &[id("dep")]);
        assert_eq!(update.removed(), &[id("dep")]);
        assert!(!graph.contains(&id("dep")));
        // 导入方必须重跑以处理消失的依赖。
        assert_eq!(update.propagated(), &[id("main")]);
    }

    #[test]
    fn revisions_increment_only_for_rerun_modules_and_keep_markers_survive() {
        let mut graph = ModuleGraph::new();
        let kept: BTreeSet<String> = ["signal", "navigator"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        graph.register(id("state"), kept.clone(), BTreeSet::new());
        assert_eq!(graph.get(&id("state")).map(ModuleState::revision), Some(0));

        let update = graph.apply_update(&[id("state")], &[]);
        assert_eq!(update.rerun(), &[id("state")]);
        let state = graph.get(&id("state")).unwrap_or_else(|| unreachable!());
        assert_eq!(state.revision(), 1);
        // `keep` 标记在更新后仍然存在，保证身份保持。
        assert_eq!(state.kept(), &kept);

        // 再次更新后继续递增。
        graph.apply_update(&[id("state")], &[]);
        assert_eq!(graph.get(&id("state")).map(ModuleState::revision), Some(2));
    }

    #[test]
    fn cycles_do_not_hang_the_update() {
        let mut graph = ModuleGraph::new();
        // a → b → a 的互相导入。
        graph.register(id("a"), BTreeSet::new(), [id("b")].into_iter().collect());
        graph.register(id("b"), BTreeSet::new(), [id("a")].into_iter().collect());
        let update = graph.apply_update(&[id("a")], &[]);
        // 两者都在更新集合中，且不重复。
        let total = update.rerun().len() + update.propagated().len();
        assert_eq!(total, 2, "each module reruns once: {update:?}");
    }

    #[test]
    fn empty_update_reports_no_change() {
        let mut graph = ModuleGraph::new();
        graph.register(id("main"), BTreeSet::new(), BTreeSet::new());
        let update = graph.apply_update(&[], &[]);
        assert!(update.is_empty());
        assert_eq!(update.affected(), 0);
        // 未知模块的变更同样不产生更新。
        let update = graph.apply_update(&[id("missing")], &[]);
        assert!(update.is_empty());
    }
}
