//! All 27 missing core enterprise widgets (Inputs A: Upload, Cascader, TreeSelect, Transfer,
//! AutoComplete, TimePicker, DateRangePicker, Rate, OTP, SplitButton; Feedback B: Result, InfoBar,
//! CoachMark, Steps, Timeline; Display C: Carousel, Statistic, Countdown, Descriptions, Watermark,
//! QRCode; Navigation/Display D: Mention, Anchor, Affix, BackTop, Tour, ImagePreview) with
//! token-driven visuals (zero hardcoded `Color::rgb`) and explicit accessibility roles.

use std::collections::HashSet;

use crate::components::{ColorToken, Element, Role, UiConfig};

pub use super::qr_code::{
    QrCodeCorrection, QrCodeError, QrCodeModel, QrCodeRenderOptions, qr_code_view,
    qr_code_view_with_options,
};

/// Uploaded file entry tracked by [`UploadModel`].
#[derive(Debug, Clone, PartialEq)]
pub struct UploadFile {
    id: u64,
    name: String,
    bytes: u64,
    progress: f32,
    cancelled: bool,
}

impl UploadFile {
    /// Creates a queued upload file entry.
    #[must_use]
    pub fn new(id: u64, name: impl Into<String>, bytes: u64) -> Self {
        Self {
            id,
            name: name.into(),
            bytes,
            progress: 0.0,
            cancelled: false,
        }
    }

    /// File name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Upload progress in `0.0..=1.0`.
    #[must_use]
    pub const fn progress(&self) -> f32 {
        self.progress
    }
}

/// 无头文件选择器返回的选中文件元数据（对齐 `CREMA-PARITY.md` §4 Upload FileChooser 接缝）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChosenFile {
    name: String,
    bytes: u64,
}

impl ChosenFile {
    /// 构造选中文件元数据。
    #[must_use]
    pub fn new(name: impl Into<String>, bytes: u64) -> Self {
        Self {
            name: name.into(),
            bytes,
        }
    }

    /// 文件名。
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 文件字节大小。
    #[must_use]
    pub const fn bytes(&self) -> u64 {
        self.bytes
    }
}

/// 可注入测试/平台实现的文件选择器 trait（解耦 `UploadModel` 与 OS 对话框）。
pub trait FileChooser {
    /// 打开文件选择；返回 `None` 表示用户取消。
    fn pick_files(
        &mut self,
        allowed_extensions: &[&str],
        multiple: bool,
    ) -> Option<Vec<ChosenFile>>;
}

/// Queue model for [`upload_view`] enforcing file count and byte limits.
#[derive(Debug, Clone)]
pub struct UploadModel {
    files: Vec<UploadFile>,
    max_count: usize,
    max_bytes: u64,
}

impl UploadModel {
    /// Creates an upload queue bounded by `max_count` files and `max_bytes` per file.
    #[must_use]
    pub const fn new(max_count: usize, max_bytes: u64) -> Self {
        Self {
            files: Vec::new(),
            max_count,
            max_bytes,
        }
    }

    /// 通过可注入 [`FileChooser`] 选入文件并校验扩展名、数量和大小限制，返回实际入队数。
    ///
    /// # Errors
    /// 文件数、单文件字节数超限或扩展名不在白名单内时返回错误原因。
    pub fn choose_with(
        &mut self,
        chooser: &mut dyn FileChooser,
        allowed_extensions: &[&str],
        multiple: bool,
    ) -> Result<usize, String> {
        let Some(picked) = chooser.pick_files(allowed_extensions, multiple) else {
            return Ok(0);
        };
        let mut added = 0usize;
        let to_process = if multiple {
            picked
        } else {
            picked.into_iter().take(1).collect()
        };
        for item in to_process {
            if !allowed_extensions.is_empty() {
                let ext = item.name.rsplit('.').next().unwrap_or("");
                if !allowed_extensions
                    .iter()
                    .any(|a| a.trim_start_matches('.').eq_ignore_ascii_case(ext))
                {
                    return Err(format!("disallowed extension `.{ext}`"));
                }
            }
            let next_id = (self.files.len() as u64) + 1;
            self.add(UploadFile::new(next_id, item.name, item.bytes))?;
            added += 1;
        }
        Ok(added)
    }

    /// Enqueues `file` after validating count and byte limits.
    ///
    /// # Errors
    /// Returns an error string if queue count or per-file byte limit is exceeded.
    pub fn add(&mut self, file: UploadFile) -> Result<(), String> {
        if self.files.len() >= self.max_count {
            return Err(String::from("upload file count limit exceeded"));
        }
        if file.bytes > self.max_bytes {
            return Err(String::from("upload file size limit exceeded"));
        }
        self.files.push(file);
        Ok(())
    }

    /// Updates upload progress (`0.0..=1.0`) for `id`.
    pub fn set_progress(&mut self, id: u64, progress: f32) {
        if let Some(f) = self.files.iter_mut().find(|f| f.id == id) {
            f.progress = progress.clamp(0.0, 1.0);
        }
    }

    /// Cancels `id`.
    pub fn cancel(&mut self, id: u64) {
        if let Some(f) = self.files.iter_mut().find(|f| f.id == id) {
            f.cancelled = true;
        }
    }

    /// All tracked upload entries.
    #[must_use]
    pub fn files(&self) -> &[UploadFile] {
        &self.files
    }

    /// 按文件名移除一条上传队列记录。
    pub fn remove_file(&mut self, name: &str) -> bool {
        let before = self.files.len();
        self.files.retain(|f| f.name != name);
        self.files.len() < before
    }

    /// 重置指定失败或取消文件的进度为 `0.0` 以便重新上传。
    pub fn retry_file(&mut self, name: &str) -> bool {
        if let Some(f) = self.files.iter_mut().find(|f| f.name == name) {
            f.progress = 0.0;
            f.cancelled = false;
            return true;
        }
        false
    }
}

/// Renders an accessible Upload file queue widget with real visual progress bars.
pub fn upload_view(model: &UploadModel, config: &UiConfig) -> Element {
    upload_view_interactive(model, config, || {}, |_| {}, |_| {})
}

/// 交互式上传队列组件：接线文件选择按钮、真实进度条轨道以及每文件取消/移除操作。
pub fn upload_view_interactive(
    model: &UploadModel,
    config: &UiConfig,
    on_choose: impl Fn() + 'static,
    on_cancel: impl Fn(String) + 'static,
    on_remove: impl Fn(String) + 'static,
) -> Element {
    use std::rc::Rc;

    let theme = config.theme();
    let on_cancel = Rc::new(on_cancel);
    let on_remove = Rc::new(on_remove);
    let mut rows = vec![
        crate::components::widgets::button_view(
            config.text_resolved("upload"),
            crate::components::widgets::Variant::Primary,
            crate::components::widgets::WidgetSize::Sm,
            crate::components::widgets::BaseState::new(),
            config,
            on_choose,
        )
        .key("upload-trigger"),
    ];
    for file in &model.files {
        let pct = (file.progress.clamp(0.0, 1.0) * 100.0).round() as u32;
        let fill_w = (120.0 * file.progress.clamp(0.0, 1.0)).max(2.0);
        let track = Element::row([Element::column([])
            .width(fill_w)
            .height(6.0)
            .radius(3.0)
            .background_token(if file.cancelled {
                ColorToken::Danger
            } else {
                ColorToken::Action
            })])
        .width(120.0)
        .height(6.0)
        .radius(3.0)
        .background_token(ColorToken::Subtle)
        .with_role(Role::ProgressBar)
        .accessibility_state(crate::components::AccessibilityState::Range {
            min: 0.0,
            max: 100.0,
            value: f64::from(file.progress) * 100.0,
        });
        let name_cancel = file.name.clone();
        let name_remove = file.name.clone();
        let cancel_cb = Rc::clone(&on_cancel);
        let remove_cb = Rc::clone(&on_remove);
        rows.push(
            Element::row([
                Element::text(format!("{} ({pct}%)", file.name))
                    .foreground(theme.color(ColorToken::Text).into()),
                track,
                crate::components::widgets::button_view(
                    config.text_resolved("cancel"),
                    crate::components::widgets::Variant::Ghost,
                    crate::components::widgets::WidgetSize::Sm,
                    crate::components::widgets::BaseState::new()
                        .with_disabled(file.cancelled || pct >= 100),
                    config,
                    move || cancel_cb(name_cancel.clone()),
                ),
                crate::components::widgets::button_view(
                    config.text_resolved("remove"),
                    crate::components::widgets::Variant::Ghost,
                    crate::components::widgets::WidgetSize::Sm,
                    crate::components::widgets::BaseState::new(),
                    config,
                    move || remove_cb(name_remove.clone()),
                ),
            ])
            .gap(8.0)
            .key(format!("upload-{}", file.name)),
        );
    }
    Element::column(rows)
        .padding(8.0)
        .gap(6.0)
        .radius(6.0)
        .background_token(ColorToken::Surface)
        .theme(theme)
}

