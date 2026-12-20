//! Jalium.UI 依赖属性元数据（`coerce` / `validate` / `property_changed` / `override_metadata` /
//! 失效标志）与 JALXAML 声明式解析、标记扩展求值、实时结构差分补丁及 [`Element`] 编译引擎。
//!
//! 所有结构均无公开字段，零 `unsafe`，零 `unwrap`/`expect`/`panic`。

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::rc::Rc;

use apex::core::{Color, Rgba};
use apex::reactive::{ValueEntryId, ValuePriority, ValueStore};
use thiserror::Error;

use crate::components::{Element, ResourceDictionary, ResourceValue};

/// 属性变更后需要触发的管线失效标志（对标 Jalium.UI / WPF `FrameworkPropertyMetadataOptions`）。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PropertyInvalidation {
    affects_measure: bool,
    affects_arrange: bool,
    affects_render: bool,
    inherits: bool,
}

impl PropertyInvalidation {
    /// 创建空白失效配置。
    #[must_use]
    pub const fn none() -> Self {
        Self {
            affects_measure: false,
            affects_arrange: false,
            affects_render: false,
            inherits: false,
        }
    }

    /// 标记该属性变更会影响布局测量。
    #[must_use]
    pub const fn with_measure(mut self) -> Self {
        self.affects_measure = true;
        self
    }

    /// 标记该属性变更会影响布局排列。
    #[must_use]
    pub const fn with_arrange(mut self) -> Self {
        self.affects_arrange = true;
        self
    }

    /// 标记该属性变更会影响绘制。
    #[must_use]
    pub const fn with_render(mut self) -> Self {
        self.affects_render = true;
        self
    }

    /// 标记该属性支持沿逻辑树向下继承。
    #[must_use]
    pub const fn with_inherits(mut self) -> Self {
        self.inherits = true;
        self
    }

    /// 是否影响测量。
    #[must_use]
    pub const fn affects_measure(self) -> bool {
        self.affects_measure
    }

    /// 是否影响排列。
    #[must_use]
    pub const fn affects_arrange(self) -> bool {
        self.affects_arrange
    }

    /// 是否影响绘制。
    #[must_use]
    pub const fn affects_render(self) -> bool {
        self.affects_render
    }

    /// 是否支持属性继承。
    #[must_use]
    pub const fn inherits(self) -> bool {
        self.inherits
    }
}

/// 依赖属性写入或元数据校验错误。
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum DependencyPropertyError {
    /// 值未通过属性元数据注册的 `validate` 校验回调。
    #[error("Dependency property '{property}' rejected value during validation.")]
    ValidationFailed {
        /// 触发校验失败的属性名。
        property: String,
    },
}

type ValidateFn<T> = Rc<dyn Fn(&T) -> bool>;
/// 依赖属性强制归一化回调类型（`CoerceValueCallback`）。
pub type CoerceCallback<T> = Rc<dyn Fn(&T) -> T>;
/// 依赖属性有效值变更回调类型（`PropertyChangedCallback`）。
pub type PropertyChangedCallback<T> = Rc<dyn Fn(&T, &T)>;

/// 依赖属性元数据：包含默认值、失效标志、校验回调、强制归一化回调与变更通知回调。
#[derive(Clone)]
pub struct DependencyPropertyMetadata<T: Clone> {
    name: Rc<str>,
    owner_type: Rc<str>,
    default_value: T,
    invalidation: PropertyInvalidation,
    validate: Option<ValidateFn<T>>,
    coerce: Option<CoerceCallback<T>>,
    on_changed: Option<PropertyChangedCallback<T>>,
    type_overrides: BTreeMap<String, DependencyPropertyOverride<T>>,
}

#[derive(Clone)]
struct DependencyPropertyOverride<T: Clone> {
    default_value: T,
    invalidation: PropertyInvalidation,
    coerce: Option<CoerceCallback<T>>,
    on_changed: Option<PropertyChangedCallback<T>>,
}

impl<T: Clone + fmt::Debug> fmt::Debug for DependencyPropertyMetadata<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DependencyPropertyMetadata")
            .field("name", &self.name)
            .field("owner_type", &self.owner_type)
            .field("default_value", &self.default_value)
            .field("invalidation", &self.invalidation)
            .field("has_validate", &self.validate.is_some())
            .field("has_coerce", &self.coerce.is_some())
            .field("has_on_changed", &self.on_changed.is_some())
            .field("overrides", &self.type_overrides.len())
            .finish()
    }
}

impl<T: Clone> DependencyPropertyMetadata<T> {
    /// 注册一个新的依赖属性元数据定义。
    #[must_use]
    pub fn new(
        owner_type: impl Into<Rc<str>>,
        name: impl Into<Rc<str>>,
        default_value: T,
        invalidation: PropertyInvalidation,
    ) -> Self {
        Self {
            name: name.into(),
            owner_type: owner_type.into(),
            default_value,
            invalidation,
            validate: None,
            coerce: None,
            on_changed: None,
            type_overrides: BTreeMap::new(),
        }
    }