/// Hierarchical option node inside [`CascaderModel`].
#[derive(Debug, Clone)]
pub struct CascaderNode {
    value: String,
    label: String,
    children: Vec<CascaderNode>,
}

impl CascaderNode {
    /// Creates a cascader option node.
    #[must_use]
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            children: Vec::new(),
        }
    }

    /// Appends a child option node.
    #[must_use]
    pub fn with_child(mut self, child: Self) -> Self {
        self.children.push(child);
        self
    }

    /// Option value identifier.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }

    /// Option display label.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Nested child nodes.
    #[must_use]
    pub fn children(&self) -> &[Self] {
        &self.children
    }
}

/// Multi-level path selector model for [`cascader_view`].
#[derive(Debug, Clone)]
pub struct CascaderModel {
    options: Vec<CascaderNode>,
    selected_path: Vec<String>,
}

impl CascaderModel {
    /// Creates a cascader backed by `options`.
    #[must_use]
    pub const fn new(options: Vec<CascaderNode>) -> Self {
        Self {
            options,
            selected_path: Vec::new(),
        }
    }

    /// Selects a hierarchical path of values.
    pub fn select_path(&mut self, path: Vec<String>) {
        self.selected_path = path;
    }

    /// Active selected path.
    #[must_use]
    pub fn selected_path(&self) -> &[String] {
        &self.selected_path
    }
}

/// Renders a Cascader multi-level path selector with cascading columns.
pub fn cascader_view(model: &CascaderModel, config: &UiConfig) -> Element {
    cascader_view_interactive(model, config, |_| {}, || {})
}

/// 交互式多级联选择器：逐级渲染展开列、面包屑选中路径、节点点击钻取与清空按钮。
pub fn cascader_view_interactive(
    model: &CascaderModel,
    config: &UiConfig,
    on_select_path: impl Fn(Vec<String>) + 'static,
    on_clear: impl Fn() + 'static,
) -> Element {
    use std::rc::Rc;

    let on_select = Rc::new(on_select_path);
    let summary = if model.selected_path.is_empty() {
        config.text_resolved("search_placeholder").into_owned()
    } else {
        model.selected_path.join(" / ")
    };

    let mut columns: Vec<Element> = Vec::new();
    let mut level_nodes: &[CascaderNode] = &model.options;
    let mut prefix: Vec<String> = Vec::new();

    for depth in 0..=model.selected_path.len() {
        if level_nodes.is_empty() {
            break;
        }
        let active_val = model.selected_path.get(depth).map(String::as_str);
        let mut next_level: Option<&[CascaderNode]> = None;
        let mut col_items: Vec<Element> = Vec::with_capacity(level_nodes.len());
        for node in level_nodes {
            let selected = active_val == Some(node.value.as_str());
            if selected && !node.children.is_empty() {
                next_level = Some(&node.children);
            }
            let suffix = if node.children.is_empty() { "" } else { " ▸" };
            let mut next_path = prefix.clone();
            next_path.push(node.value.clone());
            let cb = Rc::clone(&on_select);
            col_items.push(
                crate::components::widgets::button_view(
                    format!("{}{suffix}", node.label),
                    if selected {
                        crate::components::widgets::Variant::Primary
                    } else {
                        crate::components::widgets::Variant::Ghost
                    },
                    crate::components::widgets::WidgetSize::Sm,
                    crate::components::widgets::BaseState::new().with_selected(selected),
                    config,
                    move || cb(next_path.clone()),
                )
                .with_role(Role::TreeItem)
                .key(format!("casc-{depth}-{}", node.value)),
            );
        }
        columns.push(
            Element::column(col_items)
                .padding(4.0)
                .gap(2.0)
                .radius(4.0)
                .background_token(ColorToken::Layer)
                .key(format!("casc-col-{depth}")),
        );
        if let (Some(val), Some(children)) = (active_val, next_level) {
            prefix.push(val.to_owned());
            level_nodes = children;
        } else {
            break;
        }
    }

    let header = Element::row([
        Element::text(summary).foreground_token(ColorToken::Text),
        crate::components::widgets::button_view(
            config.text_resolved("clear"),
            crate::components::widgets::Variant::Ghost,
            crate::components::widgets::WidgetSize::Sm,
            crate::components::widgets::BaseState::new()
                .with_disabled(model.selected_path.is_empty()),
            config,
            on_clear,
        ),
    ])
    .gap(8.0);

    Element::column([header, Element::row(columns).gap(6.0)])
        .padding(8.0)
        .gap(6.0)
        .radius(6.0)
        .background_token(ColorToken::Surface)
        .theme(config.theme())
}

/// Hierarchical tree-select model supporting multi-selection.
#[derive(Debug, Clone)]
pub struct TreeSelectModel {
    nodes: Vec<(String, String, usize)>,
    selected: HashSet<String>,
}

impl TreeSelectModel {
    /// Creates a tree-select model from `(id, label, depth)` entries.
    #[must_use]
    pub fn new(nodes: Vec<(String, String, usize)>) -> Self {
        Self {
            nodes,
            selected: HashSet::new(),
        }
    }

    /// Toggles selection of `id`.
    pub fn toggle(&mut self, id: &str) {
        if !self.selected.remove(id) {
            self.selected.insert(id.to_string());
        }
    }

    /// 查询节点是否已选中。
    #[must_use]
    pub fn is_selected(&self, id: &str) -> bool {
        self.selected.contains(id)
    }

    /// 当前选中节点数量。
    #[must_use]
    pub fn selected_count(&self) -> usize {
        self.selected.len()
    }
}

/// Renders a TreeSelect widget with real depth indentation.
pub fn tree_select_view(model: &TreeSelectModel, config: &UiConfig) -> Element {
    tree_select_view_interactive(model, config, |_| {})
}

/// 交互式树选择器：按 `depth` 层级缩进渲染每个树节点并支持点击勾选切换。
pub fn tree_select_view_interactive(
    model: &TreeSelectModel,
    config: &UiConfig,
    on_toggle: impl Fn(String) + 'static,
) -> Element {
    use std::rc::Rc;

    let on_toggle = Rc::new(on_toggle);
    let rows: Vec<Element> = model
        .nodes
        .iter()
        .map(|(id, label, depth)| {
            let checked = model.selected.contains(id);
            let indent = ((*depth).min(8) as f32) * 16.0;
            let mark = if checked { "☑" } else { "☐" };
            let id_owned = id.clone();
            let cb = Rc::clone(&on_toggle);
            let row_btn = crate::components::widgets::button_view(
                format!("{mark} {label}"),
                if checked {
                    crate::components::widgets::Variant::Secondary
                } else {
                    crate::components::widgets::Variant::Ghost
                },
                crate::components::widgets::WidgetSize::Sm,
                crate::components::widgets::BaseState::new().with_selected(checked),
                config,
                move || cb(id_owned.clone()),
            )
            .with_role(Role::TreeItem)
            .key(format!("ts-{id}"));
            if indent > 0.0 {
                Element::row([Element::column([]).width(indent), row_btn]).gap(0.0)
            } else {
                row_btn
            }
        })
        .collect();
    Element::column(rows)
        .padding(6.0)
        .gap(4.0)
        .radius(6.0)
        .background_token(ColorToken::Surface)
        .theme(config.theme())
}

/// Dual-list shuttle transfer model for [`transfer_view`].
#[derive(Debug, Clone)]
pub struct TransferModel {
    left: Vec<String>,
    right: Vec<String>,
}

impl TransferModel {
    /// Creates a transfer widget with all items initially on the left list.
    #[must_use]
    pub const fn new(items: Vec<String>) -> Self {
        Self {
            left: items,
            right: Vec::new(),
        }
    }

    /// Moves `item` from left to right list.
    pub fn move_right(&mut self, item: &str) -> bool {
        if let Some(pos) = self.left.iter().position(|x| x == item) {
            let val = self.left.remove(pos);
            self.right.push(val);
            true
        } else {
            false
        }
    }

    /// 将 `item` 从右侧目标列表移回左侧源列表。
    pub fn move_left(&mut self, item: &str) -> bool {
        if let Some(pos) = self.right.iter().position(|x| x == item) {
            let val = self.right.remove(pos);
            self.left.push(val);
            true
        } else {
            false
        }
    }

    /// 左侧源列表当前项。
    #[must_use]
    pub fn left_items(&self) -> &[String] {
        &self.left
    }

    /// Items currently in the target right list.
    #[must_use]
    pub fn right_items(&self) -> &[String] {
        &self.right
    }
}

/// Renders a dual-list Transfer shuttle widget.
pub fn transfer_view(model: &TransferModel, config: &UiConfig) -> Element {
    transfer_view_interactive(model, config, |_| {}, |_| {})
}

/// 交互式双栏穿梭框：支持点击项双向穿梭（左 → 右 / 右 → 左）与计数标题栏。
pub fn transfer_view_interactive(
    model: &TransferModel,
    config: &UiConfig,
    on_move_right: impl Fn(String) + 'static,
    on_move_left: impl Fn(String) + 'static,
) -> Element {
    use std::rc::Rc;

    let to_right = Rc::new(on_move_right);
    let to_left = Rc::new(on_move_left);

    let mut left_els = vec![
        Element::text(format!("Source ({})", model.left.len()))
            .foreground_token(ColorToken::TextSecondary),
    ];
    for s in &model.left {
        let item = s.clone();
        let cb = Rc::clone(&to_right);
        left_els.push(
            crate::components::widgets::button_view(
                format!("{s}  →"),
                crate::components::widgets::Variant::Ghost,
                crate::components::widgets::WidgetSize::Sm,
                crate::components::widgets::BaseState::new(),
                config,
                move || cb(item.clone()),
            )
            .with_role(Role::ListItem)
            .key(format!("tr-l-{s}")),
        );
    }

    let mut right_els = vec![
        Element::text(format!("Target ({})", model.right.len()))
            .foreground_token(ColorToken::TextSecondary),
    ];
    for s in &model.right {
        let item = s.clone();
        let cb = Rc::clone(&to_left);
        right_els.push(
            crate::components::widgets::button_view(
                format!("←  {s}"),
                crate::components::widgets::Variant::Ghost,
                crate::components::widgets::WidgetSize::Sm,
                crate::components::widgets::BaseState::new(),
                config,
                move || cb(item.clone()),
            )
            .with_role(Role::ListItem)
            .key(format!("tr-r-{s}")),
        );
    }

    Element::row([
        Element::column(left_els)
            .padding(6.0)
            .gap(4.0)
            .radius(4.0)
            .background_token(ColorToken::Layer),
        Element::column(right_els)
            .padding(6.0)
            .gap(4.0)
            .radius(4.0)
            .background_token(ColorToken::Layer),
    ])
    .gap(12.0)
    .padding(8.0)
    .radius(6.0)
    .background_token(ColorToken::Surface)
    .theme(config.theme())
}

/// Free-text autocomplete model with case-insensitive prefix filtering.
#[derive(Debug, Clone)]
pub struct AutoCompleteModel {
    corpus: Vec<String>,
    query: String,
}

impl AutoCompleteModel {
    /// Creates an autocomplete model with suggestion `corpus`.
    #[must_use]
    pub const fn new(corpus: Vec<String>) -> Self {
        Self {
            corpus,
            query: String::new(),
        }
    }

    /// Updates free-text input query.
    pub fn set_query(&mut self, query: impl Into<String>) {
        self.query = query.into();
    }

    /// Filtered matching suggestions.
    #[must_use]
    pub fn suggestions(&self) -> Vec<&str> {
        let q = self.query.to_ascii_lowercase();
        self.corpus
            .iter()
            .filter(|item| item.to_ascii_lowercase().starts_with(&q))
            .map(String::as_str)
            .collect()
    }
}

/// Renders an AutoComplete input with filtered suggestions.
pub fn auto_complete_view(model: &AutoCompleteModel, config: &UiConfig) -> Element {
    auto_complete_view_interactive(model, config, |_| {}, |_| {})
}

/// 交互式自动补全：真实 `Element::text_input` + 可点击候选列表。
pub fn auto_complete_view_interactive(
    model: &AutoCompleteModel,
    config: &UiConfig,
    on_query: impl Fn(String) + 'static,
    on_pick: impl Fn(String) + 'static,
) -> Element {
    use std::rc::Rc;

    let on_pick = Rc::new(on_pick);
    let mut rows = vec![
        Element::text_input(
            config.text_resolved("search_placeholder"),
            Rc::<str>::from(model.query.as_str()),
            on_query,
        )
        .height(34.0)
        .theme(config.theme()),
    ];
    for s in model.suggestions() {
        let val = s.to_owned();
        let cb = Rc::clone(&on_pick);
        rows.push(
            crate::components::widgets::button_view(
                s,
                crate::components::widgets::Variant::Ghost,
                crate::components::widgets::WidgetSize::Sm,
                crate::components::widgets::BaseState::new(),
                config,
                move || cb(val.clone()),
            )
            .with_role(Role::ListItem),
        );
    }
    Element::column(rows)
        .padding(6.0)
        .gap(4.0)
        .radius(6.0)
        .background_token(ColorToken::Surface)
        .theme(config.theme())
}

/// Hour/minute/second time-picker model supporting 12h/24h formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimePickerModel {
    hour: u8,
    minute: u8,
    second: u8,
    use_24h: bool,
}

impl TimePickerModel {
    /// Creates a clamped time-picker state.
    #[must_use]
    pub const fn new(hour: u8, minute: u8, second: u8, use_24h: bool) -> Self {
        Self {
            hour: hour % 24,
            minute: minute % 60,
            second: second % 60,
            use_24h,
        }
    }