    /// 绑定写入前校验回调；返回 `false` 时将拒绝写入并返回 [`DependencyPropertyError::ValidationFailed`]。
    #[must_use]
    pub fn with_validate(mut self, validator: impl Fn(&T) -> bool + 'static) -> Self {
        self.validate = Some(Rc::new(validator));
        self
    }

    /// 绑定值强制归一化回调（`CoerceValueCallback`），在确定有效值时自动应用（例如钳制范围）。
    #[must_use]
    pub fn with_coerce(mut self, coerce: impl Fn(&T) -> T + 'static) -> Self {
        self.coerce = Some(Rc::new(coerce));
        self
    }

    /// 绑定有效值变更回调（`PropertyChangedCallback`），仅在归一化后新旧值不等时触发。
    #[must_use]
    pub fn with_on_changed(mut self, on_changed: impl Fn(&T, &T) + 'static) -> Self {
        self.on_changed = Some(Rc::new(on_changed));
        self
    }

    /// 为派生的控件类型注册元数据覆盖（对应 Jalium.UI / WPF `OverrideMetadata`）。
    pub fn override_metadata(
        &mut self,
        derived_type: impl Into<String>,
        default_value: T,
        invalidation: PropertyInvalidation,
        coerce: Option<CoerceCallback<T>>,
        on_changed: Option<PropertyChangedCallback<T>>,
    ) {
        let key = derived_type.into();
        #[cfg(feature = "logging")]
        apex::log::debug!(
            target: "apex.jalium.property",
            property = self.name.as_ref(),
            derived_type = key.as_str(),
            "registered dependency property metadata override"
        );
        self.type_overrides.insert(
            key,
            DependencyPropertyOverride {
                default_value,
                invalidation,
                coerce,
                on_changed,
            },
        );
    }

    /// 解析指定控件类型的有效元数据（若存在派生覆盖则合并覆盖项，否则回退到基类定义）。
    #[must_use]
    pub fn resolve_for_type(&self, control_type: &str) -> Self {
        if let Some(ov) = self.type_overrides.get(control_type) {
            Self {
                name: Rc::clone(&self.name),
                owner_type: Rc::from(control_type),
                default_value: ov.default_value.clone(),
                invalidation: ov.invalidation,
                validate: self.validate.clone(),
                coerce: ov.coerce.clone().or_else(|| self.coerce.clone()),
                on_changed: ov.on_changed.clone().or_else(|| self.on_changed.clone()),
                type_overrides: BTreeMap::new(),
            }
        } else {
            Self {
                name: Rc::clone(&self.name),
                owner_type: Rc::clone(&self.owner_type),
                default_value: self.default_value.clone(),
                invalidation: self.invalidation,
                validate: self.validate.clone(),
                coerce: self.coerce.clone(),
                on_changed: self.on_changed.clone(),
                type_overrides: BTreeMap::new(),
            }
        }
    }

    /// 属性名称。
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 所属控件类型名。
    #[must_use]
    pub fn owner_type(&self) -> &str {
        &self.owner_type
    }

    /// 默认值副本。
    #[must_use]
    pub fn default_value(&self) -> T {
        self.default_value.clone()
    }

    /// 失效标志集合。
    #[must_use]
    pub const fn invalidation(&self) -> PropertyInvalidation {
        self.invalidation
    }
}

/// 具备完整校验、`coerce`、`on_changed` 与 6 级优先级层叠的托管依赖属性槽。
#[derive(Clone)]
pub struct ManagedPropertySlot<T: Clone + PartialEq> {
    metadata: DependencyPropertyMetadata<T>,
    store: ValueStore<T>,
    inherited: Option<T>,
    active_entries: HashMap<ValueEntryId, ValuePriority>,
    cached_effective: T,
}

impl<T: Clone + PartialEq> ManagedPropertySlot<T> {
    /// 基于给定元数据创建托管属性槽，并立即对默认值执行一次 `coerce` 归一化。
    #[must_use]
    pub fn new(metadata: DependencyPropertyMetadata<T>) -> Self {
        let base_default = metadata.default_value();
        let initial = metadata
            .coerce
            .as_ref()
            .map_or_else(|| base_default.clone(), |coerce| coerce(&base_default));
        Self {
            store: ValueStore::new(base_default),
            metadata,
            inherited: None,
            active_entries: HashMap::new(),
            cached_effective: initial,
        }
    }

    /// 读取当前已经过优先级解析与 `coerce` 归一化的有效值。
    #[must_use]
    pub const fn effective(&self) -> &T {
        &self.cached_effective
    }

    /// 返回关联的属性元数据。
    #[must_use]
    pub const fn metadata(&self) -> &DependencyPropertyMetadata<T> {
        &self.metadata
    }

    /// 设置父级继承值（仅在元数据开启 `inherits` 时生效），若有效值变化则触发 `on_changed` 并返回失效标志。
    pub fn set_inherited(&mut self, value: Option<T>) -> Option<PropertyInvalidation> {
        if !self.metadata.invalidation.inherits {
            return None;
        }
        self.inherited = value;
        self.recompute_and_notify()
    }