    /// 按步长调整小时（循环回绕 `0..24`）。
    pub fn step_hour(&mut self, delta: i32) {
        self.hour = (i32::from(self.hour) + delta).rem_euclid(24) as u8;
    }

    /// Steps minutes forward/backward with wrap-around.
    pub fn step_minute(&mut self, delta: i32) {
        let next = (i32::from(self.minute) + delta).rem_euclid(60) as u8;
        self.minute = next;
    }

    /// 按步长调整秒（循环回绕 `0..60`）。
    pub fn step_second(&mut self, delta: i32) {
        self.second = (i32::from(self.second) + delta).rem_euclid(60) as u8;
    }

    /// 在 12 小时制下切换 AM / PM。
    pub fn toggle_meridiem(&mut self) {
        self.hour = (self.hour + 12) % 24;
    }

    /// 当前小时（`0..24`）。
    #[must_use]
    pub const fn hour(self) -> u8 {
        self.hour
    }

    /// Current minute (`0..60`).
    #[must_use]
    pub const fn minute(self) -> u8 {
        self.minute
    }

    /// 当前秒（`0..60`）。
    #[must_use]
    pub const fn second(self) -> u8 {
        self.second
    }

    /// 返回按 12h/24h 格式化后的时间字符串（12h 自动带 `AM`/`PM`）。
    #[must_use]
    pub fn formatted(self) -> String {
        if self.use_24h {
            format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
        } else {
            let rem = self.hour % 12;
            let h = if rem == 0 { 12 } else { rem };
            let meridiem = if self.hour < 12 { "AM" } else { "PM" };
            format!("{h:02}:{:02}:{:02} {meridiem}", self.minute, self.second)
        }
    }
}

/// Renders a SpinButton-accessible TimePicker widget with 12h AM/PM support.
pub fn time_picker_view(model: &TimePickerModel, config: &UiConfig) -> Element {
    time_picker_view_interactive(model, config, |_| {}, |_| {}, |_| {})
}

/// 交互式时间选择器：时/分/秒步进按钮与 12h AM/PM 展示。
pub fn time_picker_view_interactive(
    model: &TimePickerModel,
    config: &UiConfig,
    on_hour: impl Fn(i32) + 'static,
    on_minute: impl Fn(i32) + 'static,
    on_second: impl Fn(i32) + 'static,
) -> Element {
    use std::rc::Rc;

    let h_cb = Rc::new(on_hour);
    let m_cb = Rc::new(on_minute);
    let s_cb = Rc::new(on_second);
    let h_dec = Rc::clone(&h_cb);
    let m_dec = Rc::clone(&m_cb);
    let s_dec = Rc::clone(&s_cb);

    Element::row([
        crate::components::widgets::button_view(
            "-H",
            crate::components::widgets::Variant::Ghost,
            crate::components::widgets::WidgetSize::Sm,
            crate::components::widgets::BaseState::new(),
            config,
            move || h_dec(-1),
        ),
        crate::components::widgets::button_view(
            "+H",
            crate::components::widgets::Variant::Ghost,
            crate::components::widgets::WidgetSize::Sm,
            crate::components::widgets::BaseState::new(),
            config,
            move || h_cb(1),
        ),
        Element::text(model.formatted())
            .tabular_numbers(true)
            .with_role(Role::SpinButton)
            .foreground_token(ColorToken::Text),
        crate::components::widgets::button_view(
            "-M",
            crate::components::widgets::Variant::Ghost,
            crate::components::widgets::WidgetSize::Sm,
            crate::components::widgets::BaseState::new(),
            config,
            move || m_dec(-1),
        ),
        crate::components::widgets::button_view(
            "+M",
            crate::components::widgets::Variant::Ghost,
            crate::components::widgets::WidgetSize::Sm,
            crate::components::widgets::BaseState::new(),
            config,
            move || m_cb(1),
        ),
        crate::components::widgets::button_view(
            "-S",
            crate::components::widgets::Variant::Ghost,
            crate::components::widgets::WidgetSize::Sm,
            crate::components::widgets::BaseState::new(),
            config,
            move || s_dec(-1),
        ),
        crate::components::widgets::button_view(
            "+S",
            crate::components::widgets::Variant::Ghost,
            crate::components::widgets::WidgetSize::Sm,
            crate::components::widgets::BaseState::new(),
            config,
            move || s_cb(1),
        ),
    ])
    .gap(4.0)
    .padding(6.0)
    .radius(6.0)
    .background_token(ColorToken::Surface)
    .theme(config.theme())
}

/// Start/end date range selector model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateRangePickerModel {
    start: String,
    end: String,
}

impl DateRangePickerModel {
    /// Creates a date range picker from ISO date strings.
    #[must_use]
    pub fn new(start: impl Into<String>, end: impl Into<String>) -> Self {
        Self {
            start: start.into(),
            end: end.into(),
        }
    }

    /// Updates both endpoints.
    pub fn set_range(&mut self, start: impl Into<String>, end: impl Into<String>) {
        self.start = start.into();
        self.end = end.into();
    }

    /// 起始日期字符串。
    #[must_use]
    pub fn start(&self) -> &str {
        &self.start
    }

    /// 结束日期字符串。
    #[must_use]
    pub fn end(&self) -> &str {
        &self.end
    }

    /// 校验起止日期是否为合法 `YYYY-MM-DD` 且 `start <= end`。
    #[must_use]
    pub fn is_valid_iso_range(&self) -> bool {
        fn is_iso(s: &str) -> bool {
            let b = s.as_bytes();
            b.len() == 10
                && b[4] == b'-'
                && b[7] == b'-'
                && b[0..4].iter().all(u8::is_ascii_digit)
                && b[5..7].iter().all(u8::is_ascii_digit)
                && b[8..10].iter().all(u8::is_ascii_digit)
        }
        is_iso(&self.start) && is_iso(&self.end) && self.start <= self.end
    }
}

/// Renders a DateRangePicker view with dual start/end inputs.
pub fn date_range_picker_view(model: &DateRangePickerModel, config: &UiConfig) -> Element {
    date_range_picker_view_interactive(model, config, |_| {}, |_| {}, || {})
}

/// 交互式日期范围选择器：起止双输入框、范围合法性提示与清空按钮。
pub fn date_range_picker_view_interactive(
    model: &DateRangePickerModel,
    config: &UiConfig,
    on_start: impl Fn(String) + 'static,
    on_end: impl Fn(String) + 'static,
    on_clear: impl Fn() + 'static,
) -> Element {
    use std::rc::Rc;

    Element::row([
        Element::text_input(
            config.text_resolved("select_date"),
            Rc::<str>::from(model.start.as_str()),
            on_start,
        )
        .width(120.0)
        .height(34.0)
        .theme(config.theme()),
        Element::text("—").foreground_token(ColorToken::TextSecondary),
        Element::text_input(
            config.text_resolved("select_date"),
            Rc::<str>::from(model.end.as_str()),
            on_end,
        )
        .width(120.0)
        .height(34.0)
        .theme(config.theme()),
        crate::components::widgets::button_view(
            config.text_resolved("clear"),
            crate::components::widgets::Variant::Ghost,
            crate::components::widgets::WidgetSize::Sm,
            crate::components::widgets::BaseState::new(),
            config,
            on_clear,
        ),
    ])
    .gap(6.0)
    .padding(6.0)
    .radius(6.0)
    .background_token(ColorToken::Surface)
    .theme(config.theme())
}

/// Star rating model supporting half-star precision.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RateModel {
    max_stars: u8,
    allow_half: bool,
    value: f32,
}

impl RateModel {
    /// Creates a star rating model.
    #[must_use]
    pub fn new(max_stars: u8, allow_half: bool) -> Self {
        Self {
            max_stars: max_stars.max(1),
            allow_half,
            value: 0.0,
        }
    }