    /// 在指定优先级层写入值；先执行 `validate` 校验，再通过 `coerce` 归一化并按需触发 `on_changed`。
    ///
    /// # Errors
    /// 当值未通过元数据校验回调时返回 [`DependencyPropertyError::ValidationFailed`]。
    pub fn set_at(
        &mut self,
        priority: ValuePriority,
        value: T,
        frame_id: u64,
    ) -> Result<(ValueEntryId, Option<PropertyInvalidation>), DependencyPropertyError> {
        if let Some(validate) = &self.metadata.validate
            && !validate(&value)
        {
            #[cfg(feature = "logging")]
            apex::log::warn!(
                target: "apex.jalium.property",
                property = self.metadata.name(),
                "dependency property validation rejected incoming value"
            );
            return Err(DependencyPropertyError::ValidationFailed {
                property: self.metadata.name().to_owned(),
            });
        }
        let id = self.store.set(priority, value, frame_id);
        self.active_entries.insert(id, priority);
        let invalidation = self.recompute_and_notify();
        Ok((id, invalidation))
    }

    /// 移除先前写入的值条目并重算有效值。
    pub fn remove_entry(&mut self, id: ValueEntryId) -> Option<PropertyInvalidation> {
        if self.store.remove(id) {
            self.active_entries.remove(&id);
            self.recompute_and_notify()
        } else {
            None
        }
    }

    /// 清除某个优先级层（例如动画结束后清空 `ValuePriority::Animation`）并重算有效值。
    pub fn clear_priority(&mut self, priority: ValuePriority) -> Option<PropertyInvalidation> {
        self.store.clear_priority(priority);
        self.active_entries.retain(|_, p| *p != priority);
        self.recompute_and_notify()
    }

    /// 强制重新执行 `CoerceValueCallback`（例如依赖的外部上下界变化后调用 `CoerceValue`）。
    pub fn coerce_value(&mut self) -> Option<PropertyInvalidation> {
        self.recompute_and_notify()
    }

    fn raw_uncoerced(&self) -> T {
        if !self.active_entries.is_empty() {
            self.store.effective().clone()
        } else if let Some(inherited) = &self.inherited {
            inherited.clone()
        } else {
            self.metadata.default_value()
        }
    }

    fn recompute_and_notify(&mut self) -> Option<PropertyInvalidation> {
        let raw = self.raw_uncoerced();
        let next = self
            .metadata
            .coerce
            .as_ref()
            .map_or_else(|| raw.clone(), |coerce| coerce(&raw));
        if next == self.cached_effective {
            return None;
        }
        let old = std::mem::replace(&mut self.cached_effective, next.clone());
        #[cfg(feature = "logging")]
        apex::log::debug!(
            target: "apex.jalium.property",
            property = self.metadata.name(),
            "dependency property effective value updated"
        );
        if let Some(callback) = &self.metadata.on_changed {
            callback(&old, &next);
        }
        Some(self.metadata.invalidation)
    }
}

/// JALXAML 解析或补丁应用错误（带精确 1-based 行列号）。
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum XamlError {
    /// 输入文档为空或不含根节点。
    #[error("JALXAML document is empty or missing a root element.")]
    EmptyDocument,
    /// 词法或语法结构不合法。
    #[error("JALXAML syntax error at line {line}, column {column}: {message}")]
    Syntax {
        /// 1-based 行号。
        line: usize,
        /// 1-based 列号。
        column: usize,
        /// 错误详情。
        message: String,
    },
    /// 结束标签与起始标签名称不匹配。
    #[error("Mismatched closing tag </{found}> for <{expected}> at line {line}, column {column}.")]
    MismatchedTag {
        /// 期望闭合的标签名。
        expected: String,
        /// 实际遇到的标签名。
        found: String,
        /// 1-based 行号。
        line: usize,
        /// 1-based 列号。
        column: usize,
    },
    /// 应用增量结构补丁时目标路径越界或无效。
    #[error("JALXAML patch target path {path:?} is invalid: {reason}")]
    InvalidPatchPath {
        /// 目标节点路径索引链。
        path: Vec<usize>,
        /// 失败原因。
        reason: String,
    },
}

/// JALXAML 标记扩展（`{Binding ...}` / `{StaticResource ...}` / `{DynamicResource ...}`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XamlMarkupExtension {
    /// 数据绑定表达式。
    Binding {
        /// 绑定路径（如 `User.Name`）。
        path: String,
        /// 绑定模式（如 `OneWay` / `TwoWay` / `OneTime`）。
        mode: String,
        /// 解析缺失时的回退值。
        fallback: Option<String>,
    },
    /// 静态资源查找（编译期解析）。
    StaticResource(String),
    /// 动态资源查找（随主题/字典切换自动更新）。
    DynamicResource(String),
}

/// 解析后的 JALXAML 节点树。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XamlNode {
    tag: String,
    key: Option<String>,
    attributes: BTreeMap<String, String>,
    attached_properties: BTreeMap<String, String>,
    text: String,
    children: Vec<XamlNode>,
}

impl XamlNode {
    /// 构造一个指定标签名的 JALXAML 节点。
    #[must_use]
    pub fn new(tag: impl Into<String>) -> Self {
        Self {
            tag: tag.into(),
            key: None,
            attributes: BTreeMap::new(),
            attached_properties: BTreeMap::new(),
            text: String::new(),
            children: Vec::new(),
        }
    }

    /// 节点标签名（去除命名空间前缀或保留完整限定名）。
    #[must_use]
    pub fn tag(&self) -> &str {
        &self.tag
    }

    /// 节点 `x:Name` 或 `x:Key` 标识。
    #[must_use]
    pub fn key(&self) -> Option<&str> {
        self.key.as_deref()
    }

    /// 普通属性映射（有序）。
    #[must_use]
    pub const fn attributes(&self) -> &BTreeMap<String, String> {
        &self.attributes
    }

    /// 附着属性映射（如 `Grid.Row`、`DockPanel.Dock`）。
    #[must_use]
    pub const fn attached_properties(&self) -> &BTreeMap<String, String> {
        &self.attached_properties
    }

    /// 节点内部文本内容（已折叠首尾空白并完成 XML 实体解码）。
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// 子节点切片。
    #[must_use]
    pub fn children(&self) -> &[XamlNode] {
        &self.children
    }

    /// 按名称查询属性值（优先常规属性，其次附着属性）。
    #[must_use]
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .get(name)
            .or_else(|| self.attached_properties.get(name))
            .map(String::as_str)
    }

    /// 若属性值为 `{Binding ...}` / `{StaticResource ...}` / `{DynamicResource ...}` 则解析为标记扩展。
    #[must_use]
    pub fn parse_markup_extension(raw: &str) -> Option<XamlMarkupExtension> {
        let trimmed = raw.trim();
        let inner = trimmed.strip_prefix('{')?.strip_suffix('}')?.trim();
        let mut parts = inner.splitn(2, char::is_whitespace);
        let head = parts.next()?.trim();
        let rest = parts.next().unwrap_or("").trim();
        match head {
            "StaticResource" if !rest.is_empty() => {
                Some(XamlMarkupExtension::StaticResource(rest.to_owned()))
            }
            "DynamicResource" if !rest.is_empty() => {
                Some(XamlMarkupExtension::DynamicResource(rest.to_owned()))
            }
            "Binding" => {
                let mut path = String::new();
                let mut mode = String::from("OneWay");
                let mut fallback = None;
                for segment in rest.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                    if let Some((k, v)) = segment.split_once('=') {
                        let key = k.trim();
                        let val = v.trim();
                        match key {
                            "Path" => path = val.to_owned(),
                            "Mode" => mode = val.to_owned(),
                            "FallbackValue" => fallback = Some(val.to_owned()),
                            _ => {}
                        }
                    } else if path.is_empty() {
                        path = segment.to_owned();
                    }
                }
                Some(XamlMarkupExtension::Binding {
                    path,
                    mode,
                    fallback,
                })
            }
            _ => None,
        }
    }
}

/// 实时 JALXAML 结构差分补丁原语（供 live reload / 热结构更新最小化应用）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XamlPatchOp {
    /// 替换指定路径处的整棵子树（标签变更时触发）。
    ReplaceNode {
        /// 目标节点路径（空切片表示根节点）。
        path: Vec<usize>,
        /// 替换后的新节点。
        node: XamlNode,
    },
    /// 新增或更新指定节点的普通属性。
    SetAttribute {
        /// 目标节点路径。
        path: Vec<usize>,
        /// 属性名。
        name: String,
        /// 属性新值。
        value: String,
    },
    /// 删除指定节点的普通属性。
    RemoveAttribute {
        /// 目标节点路径。
        path: Vec<usize>,
        /// 属性名。
        name: String,
    },
    /// 新增或更新指定节点的附着属性（如 `Grid.Row`）。
    SetAttachedProperty {
        /// 目标节点路径。
        path: Vec<usize>,
        /// 附着属性名。
        name: String,
        /// 属性新值。
        value: String,
    },
    /// 删除指定节点的附着属性。
    RemoveAttachedProperty {
        /// 目标节点路径。
        path: Vec<usize>,
        /// 附着属性名。
        name: String,
    },
    /// 更新节点内部文本。
    SetText {
        /// 目标节点路径。
        path: Vec<usize>,
        /// 新文本内容。
        text: String,
    },
    /// 更新节点的 `x:Name` / `x:Key`。
    SetKey {
        /// 目标节点路径。
        path: Vec<usize>,
        /// 新标识值。
        key: Option<String>,
    },
    /// 在指定父节点的 `index` 位置插入新子节点。
    InsertChild {
        /// 父节点路径。
        parent: Vec<usize>,
        /// 插入下标。
        index: usize,
        /// 新子节点。
        node: XamlNode,
    },
    /// 移除指定父节点的 `index` 处子节点。
    RemoveChild {
        /// 父节点路径。
        parent: Vec<usize>,
        /// 移除下标。
        index: usize,
    },
}