    /// Sets rating value quantized to 0.5 or 1.0 steps.
    pub fn set_value(&mut self, value: f32) {
        let clamped = value.clamp(0.0, f32::from(self.max_stars));
        self.value = if self.allow_half {
            (clamped * 2.0).round() * 0.5
        } else {
            clamped.round()
        };
    }

    /// Current rating value.
    #[must_use]
    pub const fn value(self) -> f32 {
        self.value
    }
}

/// Renders a Slider-accessible Rate widget with per-star glyph indicators.
pub fn rate_view(model: &RateModel, config: &UiConfig) -> Element {
    rate_view_interactive(model, config, |_| {})
}

/// 交互式星级评分：逐星渲染满星/半星/空星按钮，支持点击调整分值。
pub fn rate_view_interactive(
    model: &RateModel,
    config: &UiConfig,
    on_change: impl Fn(f32) + 'static,
) -> Element {
    use std::rc::Rc;

    let cb = Rc::new(on_change);
    let mut stars: Vec<Element> = Vec::with_capacity(usize::from(model.max_stars) + 1);
    for idx in 1..=model.max_stars {
        let idx_f = f32::from(idx);
        let glyph = if model.value >= idx_f {
            "★"
        } else if model.allow_half && model.value + 0.5 >= idx_f {
            "⯨"
        } else {
            "☆"
        };
        let handler = Rc::clone(&cb);
        stars.push(
            crate::components::widgets::button_view(
                glyph,
                if model.value >= idx_f - 0.5 {
                    crate::components::widgets::Variant::Primary
                } else {
                    crate::components::widgets::Variant::Ghost
                },
                crate::components::widgets::WidgetSize::Sm,
                crate::components::widgets::BaseState::new(),
                config,
                move || handler(idx_f),
            )
            .key(format!("rate-star-{idx}")),
        );
    }
    stars.push(
        Element::text(format!("{:.1}/{}", model.value, model.max_stars))
            .foreground_token(ColorToken::TextSecondary),
    );
    Element::row(stars)
        .gap(4.0)
        .padding(4.0)
        .with_role(Role::Slider)
        .theme(config.theme())
}

/// Segmented one-time-passcode (OTP) input model with paste auto-fill.
#[derive(Debug, Clone)]
pub struct OtpInputModel {
    slots: Vec<Option<char>>,
}

impl OtpInputModel {
    /// Creates an OTP input with `digits` slots.
    #[must_use]
    pub fn new(digits: usize) -> Self {
        Self {
            slots: vec![None; digits.clamp(1, 12)],
        }
    }

    /// 设置单个格位的字符。
    pub fn set_slot(&mut self, index: usize, ch: Option<char>) {
        if let Some(slot) = self.slots.get_mut(index) {
            *slot = ch;
        }
    }

    /// Pastes a string across consecutive OTP slots.
    pub fn paste(&mut self, text: &str) {
        for (slot, ch) in self.slots.iter_mut().zip(text.chars()) {
            *slot = Some(ch);
        }
    }

    /// Assembled OTP code string.
    #[must_use]
    pub fn code(&self) -> String {
        self.slots.iter().flatten().collect()
    }
}

/// Renders an OTP segmented input group with editable character boxes.
pub fn otp_input_view(model: &OtpInputModel, config: &UiConfig) -> Element {
    otp_input_view_interactive(model, config, |_, _| {})
}

/// 交互式 OTP 分段验证码输入框：逐格使用真实 `Element::text_input`。
pub fn otp_input_view_interactive(
    model: &OtpInputModel,
    config: &UiConfig,
    on_slot: impl Fn(usize, String) + 'static,
) -> Element {
    use std::rc::Rc;

    let cb = Rc::new(on_slot);
    let boxes: Vec<Element> = model
        .slots
        .iter()
        .enumerate()
        .map(|(idx, ch)| {
            let val = ch.map_or_else(String::new, |c| c.to_string());
            let handler = Rc::clone(&cb);
            Element::text_input("_", Rc::<str>::from(val.as_str()), move |text| {
                handler(idx, text);
            })
            .width(36.0)
            .height(40.0)
            .theme(config.theme())
            .key(format!("otp-{idx}"))
        })
        .collect();
    Element::row(boxes).gap(6.0).theme(config.theme())
}

/// Primary action button paired with secondary dropdown menu items.
#[derive(Debug, Clone)]
pub struct SplitButtonModel {
    primary_label: String,
    menu_items: Vec<String>,
}

impl SplitButtonModel {
    /// Creates a split button model.
    #[must_use]
    pub fn new(primary_label: impl Into<String>, menu_items: Vec<String>) -> Self {
        Self {
            primary_label: primary_label.into(),
            menu_items,
        }
    }

    /// 次级下拉菜单项列表。
    #[must_use]
    pub fn menu_items(&self) -> &[String] {
        &self.menu_items
    }
}

/// Renders a SplitButton primary button + menu trigger.
pub fn split_button_view(model: &SplitButtonModel, config: &UiConfig) -> Element {
    split_button_view_interactive(model, false, config, || {}, || {}, |_| {})
}

/// 交互式分割按钮：主按钮 + 展开菜单触发器 + 可点击下拉菜单列表。
pub fn split_button_view_interactive(
    model: &SplitButtonModel,
    menu_open: bool,
    config: &UiConfig,
    on_primary: impl Fn() + 'static,
    on_toggle_menu: impl Fn() + 'static,
    on_menu_item: impl Fn(usize) + 'static,
) -> Element {
    use std::rc::Rc;

    let mut stack = vec![
        Element::row([
            crate::components::widgets::button_view(
                model.primary_label.as_str(),
                crate::components::widgets::Variant::Primary,
                crate::components::widgets::WidgetSize::Sm,
                crate::components::widgets::BaseState::new(),
                config,
                on_primary,
            ),
            crate::components::widgets::button_view(
                if menu_open { "▴" } else { "▾" },
                crate::components::widgets::Variant::Secondary,
                crate::components::widgets::WidgetSize::Sm,
                crate::components::widgets::BaseState::new().with_selected(menu_open),
                config,
                on_toggle_menu,
            )
            .with_role(Role::MenuItem),
        ])
        .gap(2.0),
    ];
    if menu_open && !model.menu_items.is_empty() {
        let on_item = Rc::new(on_menu_item);
        let items: Vec<Element> = model
            .menu_items
            .iter()
            .enumerate()
            .map(|(idx, label)| {
                let cb = Rc::clone(&on_item);
                crate::components::widgets::button_view(
                    label.as_str(),
                    crate::components::widgets::Variant::Ghost,
                    crate::components::widgets::WidgetSize::Sm,
                    crate::components::widgets::BaseState::new(),
                    config,
                    move || cb(idx),
                )
                .with_role(Role::MenuItem)
                .key(format!("split-item-{idx}"))
            })
            .collect();
        stack.push(
            Element::column(items)
                .padding(4.0)
                .gap(2.0)
                .radius(6.0)
                .background_token(ColorToken::Overlay)
                .with_role(Role::Menu),
        );
    }
    Element::column(stack).gap(4.0).theme(config.theme())
}

/// Result feedback status variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultKind {
    /// Operation succeeded.
    Success,
    /// Informational outcome.
    Info,
    /// Warning outcome.
    Warning,
    /// Error outcome.
    Error,
}