/// 解析 JALXAML 源文本为 [`XamlNode`] 树。
///
/// # Errors
/// 源文本为空、标签不匹配或属性语法非法时返回带行列号的 [`XamlError`]。
pub fn parse_jalxaml(source: &str) -> Result<XamlNode, XamlError> {
    #[cfg(feature = "logging")]
    apex::log::debug!(
        target: "apex.jalium.xaml",
        bytes = source.len(),
        "parsing JALXAML document"
    );
    let mut parser = XamlParser::new(source);
    parser.skip_ws_and_comments()?;
    if parser.eof() {
        return Err(XamlError::EmptyDocument);
    }
    let root = parser.parse_element()?;
    parser.skip_ws_and_comments()?;
    if !parser.eof() {
        return Err(parser.syntax("unexpected trailing content after root element"));
    }
    Ok(root)
}

/// 计算两棵 JALXAML 节点树之间的最小结构补丁序列（用于热更新 live patch）。
#[must_use]
pub fn diff_xaml_trees(old: &XamlNode, new: &XamlNode) -> Vec<XamlPatchOp> {
    let mut ops = Vec::new();
    let mut path = Vec::new();
    diff_node(old, new, &mut path, &mut ops);
    #[cfg(feature = "logging")]
    apex::log::debug!(
        target: "apex.jalium.xaml",
        patch_ops = ops.len(),
        "computed live JALXAML structural patch"
    );
    ops
}

fn diff_node(old: &XamlNode, new: &XamlNode, path: &mut Vec<usize>, ops: &mut Vec<XamlPatchOp>) {
    if old.tag != new.tag {
        ops.push(XamlPatchOp::ReplaceNode {
            path: path.clone(),
            node: new.clone(),
        });
        return;
    }
    if old.key != new.key {
        ops.push(XamlPatchOp::SetKey {
            path: path.clone(),
            key: new.key.clone(),
        });
    }
    if old.text != new.text {
        ops.push(XamlPatchOp::SetText {
            path: path.clone(),
            text: new.text.clone(),
        });
    }
    // 普通属性差分。
    for key in old.attributes.keys() {
        if !new.attributes.contains_key(key) {
            ops.push(XamlPatchOp::RemoveAttribute {
                path: path.clone(),
                name: key.clone(),
            });
        }
    }
    for (key, value) in &new.attributes {
        if old.attributes.get(key) != Some(value) {
            ops.push(XamlPatchOp::SetAttribute {
                path: path.clone(),
                name: key.clone(),
                value: value.clone(),
            });
        }
    }
    // 附着属性差分。
    for key in old.attached_properties.keys() {
        if !new.attached_properties.contains_key(key) {
            ops.push(XamlPatchOp::RemoveAttachedProperty {
                path: path.clone(),
                name: key.clone(),
            });
        }
    }
    for (key, value) in &new.attached_properties {
        if old.attached_properties.get(key) != Some(value) {
            ops.push(XamlPatchOp::SetAttachedProperty {
                path: path.clone(),
                name: key.clone(),
                value: value.clone(),
            });
        }
    }
    // 子节点差分：先逐位递归公共前缀，再按需裁剪多余旧节点或追加新节点。
    let common = old.children.len().min(new.children.len());
    for index in 0..common {
        path.push(index);
        diff_node(&old.children[index], &new.children[index], path, ops);
        path.pop();
    }
    if old.children.len() > common {
        for index in (common..old.children.len()).rev() {
            ops.push(XamlPatchOp::RemoveChild {
                parent: path.clone(),
                index,
            });
        }
    } else if new.children.len() > common {
        for index in common..new.children.len() {
            ops.push(XamlPatchOp::InsertChild {
                parent: path.clone(),
                index,
                node: new.children[index].clone(),
            });
        }
    }
}

/// 将由 [`diff_xaml_trees`] 生成的结构补丁原地应用到目标 [`XamlNode`] 树。
///
/// # Errors
/// 当补丁路径越界或下标无效时返回 [`XamlError::InvalidPatchPath`]。
pub fn apply_xaml_patch(root: &mut XamlNode, ops: &[XamlPatchOp]) -> Result<(), XamlError> {
    for op in ops {
        match op {
            XamlPatchOp::ReplaceNode { path, node } => {
                let target = node_mut_at(root, path)?;
                *target = node.clone();
            }
            XamlPatchOp::SetAttribute { path, name, value } => {
                let target = node_mut_at(root, path)?;
                target.attributes.insert(name.clone(), value.clone());
            }
            XamlPatchOp::RemoveAttribute { path, name } => {
                let target = node_mut_at(root, path)?;
                target.attributes.remove(name);
            }
            XamlPatchOp::SetAttachedProperty { path, name, value } => {
                let target = node_mut_at(root, path)?;
                target
                    .attached_properties
                    .insert(name.clone(), value.clone());
            }
            XamlPatchOp::RemoveAttachedProperty { path, name } => {
                let target = node_mut_at(root, path)?;
                target.attached_properties.remove(name);
            }
            XamlPatchOp::SetText { path, text } => {
                let target = node_mut_at(root, path)?;
                target.text = text.clone();
            }
            XamlPatchOp::SetKey { path, key } => {
                let target = node_mut_at(root, path)?;
                target.key = key.clone();
            }
            XamlPatchOp::InsertChild {
                parent,
                index,
                node,
            } => {
                let target = node_mut_at(root, parent)?;
                if *index > target.children.len() {
                    return Err(XamlError::InvalidPatchPath {
                        path: parent.clone(),
                        reason: format!(
                            "insert index {index} exceeds children len {}",
                            target.children.len()
                        ),
                    });
                }
                target.children.insert(*index, node.clone());
            }
            XamlPatchOp::RemoveChild { parent, index } => {
                let target = node_mut_at(root, parent)?;
                if *index >= target.children.len() {
                    return Err(XamlError::InvalidPatchPath {
                        path: parent.clone(),
                        reason: format!(
                            "remove index {index} out of bounds for len {}",
                            target.children.len()
                        ),
                    });
                }
                target.children.remove(*index);
            }
        }
    }
    Ok(())
}

fn node_mut_at<'a>(root: &'a mut XamlNode, path: &[usize]) -> Result<&'a mut XamlNode, XamlError> {
    let mut current = root;
    for (depth, &index) in path.iter().enumerate() {
        if index >= current.children.len() {
            return Err(XamlError::InvalidPatchPath {
                path: path[..=depth].to_vec(),
                reason: format!(
                    "child index {index} out of bounds (len {})",
                    current.children.len()
                ),
            });
        }
        current = &mut current.children[index];
    }
    Ok(current)
}

/// JALXAML 编译期事件处理器绑定表（替代 `Button`/`TextBox` 硬编码空闭包，Jalium.UI 事件闭环）。
#[derive(Default)]
pub struct XamlEventBindings {
    clicks: BTreeMap<String, std::rc::Rc<dyn Fn()>>,
    text_changes: BTreeMap<String, std::rc::Rc<dyn Fn(String)>>,
}

impl XamlEventBindings {
    /// 创建空事件绑定表。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 按 XAML `Click="HandlerName"` 属性名注册点击回调。
    #[must_use]
    pub fn on_click(mut self, name: impl Into<String>, handler: impl Fn() + 'static) -> Self {
        self.clicks.insert(name.into(), std::rc::Rc::new(handler));
        self
    }

    /// 按 XAML `TextChanged="HandlerName"` 属性名注册文本变更回调。
    #[must_use]
    pub fn on_text_changed(
        mut self,
        name: impl Into<String>,
        handler: impl Fn(String) + 'static,
    ) -> Self {
        self.text_changes
            .insert(name.into(), std::rc::Rc::new(handler));
        self
    }
}

/// 将 JALXAML 节点树编译为 Apex [`Element`] 视图树，并按 [`XamlEventBindings`] 接线真实点击与文本变更回调。
pub fn compile_xaml_to_element_with_events(
    node: &XamlNode,
    resources: &ResourceDictionary,
    data_context: &BTreeMap<String, String>,
    events: &XamlEventBindings,
) -> Element {
    compile_xaml_inner(node, resources, data_context, Some(events))
}

/// 将 JALXAML 节点树编译为 Apex [`Element`] 视图树，支持资源字典查找与数据上下文绑定求值。
pub fn compile_xaml_to_element(
    node: &XamlNode,
    resources: &ResourceDictionary,
    data_context: &BTreeMap<String, String>,
) -> Element {
    compile_xaml_inner(node, resources, data_context, None)
}

fn compile_xaml_inner(
    node: &XamlNode,
    resources: &ResourceDictionary,
    data_context: &BTreeMap<String, String>,
    events: Option<&XamlEventBindings>,
) -> Element {
    let resolve = |raw: &str| -> String { resolve_xaml_value(raw, resources, data_context) };
    let children: Vec<Element> = node
        .children
        .iter()
        .map(|child| compile_xaml_inner(child, resources, data_context, events))
        .collect();

    let mut element = match node.tag.as_str() {
        "StackPanel" => {
            let horizontal = node
                .attribute("Orientation")
                .is_some_and(|v| resolve(v).eq_ignore_ascii_case("Horizontal"));
            if horizontal {
                Element::row(children)
            } else {
                Element::column(children)
            }
        }
        "Grid" | "Canvas" => Element::stack(children),
        "ScrollViewer" => Element::scroll(children),
        "TextBlock" => {
            let text = node
                .attribute("Text")
                .map_or_else(|| resolve(&node.text), resolve);
            Element::text(text)
        }
        "Button" => {
            let content = node
                .attribute("Content")
                .map_or_else(|| resolve(&node.text), resolve);
            if let Some(handler_name) = node.attribute("Click")
                && let Some(cb) = events.and_then(|e| e.clicks.get(handler_name)).cloned()
            {
                Element::button(content, move || cb())
            } else {
                Element::button(content, || {})
            }
        }
        "TextBox" => {
            let placeholder = node
                .attribute("PlaceholderText")
                .map_or_else(String::new, resolve);
            let value = node.attribute("Text").map_or_else(String::new, resolve);
            if let Some(handler_name) = node.attribute("TextChanged")
                && let Some(cb) = events
                    .and_then(|e| e.text_changes.get(handler_name))
                    .cloned()
            {
                Element::text_input(placeholder, value, move |v| cb(v))
            } else {
                Element::text_input(placeholder, value, |_| {})
            }
        }
        // Border、UserControl 或自定义容器统一编译为纵向容器并承接所有样式属性。
        _ => Element::column(children),
    };

    if let Some(key) = &node.key {
        element = element.key(key.clone());
    }
    if let Some(w) = node
        .attribute("Width")
        .and_then(|v| resolve_scalar(v, resources, data_context))
    {
        element = element.width(w);
    }
    if let Some(h) = node
        .attribute("Height")
        .and_then(|v| resolve_scalar(v, resources, data_context))
    {
        element = element.height(h);
    }
    if let Some(p) = node
        .attribute("Padding")
        .and_then(|v| resolve_scalar(v, resources, data_context))
    {
        element = element.padding(p);
    }
    if let Some(gap) = node
        .attribute("Spacing")
        .and_then(|v| resolve_scalar(v, resources, data_context))
    {
        element = element.gap(gap);
    }
    if let Some(radius) = node
        .attribute("CornerRadius")
        .and_then(|v| resolve_scalar(v, resources, data_context))
    {
        element = element.radius(radius);
    }
    if let Some(bg) = node
        .attribute("Background")
        .and_then(|v| resolve_color(v, resources, data_context))
    {
        element = element.background(bg);
    }
    if let Some(fg) = node
        .attribute("Foreground")
        .and_then(|v| resolve_color(v, resources, data_context))
    {
        element = element.foreground(fg);
    }
    if let Some(fs) = node
        .attribute("FontSize")
        .and_then(|v| resolve_scalar(v, resources, data_context))
    {
        element = element.font_size(fs);
    }
    element
}