/// Renders a full-panel Result status feedback view.
pub fn result_view(
    kind: ResultKind,
    title: &str,
    description: &str,
    _config: &UiConfig,
) -> Element {
    let badge = match kind {
        ResultKind::Success => "[OK]",
        ResultKind::Info => "[INFO]",
        ResultKind::Warning => "[WARN]",
        ResultKind::Error => "[ERR]",
    };
    Element::column([
        Element::text(format!("{badge} {title}")).with_role(Role::Status),
        Element::text(description),
    ])
    .padding(16.0)
    .gap(8.0)
    .background_token(ColorToken::Layer)
}

/// Inline InfoBar severity level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InfoBarSeverity {
    /// Informational banner.
    Info,
    /// Success banner.
    Success,
    /// Warning banner.
    Warning,
    /// Error banner.
    Error,
}

/// Renders an accessible Alert InfoBar banner.
pub fn info_bar_view(
    severity: InfoBarSeverity,
    message: &str,
    closable: bool,
    _config: &UiConfig,
) -> Element {
    let token = match severity {
        InfoBarSeverity::Info => ColorToken::Info,
        InfoBarSeverity::Success => ColorToken::Success,
        InfoBarSeverity::Warning => ColorToken::Warning,
        InfoBarSeverity::Error => ColorToken::Danger,
    };
    let mut children = vec![
        Element::text(message)
            .with_role(Role::Alert)
            .foreground_token(token),
    ];
    if closable {
        children.push(Element::button("×", || {}));
    }
    Element::row(children)
        .padding(8.0)
        .gap(8.0)
        .background_token(ColorToken::Layer)
}

/// Anchored onboarding CoachMark step state.
#[derive(Debug, Clone)]
pub struct CoachMarkModel {
    target_id: String,
    title: String,
    step: usize,
    total: usize,
}

impl CoachMarkModel {
    /// Creates a coach-mark callout descriptor.
    #[must_use]
    pub fn new(
        target_id: impl Into<String>,
        title: impl Into<String>,
        step: usize,
        total: usize,
    ) -> Self {
        Self {
            target_id: target_id.into(),
            title: title.into(),
            step,
            total: total.max(1),
        }
    }
}

/// Renders a CoachMark guided callout dialog.
pub fn coach_mark_view(model: &CoachMarkModel, _config: &UiConfig) -> Element {
    Element::column([Element::text(format!(
        "{} ({}/{}) -> {}",
        model.title,
        model.step + 1,
        model.total,
        model.target_id
    ))
    .with_role(Role::Dialog)])
    .padding(12.0)
    .background_token(ColorToken::Overlay)
}

/// Multi-step progress workflow model.
#[derive(Debug, Clone)]
pub struct StepsModel {
    labels: Vec<String>,
    current: usize,
}

impl StepsModel {
    /// Creates a Steps workflow model.
    #[must_use]
    pub const fn new(labels: Vec<String>) -> Self {
        Self { labels, current: 0 }
    }

    /// Updates active step index.
    pub fn set_current(&mut self, idx: usize) {
        self.current = idx.min(self.labels.len().saturating_sub(1));
    }
}

/// Renders a horizontal Steps bar.
pub fn steps_view(model: &StepsModel, _config: &UiConfig) -> Element {
    let items: Vec<Element> = model
        .labels
        .iter()
        .enumerate()
        .map(|(i, label)| {
            let prefix = if i < model.current {
                "✓"
            } else if i == model.current {
                "●"
            } else {
                "○"
            };
            Element::text(format!("{prefix} {label}")).with_role(Role::ListItem)
        })
        .collect();
    Element::row(items).gap(12.0).padding(6.0)
}

/// Single chronological entry inside [`timeline_view`].
#[derive(Debug, Clone)]
pub struct TimelineItem {
    timestamp: String,
    content: String,
}

impl TimelineItem {
    /// Creates a timeline entry.
    #[must_use]
    pub fn new(timestamp: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            timestamp: timestamp.into(),
            content: content.into(),
        }
    }
}

/// Renders a vertical Timeline list.
pub fn timeline_view(items: &[TimelineItem], _config: &UiConfig) -> Element {
    let rows: Vec<Element> = items
        .iter()
        .map(|it| {
            Element::text(format!("{} · {}", it.timestamp, it.content)).with_role(Role::ListItem)
        })
        .collect();
    Element::column(rows).gap(6.0).padding(8.0)
}

/// Looping slide carousel model.
#[derive(Debug, Clone)]
pub struct CarouselModel {
    slides: Vec<String>,
    active: usize,
}

impl CarouselModel {
    /// Creates a carousel from slide labels/captions.
    #[must_use]
    pub const fn new(slides: Vec<String>) -> Self {
        Self { slides, active: 0 }
    }

    /// Advances to the next slide with wrap-around.
    pub fn next(&mut self) {
        if !self.slides.is_empty() {
            self.active = (self.active + 1) % self.slides.len();
        }
    }

    /// 切换到上一张幻灯片（循环回绕）。
    pub fn prev(&mut self) {
        if !self.slides.is_empty() {
            self.active = (self.active + self.slides.len() - 1) % self.slides.len();
        }
    }

    /// 跳转到指定索引的幻灯片。
    pub fn go_to(&mut self, index: usize) {
        if !self.slides.is_empty() {
            self.active = index % self.slides.len();
        }
    }

    /// Active slide index.
    #[must_use]
    pub const fn active_index(&self) -> usize {
        self.active
    }
}

/// Renders a Carousel slide panel with prev/next controls and indicators.
pub fn carousel_view(model: &CarouselModel, config: &UiConfig) -> Element {
    carousel_view_interactive(model, config, || {}, || {}, |_| {})
}

/// 交互式轮播组件：上一张/下一张按钮与可点击指示点。
pub fn carousel_view_interactive(
    model: &CarouselModel,
    config: &UiConfig,
    on_prev: impl Fn() + 'static,
    on_next: impl Fn() + 'static,
    on_select: impl Fn(usize) + 'static,
) -> Element {
    use std::rc::Rc;

    let current = model.slides.get(model.active).map_or("", String::as_str);
    let on_select = Rc::new(on_select);
    let dots: Vec<Element> = (0..model.slides.len())
        .map(|idx| {
            let cb = Rc::clone(&on_select);
            let active = idx == model.active;
            crate::components::widgets::button_view(
                if active { "●" } else { "○" },
                if active {
                    crate::components::widgets::Variant::Primary
                } else {
                    crate::components::widgets::Variant::Ghost
                },
                crate::components::widgets::WidgetSize::Sm,
                crate::components::widgets::BaseState::new().with_selected(active),
                config,
                move || cb(idx),
            )
            .key(format!("carousel-dot-{idx}"))
        })
        .collect();
    Element::column([
        Element::row([
            crate::components::widgets::button_view(
                "‹",
                crate::components::widgets::Variant::Secondary,
                crate::components::widgets::WidgetSize::Sm,
                crate::components::widgets::BaseState::new(),
                config,
                on_prev,
            ),
            Element::text(current).foreground_token(ColorToken::Text),
            crate::components::widgets::button_view(
                "›",
                crate::components::widgets::Variant::Secondary,
                crate::components::widgets::WidgetSize::Sm,
                crate::components::widgets::BaseState::new(),
                config,
                on_next,
            ),
        ])
        .gap(12.0),
        Element::row(dots).gap(4.0),
    ])
    .padding(12.0)
    .gap(8.0)
    .radius(8.0)
    .background_token(ColorToken::Layer)
    .theme(config.theme())
}

/// Numeric KPI statistic descriptor.
#[derive(Debug, Clone)]
pub struct StatisticSpec {
    title: String,
    value: String,
    suffix: String,
}

impl StatisticSpec {
    /// Creates a Statistic KPI display spec.
    #[must_use]
    pub fn new(title: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            value: value.into(),
            suffix: String::new(),
        }
    }

    /// Attaches a unit suffix (e.g. `"Hz"`, `"%"`).
    #[must_use]
    pub fn with_suffix(mut self, suffix: impl Into<String>) -> Self {
        self.suffix = suffix.into();
        self
    }
}

/// Renders a tabular-numeral Statistic KPI tile.
pub fn statistic_view(spec: &StatisticSpec, _config: &UiConfig) -> Element {
    Element::column([
        Element::text(spec.title.as_str()).foreground_token(ColorToken::TextSecondary),
        Element::text(format!("{} {}", spec.value, spec.suffix)).tabular_numbers(true),
    ])
    .padding(8.0)
    .background_token(ColorToken::Surface)
}

/// Countdown timer model tracking remaining milliseconds.
#[derive(Debug, Clone, Copy)]
pub struct CountdownModel {
    remaining_ms: u64,
}

impl CountdownModel {
    /// Creates a countdown initialized to `duration_ms`.
    #[must_use]
    pub const fn new(duration_ms: u64) -> Self {
        Self {
            remaining_ms: duration_ms,
        }
    }

    /// Advances countdown by `elapsed_ms`.
    pub fn tick(&mut self, elapsed_ms: u64) {
        self.remaining_ms = self.remaining_ms.saturating_sub(elapsed_ms);
    }

    /// Remaining milliseconds.
    #[must_use]
    pub const fn remaining_ms(self) -> u64 {
        self.remaining_ms
    }
}

/// Renders a tabular Countdown display.
pub fn countdown_view(model: &CountdownModel, _config: &UiConfig) -> Element {
    let secs = model.remaining_ms / 1000;
    Element::text(format!("{:02}:{:02}", secs / 60, secs % 60))
        .tabular_numbers(true)
        .with_role(Role::Status)
}

/// Key/value definition entry for [`descriptions_view`].
#[derive(Debug, Clone)]
pub struct DescriptionsItem {
    label: String,
    value: String,
}

impl DescriptionsItem {
    /// Creates a description list item.
    #[must_use]
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
        }
    }
}

/// Renders a bordered key/value Descriptions grid honoring `columns`.
pub fn descriptions_view(items: &[DescriptionsItem], columns: usize, config: &UiConfig) -> Element {
    let cols = columns.max(1);
    let mut grid_rows: Vec<Element> = Vec::new();
    for chunk in items.chunks(cols) {
        let cells: Vec<Element> = chunk
            .iter()
            .map(|it| {
                Element::row([
                    Element::text(it.label.as_str())
                        .padding(4.0)
                        .background_token(ColorToken::Subtle)
                        .foreground_token(ColorToken::TextSecondary),
                    Element::text(it.value.as_str())
                        .padding(4.0)
                        .foreground_token(ColorToken::Text),
                ])
                .gap(6.0)
            })
            .collect();
        grid_rows.push(Element::row(cells).gap(12.0));
    }
    Element::column(grid_rows)
        .padding(8.0)
        .gap(6.0)
        .radius(6.0)
        .background_token(ColorToken::Surface)
        .theme(config.theme())
}

pub use super::watermark::{WatermarkSpec, watermark_view};

/// Trigger-character mention suggestion model (`@user`, `#issue`).
#[derive(Debug, Clone)]
pub struct MentionModel {
    trigger: char,
    directory: Vec<String>,
    input: String,
}

impl MentionModel {
    /// Creates a Mention autocomplete model.
    #[must_use]
    pub const fn new(trigger: char, directory: Vec<String>) -> Self {
        Self {
            trigger,
            directory,
            input: String::new(),
        }
    }

    /// Updates input string.
    pub fn update_input(&mut self, text: impl Into<String>) {
        self.input = text.into();
    }

    /// Matching mention candidates after the last trigger token.
    #[must_use]
    pub fn candidates(&self) -> Vec<&str> {
        let Some(pos) = self.input.rfind(self.trigger) else {
            return Vec::new();
        };
        let prefix = &self.input[pos + self.trigger.len_utf8()..];
        self.directory
            .iter()
            .filter(|name| name.starts_with(prefix))
            .map(String::as_str)
            .collect()
    }
}

/// Renders a Mention input with candidate suggestions.
pub fn mention_view(model: &MentionModel, config: &UiConfig) -> Element {
    mention_view_interactive(model, config, |_| {}, |_| {})
}

/// 交互式 Mention 输入框：真实 `Element::text_input` + 候选人点击插入按钮。
pub fn mention_view_interactive(
    model: &MentionModel,
    config: &UiConfig,
    on_input: impl Fn(String) + 'static,
    on_pick: impl Fn(String) + 'static,
) -> Element {
    use std::rc::Rc;

    let cb = Rc::new(on_pick);
    let mut rows = vec![
        Element::text_input("@mention", Rc::<str>::from(model.input.as_str()), on_input)
            .height(34.0)
            .theme(config.theme()),
    ];
    for c in model.candidates() {
        let pick_val = format!("{}{c}", model.trigger);
        let handler = Rc::clone(&cb);
        rows.push(
            crate::components::widgets::button_view(
                pick_val.clone(),
                crate::components::widgets::Variant::Ghost,
                crate::components::widgets::WidgetSize::Sm,
                crate::components::widgets::BaseState::new(),
                config,
                move || handler(pick_val.clone()),
            )
            .with_role(Role::ListItem),
        );
    }
    Element::column(rows)
        .padding(6.0)
        .gap(4.0)
        .theme(config.theme())
}

/// Document section scroll-spy anchor navigation model.
#[derive(Debug, Clone)]
pub struct AnchorModel {
    sections: Vec<String>,
    active: Option<String>,
}

impl AnchorModel {
    /// Creates an Anchor table-of-contents model.
    #[must_use]
    pub const fn new(sections: Vec<String>) -> Self {
        Self {
            sections,
            active: None,
        }
    }

    /// Marks `section` active on scroll.
    pub fn set_active(&mut self, section: impl Into<String>) {
        self.active = Some(section.into());
    }
}

/// Renders an Anchor link list.
pub fn anchor_view(model: &AnchorModel, _config: &UiConfig) -> Element {
    let rows: Vec<Element> = model
        .sections
        .iter()
        .map(|s| {
            let active = model.active.as_deref() == Some(s.as_str());
            let mut el = Element::text(s.as_str()).with_role(Role::Link);
            if active {
                el = el.foreground_token(ColorToken::Action);
            }
            el
        })
        .collect();
    Element::column(rows).gap(4.0).padding(6.0)
}

/// Scroll-pinned Affix container model.
#[derive(Debug, Clone, Copy)]
pub struct AffixModel {
    offset_top: f32,
    pinned: bool,
}

impl AffixModel {
    /// Creates an Affix container pinning once `scroll_y >= offset_top`.
    #[must_use]
    pub const fn new(offset_top: f32) -> Self {
        Self {
            offset_top,
            pinned: false,
        }
    }

    /// Updates pinned state from viewport scroll position.
    pub fn on_scroll(&mut self, scroll_y: f32) {
        self.pinned = scroll_y >= self.offset_top;
    }

    /// Whether the element is currently pinned.
    #[must_use]
    pub const fn is_pinned(self) -> bool {
        self.pinned
    }
}

/// Renders an Affix pinned header bar.
pub fn affix_view(model: &AffixModel, label: &str, _config: &UiConfig) -> Element {
    let token = if model.pinned {
        ColorToken::Overlay
    } else {
        ColorToken::Surface
    };
    Element::text(label).padding(6.0).background_token(token)
}