fn resolve_xaml_value(
    raw: &str,
    resources: &ResourceDictionary,
    data_context: &BTreeMap<String, String>,
) -> String {
    match XamlNode::parse_markup_extension(raw) {
        Some(XamlMarkupExtension::Binding { path, fallback, .. }) => data_context
            .get(&path)
            .cloned()
            .or(fallback)
            .unwrap_or_default(),
        Some(
            XamlMarkupExtension::StaticResource(key) | XamlMarkupExtension::DynamicResource(key),
        ) => match resources.get(&key) {
            Some(ResourceValue::Text(t)) => t.to_string(),
            Some(ResourceValue::Scalar(s)) => format!("{s}"),
            Some(ResourceValue::Bool(b)) => b.to_string(),
            _ => String::new(),
        },
        None => raw.to_owned(),
    }
}

fn resolve_scalar(
    raw: &str,
    resources: &ResourceDictionary,
    data_context: &BTreeMap<String, String>,
) -> Option<f32> {
    if let Some(
        XamlMarkupExtension::StaticResource(key) | XamlMarkupExtension::DynamicResource(key),
    ) = XamlNode::parse_markup_extension(raw)
        && let Some(val) = resources.scalar(&key)
    {
        return Some(val);
    }
    resolve_xaml_value(raw, resources, data_context)
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
}

fn resolve_color(
    raw: &str,
    resources: &ResourceDictionary,
    data_context: &BTreeMap<String, String>,
) -> Option<Rgba> {
    if let Some(
        XamlMarkupExtension::StaticResource(key) | XamlMarkupExtension::DynamicResource(key),
    ) = XamlNode::parse_markup_extension(raw)
        && let Some(color) = resources.color(&key)
    {
        return Some(color.into());
    }
    parse_hex_color(&resolve_xaml_value(raw, resources, data_context))
}

fn parse_hex_color(raw: &str) -> Option<Rgba> {
    let hex = raw.trim().strip_prefix('#')?;
    match hex.len() {
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some(Color::rgb(r, g, b).into())
        }
        8 => {
            let a = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let r = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let g = u8::from_str_radix(&hex[4..6], 16).ok()?;
            let b = u8::from_str_radix(&hex[6..8], 16).ok()?;
            Some(Rgba::new(Color::rgb(r, g, b), a))
        }
        _ => None,
    }
}

struct XamlParser<'a> {
    src: &'a str,
    pos: usize,
    line: usize,
    col: usize,
}

impl<'a> XamlParser<'a> {
    const fn new(src: &'a str) -> Self {
        Self {
            src,
            pos: 0,
            line: 1,
            col: 1,
        }
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    const fn eof(&self) -> bool {
        self.pos >= self.src.len()
    }

    fn syntax(&self, message: impl Into<String>) -> XamlError {
        XamlError::Syntax {
            line: self.line,
            column: self.col,
            message: message.into(),
        }
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.rest().chars().next()?;
        self.pos += ch.len_utf8();
        if ch == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(ch)
    }

    fn starts_with(&self, pat: &str) -> bool {
        self.rest().starts_with(pat)
    }

    fn consume_str(&mut self, pat: &str) -> bool {
        if self.starts_with(pat) {
            for _ in pat.chars() {
                let _ = self.bump();
            }
            true
        } else {
            false
        }
    }

    fn skip_ws(&mut self) {
        while let Some(ch) = self.rest().chars().next() {
            if ch.is_whitespace() {
                let _ = self.bump();
            } else {
                break;
            }
        }
    }

    fn skip_ws_and_comments(&mut self) -> Result<(), XamlError> {
        loop {
            self.skip_ws();
            if self.consume_str("<!--") {
                if let Some(end) = self.rest().find("-->") {
                    for _ in self.src[self.pos..self.pos + end + 3].chars() {
                        let _ = self.bump();
                    }
                } else {
                    return Err(self.syntax("unterminated XML comment"));
                }
            } else if self.consume_str("<?") {
                if let Some(end) = self.rest().find("?>") {
                    for _ in self.src[self.pos..self.pos + end + 2].chars() {
                        let _ = self.bump();
                    }
                } else {
                    return Err(self.syntax("unterminated processing instruction"));
                }
            } else {
                break;
            }
        }
        Ok(())
    }

    fn read_name(&mut self) -> Result<String, XamlError> {
        let start = self.pos;
        while let Some(ch) = self.rest().chars().next() {
            if ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.' | ':') {
                let _ = self.bump();
            } else {
                break;
            }
        }
        if self.pos == start {
            return Err(self.syntax("expected XML identifier"));
        }
        Ok(self.src[start..self.pos].to_owned())
    }

    fn read_quoted(&mut self) -> Result<String, XamlError> {
        let Some(quote) = self.bump().filter(|&c| c == '"' || c == '\'') else {
            return Err(self.syntax("expected quoted attribute value"));
        };
        let start = self.pos;
        while let Some(ch) = self.rest().chars().next() {
            if ch == quote {
                let raw = &self.src[start..self.pos];
                let _ = self.bump();
                return Ok(decode_xml_entities(raw));
            }
            let _ = self.bump();
        }
        Err(self.syntax("unterminated quoted attribute value"))
    }

    fn parse_element(&mut self) -> Result<XamlNode, XamlError> {
        if !self.consume_str("<") {
            return Err(self.syntax("expected '<' to start element"));
        }
        let raw_tag = self.read_name()?;
        let tag = strip_ns_prefix(&raw_tag).to_owned();
        let mut node = XamlNode::new(tag);

        loop {
            self.skip_ws();
            if self.consume_str("/>") {
                return Ok(node);
            }
            if self.consume_str(">") {
                break;
            }
            if self.eof() {
                return Err(self.syntax("unexpected EOF inside opening tag"));
            }
            let attr_name = self.read_name()?;
            self.skip_ws();
            if !self.consume_str("=") {
                return Err(self.syntax("expected '=' after attribute name"));
            }
            self.skip_ws();
            let attr_value = self.read_quoted()?;
            if attr_name == "x:Name" || attr_name == "x:Key" {
                node.key = Some(attr_value);
            } else if attr_name == "xmlns" || attr_name.starts_with("xmlns:") {
                // 命名空间声明合法但无需作为运行时控件属性保存。
            } else if attr_name.contains('.') {
                node.attached_properties.insert(attr_name, attr_value);
            } else {
                node.attributes.insert(attr_name, attr_value);
            }
        }

        let mut text_buf = String::new();
        loop {
            self.skip_ws_and_comments()?;
            if self.eof() {
                return Err(self.syntax(format!("unclosed element <{}>", node.tag)));
            }
            if self.consume_str("</") {
                let close_line = self.line;
                let close_col = self.col;
                let close_raw = self.read_name()?;
                let close_tag = strip_ns_prefix(&close_raw);
                self.skip_ws();
                if !self.consume_str(">") {
                    return Err(self.syntax("expected '>' in closing tag"));
                }
                if close_tag != node.tag {
                    return Err(XamlError::MismatchedTag {
                        expected: node.tag,
                        found: close_tag.to_owned(),
                        line: close_line,
                        column: close_col,
                    });
                }
                break;
            }
            if self.starts_with("<") {
                let child = self.parse_element()?;
                // 支持属性元素语法，例如 <Button.Content><TextBlock Text="OK"/></Button.Content>。
                if let Some((owner, prop)) = child.tag.split_once('.')
                    && owner == node.tag
                {
                    if !child.text.is_empty() && child.children.is_empty() {
                        node.attributes.insert(prop.to_owned(), child.text);
                    } else {
                        node.children.extend(child.children);
                    }
                } else {
                    node.children.push(child);
                }
            } else {
                let start = self.pos;
                while let Some(ch) = self.rest().chars().next() {
                    if ch == '<' {
                        break;
                    }
                    let _ = self.bump();
                }
                let segment = decode_xml_entities(&self.src[start..self.pos]);
                let trimmed = segment.trim();
                if !trimmed.is_empty() {
                    if !text_buf.is_empty() {
                        text_buf.push(' ');
                    }
                    text_buf.push_str(trimmed);
                }
            }
        }
        node.text = text_buf;
        Ok(node)
    }
}

fn strip_ns_prefix(name: &str) -> &str {
    name.split_once(':').map_or(name, |(_, local)| local)
}

fn decode_xml_entities(input: &str) -> String {
    input
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}