/// Scroll-threshold BackTop button model.
#[derive(Debug, Clone, Copy)]
pub struct BackTopModel {
    visibility_height: f32,
    visible: bool,
}

impl BackTopModel {
    /// Creates a BackTop visibility model.
    #[must_use]
    pub const fn new(visibility_height: f32) -> Self {
        Self {
            visibility_height,
            visible: false,
        }
    }

    /// Updates visibility from viewport `scroll_y`.
    pub fn on_scroll(&mut self, scroll_y: f32) {
        self.visible = scroll_y >= self.visibility_height;
    }

    /// Whether BackTop button should be shown.
    #[must_use]
    pub const fn is_visible(self) -> bool {
        self.visible
    }
}

/// Renders a BackTop button.
pub fn back_top_view(model: &BackTopModel, _config: &UiConfig) -> Element {
    let label = if model.visible { "↑ Top" } else { "" };
    Element::button(label, || {})
}

/// Multi-step guided product Tour overlay model.
#[derive(Debug, Clone)]
pub struct TourModel {
    steps: Vec<String>,
    current: usize,
}

impl TourModel {
    /// Creates a guided tour model.
    #[must_use]
    pub const fn new(steps: Vec<String>) -> Self {
        Self { steps, current: 0 }
    }

    /// Advances to the next tour step.
    pub fn next(&mut self) {
        if self.current + 1 < self.steps.len() {
            self.current += 1;
        }
    }

    /// 返回上一步引导步骤。
    pub fn prev(&mut self) {
        self.current = self.current.saturating_sub(1);
    }
}

/// Renders a Tour step dialog with navigation buttons.
pub fn tour_view(model: &TourModel, config: &UiConfig) -> Element {
    tour_view_interactive(model, config, || {}, || {}, || {})
}

/// 交互式引导 Tour 对话框：步骤进度 + 上一步 / 下一步 / 关闭按钮。
pub fn tour_view_interactive(
    model: &TourModel,
    config: &UiConfig,
    on_prev: impl Fn() + 'static,
    on_next: impl Fn() + 'static,
    on_close: impl Fn() + 'static,
) -> Element {
    let step_text = model.steps.get(model.current).map_or("", String::as_str);
    let total = model.steps.len().max(1);
    Element::column([
        Element::text(format!("{} ({}/{})", step_text, model.current + 1, total))
            .foreground_token(ColorToken::Text),
        Element::row([
            crate::components::widgets::button_view(
                config.text_resolved("back"),
                crate::components::widgets::Variant::Ghost,
                crate::components::widgets::WidgetSize::Sm,
                crate::components::widgets::BaseState::new().with_disabled(model.current == 0),
                config,
                on_prev,
            ),
            crate::components::widgets::button_view(
                config.text_resolved("forward"),
                crate::components::widgets::Variant::Primary,
                crate::components::widgets::WidgetSize::Sm,
                crate::components::widgets::BaseState::new()
                    .with_disabled(model.current + 1 >= total),
                config,
                on_next,
            ),
            crate::components::widgets::button_view(
                config.text_resolved("close"),
                crate::components::widgets::Variant::Secondary,
                crate::components::widgets::WidgetSize::Sm,
                crate::components::widgets::BaseState::new(),
                config,
                on_close,
            ),
        ])
        .gap(6.0),
    ])
    .padding(12.0)
    .gap(8.0)
    .radius(8.0)
    .background_token(ColorToken::Overlay)
    .with_role(Role::Dialog)
    .theme(config.theme())
}

/// Zoomable/rotatable multi-image lightbox preview model.
#[derive(Debug, Clone)]
pub struct ImagePreviewModel {
    sources: Vec<String>,
    index: usize,
    zoom: f32,
    rotation_deg: u16,
}

impl ImagePreviewModel {
    /// Creates an image preview lightbox model.
    #[must_use]
    pub const fn new(sources: Vec<String>) -> Self {
        Self {
            sources,
            index: 0,
            zoom: 1.0,
            rotation_deg: 0,
        }
    }

    /// Multiplies zoom clamped to `0.25..=8.0`.
    pub fn zoom_by(&mut self, factor: f32) {
        if factor.is_finite() && factor > 0.0 {
            self.zoom = (self.zoom * factor).clamp(0.25, 8.0);
        }
    }

    /// Rotates clockwise by 90 degrees.
    pub fn rotate_90(&mut self) {
        self.rotation_deg = (self.rotation_deg + 90) % 360;
    }

    /// 切换到下一张图片。
    pub fn next(&mut self) {
        if !self.sources.is_empty() {
            self.index = (self.index + 1) % self.sources.len();
        }
    }

    /// 切换到上一张图片。
    pub fn prev(&mut self) {
        if !self.sources.is_empty() {
            self.index = (self.index + self.sources.len() - 1) % self.sources.len();
        }
    }

    /// 重置缩放与旋转角度。
    pub fn reset(&mut self) {
        self.zoom = 1.0;
        self.rotation_deg = 0;
    }
}

/// Renders an ImagePreview lightbox dialog with zoom/rotate/close toolbar.
pub fn image_preview_view(model: &ImagePreviewModel, config: &UiConfig) -> Element {
    image_preview_view_interactive(model, None, config, |_| {}, || {}, || {})
}

/// 交互式图片预览灯箱：可选真实 `Bitmap` 画面 + 放大/缩小/旋转/关闭工具栏。
pub fn image_preview_view_interactive(
    model: &ImagePreviewModel,
    bitmap: Option<apex::scene::Bitmap>,
    config: &UiConfig,
    on_zoom: impl Fn(f32) + 'static,
    on_rotate: impl Fn() + 'static,
    on_close: impl Fn() + 'static,
) -> Element {
    use std::rc::Rc;

    let src = model.sources.get(model.index).map_or("", String::as_str);
    let zoom_cb = Rc::new(on_zoom);
    let zoom_out = Rc::clone(&zoom_cb);
    let mut children = Vec::new();
    if let Some(bmp) = bitmap {
        children.push(
            Element::bitmap(bmp)
                .width(240.0 * model.zoom.clamp(0.25, 2.0))
                .height(160.0 * model.zoom.clamp(0.25, 2.0))
                .accessibility_label(src.to_owned()),
        );
    }
    children.push(Element::text(format!(
        "{src} ({:.0}%, {}°)",
        model.zoom * 100.0,
        model.rotation_deg
    )));
    children.push(
        Element::row([
            crate::components::widgets::button_view(
                "-",
                crate::components::widgets::Variant::Secondary,
                crate::components::widgets::WidgetSize::Sm,
                crate::components::widgets::BaseState::new(),
                config,
                move || zoom_out(0.8),
            ),
            crate::components::widgets::button_view(
                "+",
                crate::components::widgets::Variant::Secondary,
                crate::components::widgets::WidgetSize::Sm,
                crate::components::widgets::BaseState::new(),
                config,
                move || zoom_cb(1.25),
            ),
            crate::components::widgets::button_view(
                "↻ 90°",
                crate::components::widgets::Variant::Secondary,
                crate::components::widgets::WidgetSize::Sm,
                crate::components::widgets::BaseState::new(),
                config,
                on_rotate,
            ),
            crate::components::widgets::button_view(
                config.text_resolved("close"),
                crate::components::widgets::Variant::Danger,
                crate::components::widgets::WidgetSize::Sm,
                crate::components::widgets::BaseState::new(),
                config,
                on_close,
            ),
        ])
        .gap(6.0),
    );
    Element::column(children)
        .with_role(Role::Dialog)
        .padding(12.0)
        .gap(8.0)
        .radius(8.0)
        .background_token(ColorToken::Overlay)
        .theme(config.theme())
}
