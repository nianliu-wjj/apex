use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::{Rc, Weak};
use std::time::Instant;

use apex::core::{CursorStyle, NodeId, PhysicalSize, Point, Rect, Rgba};
use apex::layout::style::FlexDirection;
use apex::layout::style_helpers::percent;
use apex::layout::{
    LayoutDomainKind, LayoutDomainManager, LayoutTree, Size, Style, has_definite_box,
};
use apex::reactive::{Owner, Reactive};
use apex::scene::{Bitmap, BlendMode, DirtyBoundary, LayerSpec, Node, Scene};
use apex::text::{MAX_TEXT_BYTES, MeasurementCache, TextLineHeight, TextSystem};

use crate::components::component::{Scope, Updates};
use crate::components::config::Direction;
use crate::components::edit::{Edit, valid_text};
use crate::components::element::{AccessibilityData, PaintStyle};
use crate::components::focus::{Modal, Trap};
use crate::components::paint::Geometry;
use crate::components::pointer::{Handlers, Press};
use crate::components::theme::{ColorSource, PointerStyle, SystemPreferences};
use crate::components::widgets::{
    animated_container::ContainerTrack,
    animated_layout::{LayoutFlip, LayoutGroup},
    number_animation::NumberTrack,
    particle_system::ParticleTrack,
    shared_element::SharedTrack,
};
use crate::components::{AccessibilityState, Element, Role, Theme, UiError};
use crate::fast_hash::FastMap;

/// Resolved vertical scrollbar track and thumb rectangles in window-logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollbarGeometry {
    track: Rect,
    thumb: Rect,
    max_offset: f64,
}

impl ScrollbarGeometry {
    /// Full vertical track rectangle along the trailing edge of the scroll viewport.
    #[must_use]
    pub const fn track(self) -> Rect {
        self.track
    }

    /// Proportional thumb rectangle reflecting the current viewport-to-content ratio and scroll offset.
    #[must_use]
    pub const fn thumb(self) -> Rect {
        self.thumb
    }

    /// Translates a vertical thumb drag delta (in logical pixels) into a scroll offset delta.
    #[must_use]
    pub fn offset_delta_for_drag(self, thumb_delta_y: f32) -> f64 {
        let travel = f64::from((self.track.size()[1] - self.thumb.size()[1]).max(0.0));
        if travel <= f64::EPSILON || !thumb_delta_y.is_finite() {
            return 0.0;
        }
        (f64::from(thumb_delta_y) / travel) * self.max_offset
    }
}

pub(crate) fn compute_scrollbar_geometry(
    bounds: Rect,
    offset: f64,
    max: f64,
) -> Option<ScrollbarGeometry> {
    if max <= 0.0 || !max.is_finite() {
        return None;
    }
    let [left, top, right, bottom] = bounds.edges();
    let viewport_h = (bottom - top).max(0.0);
    let viewport_w = (right - left).max(0.0);
    if viewport_h < 8.0 || viewport_w < 8.0 {
        return None;
    }
    const BAR_WIDTH: f32 = 6.0;
    const MARGIN: f32 = 2.0;
    const MIN_THUMB: f32 = 16.0;
    let track = Rect::from_edges(
        (right - BAR_WIDTH - MARGIN).max(left),
        top + MARGIN,
        (right - MARGIN).max(left + 1.0),
        bottom - MARGIN,
    )?;
    let track_h = track.size()[1];
    let content_h = f64::from(viewport_h) + max;
    let ratio = (f64::from(viewport_h) / content_h).clamp(0.05, 1.0) as f32;
    let thumb_h = (track_h * ratio).clamp(MIN_THUMB.min(track_h), track_h);
    let progress = (offset / max).clamp(0.0, 1.0) as f32;
    let thumb_top = track.edges()[1] + (track_h - thumb_h) * progress;
    let thumb = Rect::from_edges(
        track.edges()[0],
        thumb_top,
        track.edges()[2],
        thumb_top + thumb_h,
    )?;
    Some(ScrollbarGeometry {
        track,
        thumb,
        max_offset: max,
    })
}

const fn to_taffy_direction(dir: Direction) -> apex::layout::style::Direction {
    match dir {
        Direction::Ltr => apex::layout::style::Direction::Ltr,
        Direction::Rtl => apex::layout::style::Direction::Rtl,
    }
}

const MAX_DEPTH: usize = 128;

/// Cumulative component projection work, independent of the render backend.
#[derive(
    Debug,
    Default,
    Clone,
    Copy,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
#[non_exhaustive]
pub struct UiStats {
    /// Layout and geometry CPU time for the most recent UI synchronization.
    last_layout_time: std::time::Duration,
    /// Visual projection CPU time for the most recent UI synchronization.
    last_paint_time: std::time::Duration,
    /// Number of nodes reprojected by the most recent UI synchronization.
    last_geometry_nodes: usize,
    layouts: u64,
    painted: u64,
}

/// A retained UI rooted in one scene. Use the same scene for all operations and do
/// not edit its managed nodes directly. Dropping the UI disposes its owned effects;
/// call [`Self::unmount`] to remove its nodes from a scene that will remain live.
pub struct Ui {
    pub(crate) root: NodeId,
    pub(crate) nodes: FastMap<NodeId, Mounted>,
    pub(crate) layout: LayoutTree,
    pub(crate) layout_domains: LayoutDomainManager,
    pub(crate) text: TextSystem,
    pub(crate) measure_cache: MeasurementCache,
    pub(crate) layout_dirty: bool,
    pub(crate) geometry_dirty: bool,
    /// 仅需刷新自身子树几何的滚动根节点（无需整树几何重算）。
    pub(crate) geometry_roots: Vec<NodeId>,
    /// 本帧增量重排涉及的边界节点累计表。
    pub(crate) incremental_boundaries: Vec<NodeId>,
    /// 本帧是否发生过整树重排。
    pub(crate) layout_full_this_frame: bool,
    pub(crate) transform_dirty: BTreeSet<NodeId>,
    pub(crate) paint_dirty: BTreeSet<NodeId>,
    pub(crate) shimmers: BTreeSet<NodeId>,
    // The animation epoch and last sampled instant for visible placeholders.
    pub(crate) shimmer_times: Option<(Instant, Instant)>,
    pub(crate) container_tracks: BTreeMap<NodeId, ContainerTrack>,
    /// 每个有 `transition-*` 配置的节点的过渡状态机。
    pub(crate) transition_tracks: BTreeMap<NodeId, crate::components::css::CssTransitionState>,
    /// 过渡的下一次采样截止时刻。
    pub(crate) transition_deadline: Option<Instant>,
    pub(crate) container_deadline: Option<Instant>,
    pub(crate) layout_groups: BTreeMap<NodeId, LayoutGroup>,
    pub(crate) layout_flips: BTreeMap<NodeId, LayoutFlip>,
    pub(crate) layout_deadline: Option<Instant>,
    pub(crate) particle_tracks: BTreeMap<NodeId, ParticleTrack>,
    pub(crate) particle_deadline: Option<Instant>,
    pub(crate) number_tracks: BTreeMap<NodeId, NumberTrack>,
    pub(crate) number_deadline: Option<Instant>,
    pub(crate) shared_tracks: BTreeMap<NodeId, SharedTrack>,
    pub(crate) shared_deadline: Option<Instant>,
    /// 最近一次主按钮按下时的连续点击计数（由 `ClickTracker` 透传，供双击/三击与 `Ui::response` 消费）。
    pub(crate) last_click_count: u8,
    /// 本帧内各节点触发的点击次数快照（供 `Ui::response` 读取）。
    pub(crate) frame_clicks: HashMap<NodeId, u8>,
    /// 本帧内各节点接收的滚动增量快照（供 `Ui::response` 读取）。
    pub(crate) frame_scrolls: HashMap<NodeId, f32>,
    /// 当前活跃的明暗主题渐变状态机（自动在 `sync_at` 采样并并入 `animation_deadline`）。
    pub(crate) active_theme_transition: Option<crate::components::ThemeTransition>,
    /// 主题渐变下一次采样截止时刻。
    pub(crate) theme_transition_deadline: Option<Instant>,
    pub(crate) viewport: Option<(PhysicalSize, f64)>,
    pub(crate) watermark_portal_count: usize,
    pub(crate) fixed_portal_count: usize,
    pub(crate) fixed_container_count: usize,
    pub(crate) portal_source_ordered: bool,
    pub(crate) stats: UiStats,
    pub(crate) focused: Option<NodeId>,
    pub(crate) keyboard_pressed: Option<NodeId>,
    pub(crate) focus_visible: bool,
    pub(crate) traps: Vec<Trap>,
    pub(crate) modals: BTreeMap<NodeId, Box<Modal>>,
    pub(crate) window_active: bool,
    pub(crate) caps_lock: Option<bool>,
    pub(crate) theme: Theme,
    pub(crate) preferences: SystemPreferences,
    pub(crate) pointer: PointerStyle,
    pub(crate) press: Option<Press>,
    pub(crate) file_hover: Option<NodeId>,
    pub(crate) pending_tree_focus: Option<(NodeId, usize)>,
    pub(crate) virtual_lists: BTreeSet<NodeId>,
    /// 宿主级类型擦除私有状态表（对齐 CPUI `ui.local::<T>`）。
    locals: crate::components::EmbeddedSlotStore,
    /// 可选挂载的运行时 CSS 样式引擎（`GAP-ANALYSIS` §3.2）。
    pub(crate) style_engine: Option<crate::components::css::StyleEngine>,
    /// 触控长按与句柄拖拽选区状态机（#89 主链路接线）。
    touch_selection: crate::components::touch_select::TouchSelection,
    reactive: Reactive,
    updates: Updates,
}

pub(crate) struct Mounted {
    pub(crate) key: Option<Rc<str>>,
    pub(crate) role: Role,
    pub(crate) label: Option<Rc<str>>,
    pub(crate) disabled: bool,
    pub(crate) cursor: Option<CursorStyle>,
    pub(crate) edit: Option<Edit>,
    pub(crate) editor_line: Option<Box<crate::components::widgets::code_editor::EditorLine>>,
    pub(crate) bitmap: Option<Bitmap>,
    /// 已挂载的矢量帧（SVG 视图）。绘制时按当前几何与主题重新缩放/着色。
    pub(crate) vector: Option<crate::components::svg_view::VectorSpec>,
    pub(crate) watermark_cache: Option<Box<crate::components::widgets::watermark::CachedTile>>,
    pub(crate) watermark_portal:
        Option<Box<crate::components::widgets::watermark::WatermarkPortal>>,
    pub(crate) fixed_portal: Option<NodeId>,
    pub(crate) handlers: Handlers,
    pub(crate) browser_button_keys: bool,
    pub(crate) activate: Option<Rc<dyn Fn()>>,
    accessibility: Option<Box<AccessibilityData>>,
    pub(crate) children: Vec<NodeId>,
    pub(crate) parent: Option<NodeId>,
    pub(crate) scroll: Scroll,
    pub(crate) tree_item: Option<Box<crate::components::virtual_tree::TreeItem>>,
    pub(crate) rows: Option<Box<crate::components::virtual_list::Rows>>,
    pub(crate) logical_column: Option<usize>,
    pub(crate) table_column_count: Option<usize>,
    owner: Rc<Owner>,
    pub(crate) depth: usize,
    pub(crate) scope: Option<Rc<Scope>>,
    context: Weak<Scope>,
    pub(crate) style: Style,
    pub(crate) paint: PaintStyle,
    pub(crate) theme: Option<Theme>,
    pub(crate) explicit_direction: Option<Direction>,
    pub(crate) effective_direction: Direction,
    pub(crate) show_scrollbar: bool,
    pub(crate) keyboard_scroll: bool,
    pub(crate) font_size: f32,
    pub(crate) font_weight: u16,
    pub(crate) font_family: Option<Rc<str>>,
    pub(crate) tabular_numbers: bool,
    pub(crate) italic: bool,
    pub(crate) line_height: TextLineHeight,
    /// 行数限制推导出的块高上限（逻辑像素）。由 `line-clamp-N` / `truncate` 产生。
    pub(crate) max_height: Option<f32>,
    /// 行数限制的原始行数，用于在整形层截断。
    pub(crate) max_rows: Option<u16>,
    /// `sticky_top` 的纵向贴附约束。
    pub(crate) sticky: Option<crate::components::StickyAxis>,
    /// 本帧的过渡采样结果（由 `Ui::sync` 写入，绘制路径读取）。
    pub(crate) transition_sample: Option<crate::components::css::TransitionSample>,
    /// `text-*` 四态水平对齐。
    pub(crate) alignment: Option<apex::text::LineAlignment>,
    pub(crate) classes: Option<Rc<str>>,
    pub(crate) ink: Vec<NodeId>,
    pub(crate) geometry: Geometry,
    /// Cached glyph quads for the node's main text run, reused while only the origin shifts.
    /// Effective theme after ancestor inheritance, kept in sync by `invalidate_theme`.
    pub(crate) resolved_theme: crate::components::Theme,
    pub(crate) visual_translation: [f32; 2],
    pub(crate) content_rev: u64,
    pub(crate) dirty_boundary: DirtyBoundary,
    pub(crate) relayout_boundary: bool,
}

#[derive(Default)]
pub(crate) struct Scroll {
    pub(crate) offset: f64,
    pub(crate) max: f64,
    pub(crate) x: f64,
    pub(crate) x_max: f64,
}

/// One scroll command, shared by keyboard and assistive input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollStep {
    /// Move up a small increment.
    Up,
    /// Move down a small increment.
    Down,
    /// Move up by the visible viewport height.
    PageUp,
    /// Move down by the visible viewport height.
    PageDown,
    /// Move left a small increment.
    Left,
    /// Move right a small increment.
    Right,
    /// Move left by the visible viewport width.
    PageLeft,
    /// Move right by the visible viewport width.
    PageRight,
    /// Move to the beginning of the content.
    Start,
    /// Move to the end of the content.
    End,
}

impl Ui {
    /// Creates an empty UI with a private root in the supplied scene. To drive reactive components, use [`Self::with_reactive`].
    /// # Errors
    /// Returns an error if either the scene or the layout engine rejects the root.
    /// 读取某节点当前的过渡**目标**背景色（用于诊断与测试）。
    #[must_use]
    pub fn transition_target_background(&self, id: NodeId) -> Option<apex::core::Rgba> {
        self.nodes.get(&id)?.paint.transition_background
    }

    /// 读取某节点本帧的过渡采样；没有过渡或不存在的节点返回 `None`。
    #[must_use]
    pub fn transition_sample(
        &self,
        id: NodeId,
    ) -> Option<crate::components::css::TransitionSample> {
        self.nodes.get(&id)?.transition_sample
    }

    /// 计算某节点的 sticky 平移量（若它是 sticky 元素）。
    ///
    /// 全部使用**窗口坐标**：`bounds()` 已经包含滚动平移，因此只需把元素矩形与滚动
    /// 容器可视矩形一起交给 [`crate::components::sticky_translation`]，无需再做内容坐标换算。
    /// （最初版本把可视区减掉了滚动偏移，导致两个矩形处于不同坐标系，未滚动时也会
    /// 误判为「贴住」。）
    ///
    /// 没有 sticky 约束或没有滚动祖先时返回 `None`。
    #[must_use]
    pub fn sticky_offset(&self, id: NodeId) -> Option<crate::components::StickyRect> {
        let axis = self.nodes.get(&id)?.sticky?;
        let bounds = self.bounds(id)?;
        // 向上找最近的滚动祖先。
        let mut cursor = self.nodes.get(&id)?.parent;
        while let Some(ancestor) = cursor {
            let node = self.nodes.get(&ancestor)?;
            if node.is_scrollable()
                && let Some(viewport) = self.visible_bounds(ancestor)
            {
                return Some(crate::components::sticky_translation(
                    bounds,
                    viewport,
                    axis,
                    crate::components::StickyAxis::default(),
                ));
            }
            cursor = node.parent;
        }
        None
    }

    /// 记录由平台 `ClickTracker` 计算的最新连续点击次数（1=单击，2=双击，3=三击）。
    pub fn record_pointer_click_count(&mut self, count: u8) {
        self.last_click_count = count.max(1);
    }

    /// 返回最近一次主按钮按下记录的连续点击次数。
    #[must_use]
    pub const fn last_click_count(&self) -> u8 {
        self.last_click_count
    }

    /// 清除本帧聚合的点击与滚动响应快照（在每帧末或新交互批次开始前调用）。
    pub fn clear_frame_responses(&mut self) {
        self.frame_clicks.clear();
        self.frame_scrolls.clear();
    }

    /// 返回当前 UI 根生效的主题。
    pub const fn active_theme(&self) -> Theme {
        self.theme
    }

    /// 启动明暗主题平滑渐变过渡；后续 `sync_at` 将自动按 OKLab 插值采样并更新主题。
    pub fn start_theme_transition(
        &mut self,
        mut transition: crate::components::ThemeTransition,
        now: Instant,
    ) {
        if !transition.is_running() {
            transition.start(now);
        }
        self.theme_transition_deadline = Some(now);
        self.active_theme_transition = Some(transition);
        self.paint_dirty.insert(self.root);
    }

    /// 读取某个节点的交互结果快照。
    ///
    /// 聚合 `Ui` 内部已经维护的悬停/按下/焦点/禁用/点击次数/滚动增量状态，供自定义控件与测试以一致
    /// 方式读取，不引入新的状态来源。节点不存在时返回 `None`。
    #[must_use]
    pub fn response(&self, id: NodeId) -> Option<crate::components::Response> {
        let node = self.nodes.get(&id)?;
        let focused = self.focused == Some(id);
        let clicked = self.frame_clicks.get(&id).copied().unwrap_or(0);
        let scroll_delta = self.frame_scrolls.get(&id).copied().unwrap_or(0.0);
        Some(
            crate::components::Response::new(self.pointer.position)
                .with_hovered(self.pointer.hovered == Some(id))
                .with_pressed(self.is_pressed(id))
                .with_focus(focused, self.focus_visible)
                .with_disabled(node.disabled)
                .with_clicked(clicked)
                .with_scroll_delta(scroll_delta),
        )
    }

    /// 取走自上次调用以来新增的字形图集脏区，并解析出所属页位图。
    ///
    /// 返回 `(bitmap, rect)`：`bitmap` 是要上传的目标纹理，`rect` 描述子区域。
    /// GPU 宿主可据此只上传变化区域；软件后端不使用该接口（它直接读 CPU 侧图集）。
    #[must_use]
    pub fn take_atlas_dirty_regions(
        &mut self,
    ) -> Vec<(apex::scene::Bitmap, apex::text::AtlasDirtyRect)> {
        self.text.take_atlas_dirty_regions()
    }

    /// 注册一份字体数据，使其可用于后续整形与光栅化。
    ///
    /// Web 与嵌入式宿主没有「系统字体」可发现，必须由宿主显式注入。
    /// 注册后需要重建文本测量缓存，因此调用方应在下一帧触发一次完整同步。
    ///
    /// # Errors
    /// 字体数据无法解析、超出大小预算或重复注册同一个别名时返回
    /// [`apex::text::TextError`]。
    pub fn register_font(&mut self, bytes: Vec<u8>) -> Result<(), apex::text::TextError> {
        self.text.register_font(bytes)?;
        // 字体集会改变字形度量：丢弃测量缓存并标记几何脏，避免沿用旧宽度。
        self.measure_cache.clear();
        self.layout_dirty = true;
        self.geometry_dirty = true;
        Ok(())
    }

    /// Creates a retained UI rooted at a fresh root node in `scene`, using `text` for shaping.
    pub fn new(scene: &mut Scene, text: TextSystem) -> Result<Self, UiError> {
        Self::with_reactive(scene, text, Reactive::default())
    }

    /// Creates a UI sharing the graph that drives its component builders.
    /// After setting the view, flush `reactive` and call [`Self::apply_component_updates`]
    /// until neither has work, then call [`Self::sync`]. `ViewHost` does this automatically.
    /// # Errors
    /// Returns an error if either the scene or the layout engine rejects the root.
    pub fn with_reactive(
        scene: &mut Scene,
        text: TextSystem,
        reactive: Reactive,
    ) -> Result<Self, UiError> {
        let root = scene.insert(None, Node::default())?;
        let element = Element::column([]).layout(Style {
            size: Size {
                width: percent(1.0),
                height: percent(1.0),
            },
            flex_direction: FlexDirection::Column,
            ..Style::default()
        });
        let layout = match LayoutTree::new(root, layout_style_for(&element).0) {
            Ok(layout) => layout,
            Err(error) => {
                scene.remove(root)?;
                return Err(error.into());
            }
        };
        let mut layout_domains = LayoutDomainManager::new();
        layout_domains.register_domain(root, LayoutDomainKind::Root, false, false);
        let mounted = Mounted::new(element, Rc::new(Owner::default()), 0, None, Weak::new());
        Ok(Self {
            root,
            nodes: FastMap::from_iter([(root, mounted)]),
            layout,
            layout_domains,
            text,
            measure_cache: MeasurementCache::default(),
            layout_dirty: true,
            geometry_dirty: false,
            geometry_roots: Vec::new(),
            incremental_boundaries: Vec::new(),
            layout_full_this_frame: false,
            transform_dirty: BTreeSet::new(),
            paint_dirty: BTreeSet::new(),
            shimmers: BTreeSet::new(),
            shimmer_times: None,
            container_tracks: BTreeMap::new(),
            transition_tracks: BTreeMap::new(),
            transition_deadline: None,
            container_deadline: None,
            layout_groups: BTreeMap::new(),
            layout_flips: BTreeMap::new(),
            layout_deadline: None,
            particle_tracks: BTreeMap::new(),
            particle_deadline: None,
            number_tracks: BTreeMap::new(),
            number_deadline: None,
            shared_tracks: BTreeMap::new(),
            shared_deadline: None,
            last_click_count: 1,
            frame_clicks: HashMap::new(),
            frame_scrolls: HashMap::new(),
            active_theme_transition: None,
            theme_transition_deadline: None,
            viewport: None,
            watermark_portal_count: 0,
            fixed_portal_count: 0,
            fixed_container_count: 0,
            portal_source_ordered: false,
            stats: UiStats::default(),
            focused: None,
            keyboard_pressed: None,
            focus_visible: false,
            traps: Vec::new(),
            modals: BTreeMap::new(),
            window_active: true,
            caps_lock: None,
            theme: Theme::default(),
            preferences: SystemPreferences::default(),
            pointer: PointerStyle::default(),
            press: None,
            file_hover: None,
            pending_tree_focus: None,
            virtual_lists: BTreeSet::new(),
            locals: crate::components::EmbeddedSlotStore::default(),
            style_engine: None,
            touch_selection: crate::components::touch_select::TouchSelection::new(),
            reactive,
            updates: Updates::default(),
        })
    }

    /// 访问或初始化类型擦除的组件私有状态（对齐 CPUI `ui.local::<T>(key, init)`）。
    pub fn local<T: 'static>(
        &mut self,
        key: impl std::hash::Hash,
        init: impl FnOnce() -> T,
    ) -> &mut T {
        self.locals.embed(key, init)
    }

    /// 推进局部状态帧计数并回收超过 1 帧未被引用的条目。
    pub fn gc_locals(&mut self) -> (usize, usize) {
        self.locals.begin_frame();
        self.locals.end_frame_gc()
    }

    /// 绑定运行时 CSS [`crate::components::css::StyleEngine`] 并标记整棵树需要重绘与重排。
    pub fn set_style_engine(&mut self, engine: Option<crate::components::css::StyleEngine>) {
        self.style_engine = engine;
        self.layout_dirty = true;
        self.geometry_dirty = true;
        let ids: Vec<NodeId> = self.nodes.keys().copied().collect();
        self.paint_dirty.extend(ids);
    }

    /// 读取当前绑定的运行时 CSS 样式引擎。
    #[must_use]
    pub const fn style_engine(&self) -> Option<&crate::components::css::StyleEngine> {
        self.style_engine.as_ref()
    }

    /// 访问触控选区与句柄拖拽状态机（#89 `touch_select` 主链路接线）。
    #[must_use]
    pub const fn touch_selection(&self) -> &crate::components::touch_select::TouchSelection {
        &self.touch_selection
    }

    /// 可变访问触控选区与句柄拖拽状态机（#89 `touch_select` 主链路接线）。
    pub fn touch_selection_mut(&mut self) -> &mut crate::components::touch_select::TouchSelection {
        &mut self.touch_selection
    }

    /// 创建 UTF-16 IME 文本输入客户端与适配器对（#89 `text_input_client` 主链路接线）。
    #[must_use]
    pub fn new_text_input_client(
        initial: &str,
    ) -> (
        crate::components::text_input_client::TextInputClient,
        crate::components::text_input_client::TextInputAdapter,
    ) {
        crate::components::text_input_client::TextInputClient::new(initial, false)
    }

    /// Reconciles a description into the existing tree. Siblings keep identity by
    /// explicit key and role, or by position and role when unkeyed.
    /// # Errors
    /// Returns an error on duplicate sibling keys, excessive depth or unmanaged scene edits.
    pub fn set_view(&mut self, scene: &mut Scene, view: Element) -> Result<(), UiError> {
        validate(&view, 1)?;
        self.reconcile(scene, self.root, vec![view])?;
        self.order_watermark_portals(scene)
    }

    /// Applies queued component descriptions in ancestor order. Returns whether any
    /// current component was reconciled. New descendants may queue further renders.
    /// # Errors
    /// Returns a component error, validation error or scene/layout failure.
    pub fn apply_component_updates(&mut self, scene: &mut Scene) -> Result<bool, UiError> {
        let updates = self.updates.take();
        let mut applied = false;
        for ((depth, id), (version, description)) in updates {
            if self
                .nodes
                .get(&id)
                .and_then(|node| node.scope.as_ref())
                .is_some_and(|scope| scope.version.get() == version)
            {
                let view = description?;
                validate(&view, depth + 1)?;
                self.reconcile(scene, id, vec![view])?;
                applied = true;
            }
        }
        if applied {
            self.order_watermark_portals(scene)?;
        }
        Ok(applied)
    }

    /// Removes the UI subtree and disposes its resources while keeping unrelated scene roots.
    /// # Errors
    /// Returns an error if the scene no longer contains the UI root.
    pub fn unmount(self, scene: &mut Scene) -> Result<(), UiError> {
        scene.remove(self.root)?;
        if let Some(root) = self.nodes.get(&self.root) {
            root.owner.dispose();
        }
        Ok(())
    }

    /// Identity of the top-level view, if one has been set.
    #[must_use]
    pub fn view(&self) -> Option<NodeId> {
        self.children(self.root)?.first().copied()
    }

    /// Mounted children in layout and paint order. Glyph primitives are not children here.
    #[must_use]
    pub fn children(&self, id: NodeId) -> Option<&[NodeId]> {
        Some(&self.nodes.get(&id)?.children)
    }

    /// Logical client rectangle at the last drawable projection.
    #[must_use]
    pub fn viewport_bounds(&self) -> Option<Rect> {
        self.bounds(self.root)
    }

    /// Logical border rectangle from the latest successful projection.
    #[must_use]
    pub fn bounds(&self, id: NodeId) -> Option<Rect> {
        self.viewport?;
        self.nodes.get(&id)?.geometry.bounds
    }

    /// Measurement cache `(hits, misses)` accumulated across layout passes.
    #[must_use]
    pub const fn measure_cache_stats(&self) -> (u64, u64) {
        (self.measure_cache.hits(), self.measure_cache.misses())
    }

    /// Number of layout nodes visited during the most recent layout pass.
    #[must_use]
    pub const fn last_layout_pass_nodes(&self) -> usize {
        self.layout.last_pass_nodes()
    }

    /// Dual relayout/repaint boundary metadata associated with mounted node `id`.
    #[must_use]
    pub fn dirty_boundary(&self, id: NodeId) -> Option<DirtyBoundary> {
        self.nodes.get(&id).map(|node| node.dirty_boundary)
    }

    /// Moves a mounted subtree visually, without changing layout. Pass `[0.0; 2]` to reset.
    /// Returns whether the next sync will project new geometry.
    pub fn set_visual_translation(&mut self, id: NodeId, translation: [f32; 2]) -> bool {
        if id == self.root || !translation.into_iter().all(f32::is_finite) {
            return false;
        }
        let Some(node) = self.nodes.get_mut(&id) else {
            return false;
        };
        if node.visual_translation == translation {
            return false;
        }
        node.visual_translation = translation;
        self.transform_dirty.insert(id);
        true
    }

    /// The semantic role for a mounted identity.
    #[must_use]
    pub fn role(&self, id: NodeId) -> Option<Role> {
        Some(self.nodes.get(&id)?.role)
    }

    /// Whether a mounted control is disabled; `None` indicates a stale identity.
    #[must_use]
    pub fn is_disabled(&self, id: NodeId) -> Option<bool> {
        Some(self.nodes.get(&id)?.disabled)
    }

    /// The accessible name or static text for a mounted identity.
    #[must_use]
    pub fn label(&self, id: NodeId) -> Option<&str> {
        let node = self.nodes.get(&id)?;
        node.tree_item
            .as_ref()
            .map(|item| item.label.as_ref())
            .or_else(|| node.accessibility.as_ref()?.label.as_deref())
            .or(node.label.as_deref())
            .or_else(|| {
                (node.role == Role::Dialog)
                    .then(|| self.modals.get(&id))
                    .flatten()
                    .map(|modal| modal.title.as_ref())
            })
    }

    /// Finds the first mounted element with this authored key, in tree order.
    #[must_use]
    pub fn find_by_key(&self, key: &str) -> Option<NodeId> {
        let mut stack = vec![self.view()?];
        while let Some(id) = stack.pop() {
            let node = self.nodes.get(&id)?;
            if node.key.as_deref() == Some(key) {
                return Some(id);
            }
            stack.extend(node.children.iter().rev().copied());
        }
        None
    }

    /// Updates a mounted element's background without rebuilding or laying out the view.
    /// A subsequent declarative update may replace the value.
    pub fn set_background(&mut self, id: NodeId, color: Rgba) -> bool {
        let Some(node) = self.nodes.get_mut(&id) else {
            return false;
        };
        let color = Some(ColorSource::Literal(color));
        if node.paint.background == color && node.paint.material.is_none() {
            return false;
        }
        node.paint.background = color;
        node.paint.material = None;
        self.paint_dirty.insert(id);
        true
    }

    /// Updates a mounted [`Element::fixed_text`] leaf without rebuilding or laying out the view.
    /// Returns `false` for a stale identity, a different element kind, or an unchanged label.
    ///
    /// # Errors
    /// Returns an error if the label exceeds the text engine's size limit.
    pub fn set_fixed_text(
        &mut self,
        id: NodeId,
        label: impl Into<Rc<str>>,
    ) -> Result<bool, UiError> {
        let Some(node) = self.nodes.get_mut(&id).filter(|node| node.paint.fixed_text) else {
            return Ok(false);
        };
        let label = label.into();
        if label.len() > MAX_TEXT_BYTES {
            return Err(apex::text::TextError::TextLength(label.len()).into());
        }
        if node.label.as_ref() == Some(&label) {
            return Ok(false);
        }
        node.label = Some(label);
        self.paint_dirty.insert(id);
        Ok(true)
    }

    /// Finds the topmost mounted element at a logical window point, respecting clips.
    #[must_use]
    pub fn hit_test(&self, point: Point) -> Option<NodeId> {
        let trap = self.focus_trap();
        let root = trap.or_else(|| self.view())?;
        if !self.bounds(self.root)?.contains(point) {
            return None;
        }
        self.hit_subtree(root, point).filter(|&id| {
            trap.is_none()
                || self
                    .visible_bounds(id)
                    .is_some_and(|bounds| bounds.contains(point))
        })
    }

    fn hit_subtree(&self, id: NodeId, point: Point) -> Option<NodeId> {
        let node = self.nodes.get(&id)?;
        if node.paint.fixed_watermark_container.is_some() {
            return None;
        }
        let inside = self.bounds(id).is_some_and(|rect| rect.contains(point));
        if node.clips_children() && !inside {
            return None;
        }
        node.children
            .iter()
            .rev()
            .find_map(|child| self.hit_subtree(*child, point))
            .or((inside && node.paint.watermark.is_none()).then_some(id))
    }

    /// Scrolls at a logical window point. Positive displacement reveals content below.
    /// If an inner viewport cannot move in that direction, tries its enclosing viewport.
    /// Returns whether reprojection is needed; call [`Self::sync`] before the next frame.
    pub fn scroll_by(&mut self, point: Point, delta: f32) -> bool {
        self.scroll_by_axes(point, Point::new(0.0, f64::from(delta)))
    }

    pub(crate) fn scroll_by_axes(&mut self, point: Point, mut delta: Point) -> bool {
        if !delta.x().is_finite() || !delta.y().is_finite() {
            return false;
        }
        let trap = self.focus_trap();
        let mut next = self.hit_test(point);
        let mut changed = false;
        while let Some(id) = next.filter(|_| *delta.x() != 0.0 || *delta.y() != 0.0) {
            if *delta.x() != 0.0
                && let Some((offset, _)) = self.scroll_x_position(id)
                && self.scroll_to_x(id, offset + *delta.x())
            {
                delta.set_x(0.0);
                changed = true;
            }
            if *delta.y() != 0.0
                && let Some((offset, _)) = self.scroll_position(id)
                && self.scroll_to(id, offset + *delta.y())
            {
                delta.set_y(0.0);
                changed = true;
            }
            next = self
                .nodes
                .get(&id)
                .and_then(|node| node.parent)
                .filter(|_| Some(id) != trap);
        }
        changed
    }

    /// Returns the current and maximum horizontal offset of a virtual grid in logical pixels.
    #[must_use]
    pub fn scroll_x_position(&self, id: NodeId) -> Option<(f64, f64)> {
        let node = self.nodes.get(&id)?;
        node.scrolls_x()
            .then_some((node.scroll.x, node.scroll.x_max))
    }

    /// Returns the proportional vertical scrollbar track and thumb geometry when a scroll
    /// viewport has `.scrollbar(true)` enabled and scrollable overflow.
    #[must_use]
    pub fn scrollbar_geometry(&self, id: NodeId) -> Option<ScrollbarGeometry> {
        let node = self.nodes.get(&id)?;
        if !node.show_scrollbar || !node.is_scrollable() {
            return None;
        }
        let bounds = node.geometry.bounds?;
        compute_scrollbar_geometry(bounds, node.scroll.offset, node.scroll.max)
    }

    /// Returns the current and maximum vertical offset of a scroll viewport in logical pixels.
    #[must_use]
    pub fn scroll_position(&self, id: NodeId) -> Option<(f64, f64)> {
        let node = self.nodes.get(&id)?;
        node.is_scrollable()
            .then_some((node.scroll.offset, node.scroll.max))
    }

    /// Scrolls a visible, enabled viewport by a logical step, clamped to its content.
    /// Returns whether geometry needs to be reprojected with [`Self::sync`].
    pub fn scroll_step(&mut self, id: NodeId, step: ScrollStep) -> bool {
        use ScrollStep::{
            Down, End, Left, PageDown, PageLeft, PageRight, PageUp, Right, Start, Up,
        };
        let horizontal = matches!(step, Left | Right | PageLeft | PageRight);
        let position = if horizontal {
            self.scroll_x_position(id)
        } else {
            self.scroll_position(id)
        };
        let Some((offset, max)) = position else {
            return false;
        };
        let target = match step {
            Up | Left => offset - 36.0,
            Down | Right => offset + 36.0,
            PageUp | PageDown | PageLeft | PageRight => {
                let Some(bounds) = self.visible_bounds(id) else {
                    return false;
                };
                let extent = f64::from(bounds.size()[usize::from(!horizontal)]);
                if matches!(step, PageUp | PageLeft) {
                    offset - extent
                } else {
                    offset + extent
                }
            }
            Start => 0.0,
            End => max,
        };
        self.set_scroll_offset(id, target, horizontal)
    }

    /// Changes a visible, enabled viewport's offset, clamped to its content.
    /// Returns whether geometry needs to be reprojected with [`Self::sync`].
    pub fn scroll_to(&mut self, id: NodeId, offset: f64) -> bool {
        self.set_scroll_offset(id, offset, false)
    }

    /// Changes a visible, enabled virtual grid's horizontal offset in logical pixels.
    /// Returns whether geometry needs to be reprojected with [`Self::sync`].
    pub fn scroll_to_x(&mut self, id: NodeId, offset: f64) -> bool {
        self.set_scroll_offset(id, offset, true)
    }

    fn set_scroll_offset(&mut self, id: NodeId, offset: f64, horizontal: bool) -> bool {
        if !offset.is_finite() || !self.allows_input(id) || self.visible_bounds(id).is_none() {
            return false;
        }
        let Some(node) = self.nodes.get_mut(&id).filter(|node| {
            !node.disabled
                && if horizontal {
                    node.scrolls_x()
                } else {
                    node.is_scrollable()
                }
        }) else {
            return false;
        };
        let (current, max) = if horizontal {
            (&mut node.scroll.x, node.scroll.x_max)
        } else {
            (&mut node.scroll.offset, node.scroll.max)
        };
        let offset = offset.clamp(0.0, max);
        if offset == *current {
            return false;
        }
        *current = offset;
        if node.role == Role::Scroll && node.rows.is_none() {
            self.transform_dirty.insert(id);
        } else {
            self.geometry_roots.push(id);
        }
        if node.show_scrollbar {
            self.paint_dirty.insert(id);
        }
        true
    }

    /// Reads the current semantic value of a mounted control.
    #[must_use]
    pub fn accessibility_state(&self, id: NodeId) -> Option<AccessibilityState> {
        self.nodes.get(&id)?.accessibility.as_ref()?.state
    }

    /// Whether the mounted control exposes multi-selection to assistive technology.
    #[must_use]
    pub fn is_multiselectable(&self, id: NodeId) -> bool {
        self.nodes
            .get(&id)
            .and_then(|node| node.accessibility.as_ref())
            .is_some_and(|accessibility| accessibility.multiselectable)
    }

    /// Whether keyboard or assistive input can activate this visible control.
    #[must_use]
    pub fn can_activate(&self, id: NodeId) -> bool {
        self.can_focus(id)
            && (self.activation(id).is_some()
                || self
                    .tree_item(id)
                    .is_some_and(|(_, expanded)| expanded.is_some()))
    }

    /// Runs a mounted, enabled control's action or toggles a visible tree branch.
    pub fn activate(&self, id: NodeId) -> bool {
        if let Some(action) = self.activation(id) {
            action();
            return true;
        }
        self.toggle_tree_branch(id)
    }

    pub(crate) fn toggle_tree_branch(&self, id: NodeId) -> bool {
        self.tree_item(id)
            .and_then(|(_, expanded)| expanded)
            .is_some_and(|expanded| self.set_tree_item_expanded(id, !expanded))
    }

    fn activation(&self, id: NodeId) -> Option<&dyn Fn()> {
        let node = self.nodes.get(&id)?;
        if node.disabled || !self.allows_input(id) {
            return None;
        }
        node.activate.as_deref()
    }

    /// Work done to synchronize this UI with its scene.
    #[must_use]
    pub const fn stats(&self) -> UiStats {
        self.stats
    }

    pub(crate) fn reconcile(
        &mut self,
        scene: &mut Scene,
        parent: NodeId,
        elements: Vec<Element>,
    ) -> Result<(), UiError> {
        // shortcut: compare a regenerated description; reuse static subtrees when view compilation exposes them.
        let children = &self
            .nodes
            .get(&parent)
            .ok_or(UiError::Missing(parent))?
            .children;
        if children.is_empty() && elements.is_empty() {
            return Ok(());
        }
        let previous = children.clone();
        let by_key: HashMap<_, _> = previous
            .iter()
            .filter_map(|&id| Some((Rc::clone(self.nodes.get(&id)?.key.as_ref()?), id)))
            .collect();
        let mut used = HashSet::with_capacity(previous.len());
        let mut order = Vec::with_capacity(elements.len());
        let mut appended = Vec::new();
        for (index, element) in elements.into_iter().enumerate() {
            let candidate = match &element.key {
                Some(key) => by_key.get(key).copied(),
                None => previous.get(index).copied().filter(|id| {
                    self.nodes
                        .get(id)
                        .is_some_and(|mounted| mounted.key.is_none())
                }),
            };
            let id = if let Some(id) = candidate
                && self.nodes.get(&id).is_some_and(|mounted| {
                    mounted.role == element.role
                        && mounted.scope.as_ref().map(|scope| scope.kind)
                            == element.build.as_ref().map(|build| build.kind)
                }) {
                self.update(scene, id, element)?;
                used.insert(id);
                id
            } else {
                let id = self.mount(scene, parent, element)?;
                appended.push(id);
                id
            };
            order.push(id);
        }
        for id in previous.iter().copied().filter(|id| !used.contains(id)) {
            self.forget(scene, id)?;
            scene.remove(id)?;
        }
        let append_order = previous
            .into_iter()
            .filter(|id| used.contains(id))
            .chain(appended);
        if !append_order.eq(order.iter().copied()) {
            self.layout.reorder_children(parent, &order)?;
            self.order_scene_children(scene, parent, &order)?;
            self.layout_dirty = true;
        }
        self.nodes
            .get_mut(&parent)
            .ok_or(UiError::Missing(parent))?
            .children = order;
        Ok(())
    }

    fn mount(
        &mut self,
        scene: &mut Scene,
        parent: NodeId,
        mut element: Element,
    ) -> Result<NodeId, UiError> {
        let parent_node = self.nodes.get(&parent).ok_or(UiError::Missing(parent))?;
        let depth = parent_node.depth + 1;
        let owner = Rc::new(parent_node.owner.child());
        let context = parent_node.context.clone();
        // 继承父节点布局方向（LTR / RTL），仅在子节点未显式指定时生效。
        let effective_direction = element
            .explicit_direction
            .unwrap_or(parent_node.effective_direction);
        element.style.direction = to_taffy_direction(effective_direction);
        let shared_track = element.shared_placement.take().map(|placement| {
            let track = SharedTrack::new(*placement);
            track.apply(&mut element.style);
            track
        });
        let container = element.animated_container.take().map(ContainerTrack::new);
        let translation = container
            .as_ref()
            .map_or([0.0; 2], |track| track.apply(&mut element));
        apply_runtime_css(self.style_engine.as_ref(), false, false, &mut element);
        let id = scene.insert(Some(parent), Node::default())?;
        if let Err(error) = self.layout.append(parent, id, element.style.clone()) {
            scene.remove(id)?;
            return Err(error.into());
        }
        if let Some(mount) = element.on_mount.take() {
            mount(&owner);
        }
        let children = std::mem::take(&mut element.children);
        let scope = element.build.take().map(|build| {
            Scope::mount(
                &self.reactive,
                Rc::clone(&owner),
                context.clone(),
                build,
                &self.updates,
                (depth, id),
            )
        });
        let context = scope.as_ref().map_or(context, Rc::downgrade);
        let modal = element.modal.take();
        if let Some(spec) = element.animated_layout.take() {
            self.set_animated_layout(id, Some(*spec));
        }
        if let Some(spec) = element.particle_system.take() {
            self.set_particle_system(scene, id, Some(*spec))?;
        }
        if let Some(animation) = element.number_animation.take() {
            self.number_tracks.insert(id, NumberTrack::new(*animation));
        }
        self.layout
            .set_fixed_root(id, element.paint.fixed_watermark_container.is_some())?;
        let inherited_theme = self
            .nodes
            .get(&parent)
            .map_or(self.theme, |node| node.resolved_theme);
        let mut mounted = Mounted::new(element, owner, depth, scope, context);
        mounted.resolved_theme = mounted.theme.unwrap_or(inherited_theme);
        mounted.effective_direction = effective_direction;
        mounted.parent = Some(parent);
        mounted.visual_translation = translation;
        if let Some(track) = container {
            self.container_tracks.insert(id, track);
        }
        if let Some(domain_kind) = layout_domain_kind_for(mounted.role, &mounted.style) {
            mounted.dirty_boundary = DirtyBoundary::with_all(true, true);
            self.layout.set_relayout_boundary(id, true)?;
            self.layout_domains
                .register_domain(id, domain_kind, true, true);
        }
        if mounted.rows.is_some() {
            self.virtual_lists.insert(id);
            // Virtual row windows only reposition their own children; isolate their layout
            // passes from the rest of the tree (verified by the layout boundary size check).
            self.layout.set_relayout_boundary(id, true)?;
        }
        if mounted.relayout_boundary {
            self.layout.set_relayout_boundary(id, true)?;
        }
        if mounted.paint.shimmer_phase.is_some() {
            self.shimmers.insert(id);
        }
        self.fixed_container_count +=
            usize::from(mounted.paint.fixed_watermark_container.is_some());
        self.nodes.insert(id, mounted);
        if let Some(track) = shared_track {
            self.shared_tracks.insert(id, track);
        }
        if let Some(modal) = modal {
            self.modals.insert(id, modal);
        }
        self.layout_dirty = true;
        self.paint_dirty.insert(id);
        self.reconcile(scene, id, children)?;
        Ok(id)
    }

    fn update(
        &mut self,
        scene: &mut Scene,
        id: NodeId,
        mut element: Element,
    ) -> Result<(), UiError> {
        let parent_direction = self
            .nodes
            .get(&id)
            .and_then(|n| n.parent)
            .and_then(|pid| self.nodes.get(&pid))
            .map_or(Direction::Ltr, |p| p.effective_direction);
        let effective_direction = element.explicit_direction.unwrap_or(parent_direction);
        element.style.direction = to_taffy_direction(effective_direction);

        if let Some(placement) = element.shared_placement.take() {
            self.shared_tracks
                .entry(id)
                .and_modify(|track| track.stage(*placement))
                .or_insert_with(|| SharedTrack::new(*placement))
                .apply(&mut element.style);
        } else if !self.shared_tracks.is_empty() {
            self.shared_tracks.remove(&id);
        }
        if let Some(spec) = element.animated_container.take() {
            use std::collections::btree_map::Entry;
            let track = match self.container_tracks.entry(id) {
                Entry::Occupied(mut entry) => {
                    entry.get_mut().stage(spec);
                    entry.into_mut()
                }
                Entry::Vacant(entry) => entry.insert(ContainerTrack::new(spec)),
            };
            let translation = track.apply(&mut element);
            self.set_visual_translation(id, translation);
        } else if !self.container_tracks.is_empty() && self.container_tracks.remove(&id).is_some() {
            self.set_visual_translation(id, [0.0; 2]);
        }
        if element.animated_layout.is_some() || !self.layout_groups.is_empty() {
            self.set_animated_layout(id, element.animated_layout.take().map(|spec| *spec));
        }
        if element.particle_system.is_some() || !self.particle_tracks.is_empty() {
            self.set_particle_system(scene, id, element.particle_system.take().map(|spec| *spec))?;
        }
        self.layout
            .set_fixed_root(id, element.paint.fixed_watermark_container.is_some())?;
        let node = self.nodes.get_mut(&id).ok_or(UiError::Missing(id))?;
        if let Some(animation) = element.number_animation.take() {
            match self.number_tracks.entry(id) {
                std::collections::btree_map::Entry::Occupied(mut entry) => {
                    entry.get_mut().stage(*animation);
                    element.label = node.label.clone();
                }
                std::collections::btree_map::Entry::Vacant(entry) => {
                    entry.insert(NumberTrack::new(*animation));
                }
            }
        } else if !self.number_tracks.is_empty() {
            self.number_tracks.remove(&id);
        }
        if let Some(modal) = element.modal.take() {
            self.modals.insert(id, modal);
        } else if node.role == Role::Dialog {
            self.modals.remove(&id);
        }
        let direction_changed = node.effective_direction != effective_direction;
        node.explicit_direction = element.explicit_direction;
        node.effective_direction = effective_direction;
        if node.show_scrollbar != element.show_scrollbar
            || node.keyboard_scroll != element.keyboard_scroll
        {
            node.show_scrollbar = element.show_scrollbar;
            node.keyboard_scroll = element.keyboard_scroll;
            self.paint_dirty.insert(id);
        }
        let mut element = element;
        apply_runtime_css(
            self.style_engine.as_ref(),
            self.pointer.hovered == Some(id),
            self.focused == Some(id),
            &mut element,
        );
        let (next_style, next_max_height) = layout_style_for(&element);
        let next_max_rows = if element.truncate {
            Some(1)
        } else {
            element.line_clamp.filter(|rows| *rows > 0)
        };
        if node.max_rows != next_max_rows {
            node.max_rows = next_max_rows;
            self.layout_dirty = true;
            self.geometry_dirty = true;
        }
        if node.sticky != element.pending_sticky {
            node.sticky = element.pending_sticky;
            self.geometry_dirty = true;
        }
        if node.relayout_boundary != element.relayout_boundary {
            node.relayout_boundary = element.relayout_boundary;
            let boundary = node.relayout_boundary
                || node.rows.is_some()
                || node.dirty_boundary.is_relayout_boundary();
            self.layout.set_relayout_boundary(id, boundary)?;
        }
        if node.alignment != element.alignment {
            node.alignment = element.alignment;
            self.paint_dirty.insert(id);
        }
        if node.max_height != next_max_height {
            node.max_height = next_max_height;
            self.layout_dirty = true;
            self.geometry_dirty = true;
        }
        if node.style != next_style {
            self.layout.set_style(id, next_style.clone())?;
            node.style = next_style;
            if let Some(domain_kind) = layout_domain_kind_for(node.role, &node.style) {
                node.dirty_boundary = DirtyBoundary::with_all(true, true);
                self.layout.set_relayout_boundary(id, true)?;
                self.layout_domains
                    .register_domain(id, domain_kind, true, true);
            } else if node.dirty_boundary.is_relayout_boundary() {
                node.dirty_boundary = DirtyBoundary::default();
                self.layout_domains.unregister_domain(id);
                if !node.relayout_boundary && node.rows.is_none() {
                    self.layout.set_relayout_boundary(id, false)?;
                }
            }
            self.layout_dirty = true;
        }
        let intrinsic_changed = node.paint.fixed_text != element.paint.fixed_text
            || (!element.paint.fixed_text && node.paint.center_text != element.paint.center_text)
            || (element.line_height == TextLineHeight::Normal
                && node.browser_button_keys != element.browser_button_keys);
        if intrinsic_changed
            || node.label != element.label
            || node.font_size != element.font_size
            || node.font_weight != element.font_weight
            || node.font_family != element.font_family
            || node.tabular_numbers != element.tabular_numbers
            || node.italic != element.italic
            || node.line_height != element.line_height
        {
            node.content_rev = node.content_rev.wrapping_add(1);
            self.measure_cache.invalidate_node(id);
            if intrinsic_changed || !element.paint.fixed_text {
                self.layout.invalidate(id)?;
                self.layout_dirty = true;
            }
            node.label = element.label;
            node.font_size = element.font_size;
            node.font_weight = element.font_weight;
            node.font_family = element.font_family;
            node.tabular_numbers = element.tabular_numbers;
            node.italic = element.italic;
            node.line_height = element.line_height;
            self.paint_dirty.insert(id);
        }
        if node.paint.press_travel != element.paint.press_travel
            || node.paint.press_travel != [0.0; 2]
                && (node.browser_button_keys != element.browser_button_keys
                    || node.disabled != element.disabled)
        {
            self.transform_dirty.insert(id);
        }
        if node.paint != element.paint || node.classes != element.classes {
            if node.paint.fixed_watermark_container.is_some()
                != element.paint.fixed_watermark_container.is_some()
            {
                if element.paint.fixed_watermark_container.is_some() {
                    self.fixed_container_count += 1;
                } else {
                    self.fixed_container_count -= 1;
                }
            }
            self.geometry_dirty |= node.paint.clip != element.paint.clip
                || node.paint.subpixel_layout != element.paint.subpixel_layout
                || node.paint.fixed_watermark_container != element.paint.fixed_watermark_container;
            self.layout_dirty |= node.paint.fixed_watermark_container.is_some()
                != element.paint.fixed_watermark_container.is_some();
            if node.paint.shimmer_phase.is_some() != element.paint.shimmer_phase.is_some() {
                if element.paint.shimmer_phase.is_some() {
                    self.shimmers.insert(id);
                } else {
                    self.shimmers.remove(&id);
                }
            }
            if element.paint.watermark.is_none() {
                node.watermark_cache = None;
            }
            node.paint = element.paint;
            node.classes = element.classes;
            self.paint_dirty.insert(id);
        }
        if let (Some(edit), Some(field)) = (&mut node.edit, element.field)
            && edit.sync_field(field)
        {
            self.paint_dirty.insert(id);
        }
        if let Some(line) = element.editor_line {
            node.editor_line = Some(line);
            self.paint_dirty.insert(id);
        }
        if node.bitmap != element.bitmap {
            node.bitmap = element.bitmap;
            self.paint_dirty.insert(id);
        }
        if node.vector != element.vector {
            node.vector = element.vector;
            self.paint_dirty.insert(id);
        }
        if node.disabled != element.disabled {
            node.disabled = element.disabled;
            self.paint_dirty.insert(id);
        }
        node.cursor = element.cursor;
        let theme_changed = node.theme != element.theme;
        node.theme = element.theme;
        node.browser_button_keys = element.browser_button_keys;
        if self.keyboard_pressed == Some(id) && (node.disabled || !node.browser_button_keys) {
            self.keyboard_pressed = None;
            self.paint_dirty.insert(id);
        }
        if node.disabled && self.focused == Some(id) {
            self.focused = None;
            self.focus_visible = false;
            if let Some(edit) = &mut node.edit {
                edit.cancel();
            }
            self.paint_dirty.insert(id);
        }
        node.activate = element.activate;
        node.accessibility = element.accessibility;
        node.tree_item = element.tree_item;
        node.logical_column = element.logical_column;
        node.table_column_count = element.table_column_count;
        node.handlers = element.handlers;
        if let Some(mut rows) = element.rows {
            if let Some(previous) = node.rows.as_mut() {
                rows.reuse_measurements(previous);
                if let Some(editor) = &mut rows.editor
                    && let Some(old) = &previous.editor
                {
                    let replaced = !editor.model.same(&old.model);
                    editor.reveal = old.reveal || replaced;
                    if editor.read_only || node.disabled || replaced {
                        old.model.command(
                            crate::components::TextCommand::CancelComposition,
                            1,
                            old.read_only,
                        );
                    }
                }
                node.scroll.offset = rows.restore_section_anchor(previous, node.scroll.offset);
            }
            node.rows = Some(rows);
            self.geometry_dirty = true;
        }
        if let (Some(scope), Some(build)) = (&node.scope, element.build) {
            scope.replace(build);
        } else if node.rows.is_none() {
            self.reconcile(scene, id, element.children)?;
        }
        if theme_changed {
            self.invalidate_theme(id);
        }
        if direction_changed {
            self.propagate_direction(id, effective_direction)?;
        }
        Ok(())
    }

    fn propagate_direction(&mut self, root: NodeId, direction: Direction) -> Result<(), UiError> {
        let mut stack: Vec<NodeId> = self
            .nodes
            .get(&root)
            .map(|n| n.children.clone())
            .unwrap_or_default();
        while let Some(child_id) = stack.pop() {
            let Some(child) = self.nodes.get_mut(&child_id) else {
                continue;
            };
            if child.explicit_direction.is_some() || child.effective_direction == direction {
                continue;
            }
            child.effective_direction = direction;
            child.style.direction = to_taffy_direction(direction);
            let style = child.style.clone();
            let grandchildren = child.children.clone();
            self.layout.set_style(child_id, style)?;
            self.layout_dirty = true;
            stack.extend(grandchildren);
        }
        Ok(())
    }

    pub(crate) fn allows_pointer(&self, id: NodeId) -> bool {
        let mut next = Some(id);
        while let Some(id) = next {
            let Some(node) = self.nodes.get(&id) else {
                return false;
            };
            if node.paint.fixed_watermark_container.is_some() {
                return false;
            }
            next = node.parent;
        }
        self.allows_input(id)
    }

    fn order_scene_children(
        &self,
        scene: &mut Scene,
        parent: NodeId,
        order: &[NodeId],
    ) -> Result<(), UiError> {
        let mut after = None;
        for &child in order {
            if self
                .nodes
                .get(&child)
                .is_some_and(|node| node.fixed_portal.is_some())
            {
                continue;
            }
            scene.move_after(child, Some(parent), after)?;
            after = Some(child);
        }
        Ok(())
    }

    pub(crate) fn remove_fixed_portal(
        &mut self,
        scene: &mut Scene,
        id: NodeId,
    ) -> Result<(), UiError> {
        let node = self.nodes.get(&id).ok_or(UiError::Missing(id))?;
        if let Some(portal) = node.fixed_portal {
            let parent = node.parent;
            // Nested fixed visuals retain their identities until their own logical cleanup.
            let children: Vec<_> = self
                .nodes
                .values()
                .flat_map(|node| {
                    node.fixed_portal
                        .into_iter()
                        .chain(node.watermark_portal.as_ref().map(|p| p.id))
                })
                .filter(|child| scene.parent(*child) == Some(portal))
                .collect();
            for child in children {
                scene.move_after(child, Some(self.root), None)?;
            }
            scene.move_after(id, parent, None)?;
            scene.remove(portal)?;
            self.nodes
                .get_mut(&id)
                .ok_or(UiError::Missing(id))?
                .fixed_portal = None;
            self.fixed_portal_count -= 1;
        }
        Ok(())
    }

    pub(crate) fn sync_fixed_portals(
        &mut self,
        scene: &mut Scene,
        viewport: Rect,
    ) -> Result<(), UiError> {
        if self.fixed_container_count == 0 && self.fixed_portal_count == 0 {
            return Ok(());
        }
        let ids: Vec<_> = self
            .nodes
            .iter()
            .filter_map(|(&id, node)| {
                (node.paint.fixed_watermark_container.is_some() || node.fixed_portal.is_some())
                    .then_some(id)
            })
            .collect();
        for id in ids {
            let layer = self.nodes[&id].paint.fixed_watermark_container;
            let Some(layer) = layer else {
                self.remove_fixed_portal(scene, id)?;
                if let Some(parent) = self.nodes[&id].parent {
                    self.order_scene_children(scene, parent, &self.nodes[&parent].children)?;
                }
                continue;
            };
            let descriptor = Node::default()
                .with_clip(Some(viewport))
                .with_layer(layer)
                .with_stacking_scope(true);
            if let Some(portal) = self.nodes[&id].fixed_portal {
                let layer_spec = *scene
                    .get(portal)
                    .ok_or(UiError::Missing(portal))?
                    .layer_spec();
                scene.update(portal, descriptor.with_layer_spec(layer_spec))?;
            } else {
                let portal = scene.insert(Some(self.root), descriptor)?;
                if let Err(error) = scene.move_after(id, Some(portal), None) {
                    scene.remove(portal)?;
                    return Err(error.into());
                }
                self.nodes
                    .get_mut(&id)
                    .ok_or(UiError::Missing(id))?
                    .fixed_portal = Some(portal);
                self.fixed_portal_count += 1;
            }
        }
        self.order_watermark_portals(scene)
    }

    pub(crate) fn order_watermark_portals(&mut self, scene: &mut Scene) -> Result<(), UiError> {
        if self.watermark_portal_count == 0 && self.fixed_portal_count == 0 {
            if self.portal_source_ordered {
                for (&id, node) in &self.nodes {
                    scene.set_source_order(id, None)?;
                    for &ink in &node.ink {
                        scene.set_source_order(ink, None)?;
                    }
                }
                self.portal_source_ordered = false;
            }
            return Ok(());
        }
        self.portal_source_ordered = true;
        self.order_scene_children(scene, self.root, &self.nodes[&self.root].children)?;
        let root_after = self.nodes[&self.root]
            .children
            .iter()
            .rev()
            .copied()
            .find(|id| self.nodes[id].fixed_portal.is_none());
        let mut after = HashMap::from([(self.root, root_after)]);
        let mut stack = vec![(self.root, self.root, None, false)];
        let mut ordinal = 0_u64;
        while let Some((id, visual_parent, mut omitted_layer, exiting)) = stack.pop() {
            let node = self.nodes.get(&id).ok_or(UiError::Missing(id))?;
            if exiting {
                // Ordinary Scene ink is appended after logical children.
                for &ink in &node.ink {
                    scene.set_source_order(ink, Some((self.root, ordinal)))?;
                }
                ordinal += 1;
                continue;
            }
            scene.set_source_order(id, Some((self.root, ordinal)))?;
            let mut owner = visual_parent;
            if let Some(portal) = node.fixed_portal {
                let descriptor = scene
                    .get(portal)
                    .ok_or(UiError::Missing(portal))?
                    .clone()
                    .with_layer_spec(omitted_layer);
                scene.update(portal, descriptor)?;
                scene.move_after(portal, Some(owner), after.get(&owner).copied().flatten())?;
                scene.set_source_order(portal, Some((self.root, ordinal)))?;
                after.insert(owner, Some(portal));
                after.insert(portal, Some(id));
                owner = portal;
                // The outer portal already supplies the omitted ancestors to this scope.
                // A nested portal only needs effects below that visual owner.
                omitted_layer = None;
            }
            if id != self.root {
                omitted_layer = portal_layer_spec(
                    omitted_layer,
                    *scene.get(id).ok_or(UiError::Missing(id))?.layer_spec(),
                );
            }
            if let Some(portal) = &node.watermark_portal {
                let descriptor = scene
                    .get(portal.id)
                    .ok_or(UiError::Missing(portal.id))?
                    .clone()
                    .with_layer_spec(omitted_layer);
                scene.update(portal.id, descriptor)?;
                scene.move_after(portal.id, Some(owner), after.get(&owner).copied().flatten())?;
                scene.set_source_order(portal.id, Some((self.root, ordinal)))?;
                after.insert(owner, Some(portal.id));
            }
            ordinal += 1;
            stack.push((id, owner, omitted_layer, true));
            stack.extend(
                node.children
                    .iter()
                    .rev()
                    .map(|&id| (id, owner, omitted_layer, false)),
            );
        }
        Ok(())
    }

    /// Slides a fixed-height virtual window by one or more rows without rebuilding retained rows.
    ///
    /// `previous_children` are the mounted row nodes for `old` (ascending index order); `fresh`
    /// holds freshly built row wrappers for indices entering `new`, also ascending. Retained rows
    /// keep their node identities and scene ink, so scrolling only mounts the entering rows and
    /// forgets the leaving ones.
    pub(crate) fn replace_virtual_window(
        &mut self,
        scene: &mut Scene,
        parent: NodeId,
        old: std::ops::Range<usize>,
        new: std::ops::Range<usize>,
        previous_children: &[NodeId],
        fresh: Vec<(usize, Element)>,
    ) -> Result<(), UiError> {
        let mut keep: Vec<(usize, NodeId)> = Vec::with_capacity(new.len());
        for (slot, &child) in previous_children.iter().enumerate() {
            let index = old.start + slot;
            if new.contains(&index) {
                keep.push((index, child));
            } else {
                self.forget(scene, child)?;
                scene.remove(child)?;
            }
        }
        let mut entered = Vec::with_capacity(fresh.len());
        for (index, element) in fresh {
            let id = self.mount(scene, parent, element)?;
            entered.push((index, id));
        }
        let mut order = Vec::with_capacity(new.len());
        let mut kept = keep.into_iter().peekable();
        let mut added = entered.into_iter().peekable();
        for index in new.clone() {
            if let Some(&(at, id)) = kept.peek()
                && at == index
            {
                order.push(id);
                kept.next();
            } else if let Some((at, id)) = added.next()
                && at == index
            {
                order.push(id);
            }
        }
        // Any newly mounted row was appended to the layout and scene; only reorder when the
        // surviving order plus appended rows differs from the desired ascending order.
        let mut append_order = previous_children
            .iter()
            .enumerate()
            .filter(|(slot, _)| new.contains(&(old.start + *slot)))
            .map(|(_, &id)| id)
            .collect::<Vec<_>>();
        let fresh_ids: Vec<NodeId> = order
            .iter()
            .copied()
            .filter(|id| !append_order.contains(id))
            .collect();
        append_order.extend(fresh_ids);
        if append_order != order {
            self.layout.reorder_children(parent, &order)?;
            self.order_scene_children(scene, parent, &order)?;
            self.layout_dirty = true;
        }
        self.nodes
            .get_mut(&parent)
            .ok_or(UiError::Missing(parent))?
            .children = order;
        Ok(())
    }

    fn forget(&mut self, scene: &mut Scene, id: NodeId) -> Result<(), UiError> {
        if self.focused == Some(id) {
            self.focus(
                self.tree_viewport(id)
                    .filter(|&parent| parent != id && self.can_focus(parent)),
            );
        }
        self.remove_fixed_portal(scene, id)?;
        let node = self.nodes.remove(&id).ok_or(UiError::Missing(id))?;
        self.fixed_container_count -= usize::from(node.paint.fixed_watermark_container.is_some());
        if let Some(portal) = &node.watermark_portal {
            self.watermark_portal_count -= 1;
            scene.remove(portal.id)?;
        }
        self.shared_tracks.remove(&id);
        self.number_tracks.remove(&id);
        self.container_tracks.remove(&id);
        self.transition_tracks.remove(&id);
        self.remove_layout_child(id, node.parent);
        self.particle_tracks.remove(&id);
        if node.role == Role::Dialog {
            self.modals.remove(&id);
        }
        if node.rows.is_some() {
            self.virtual_lists.remove(&id);
        }
        if node.paint.shimmer_phase.is_some() {
            self.shimmers.remove(&id);
        }
        for child in node.children {
            self.forget(scene, child)?;
        }
        node.owner.dispose();
        self.measure_cache.invalidate_node(id);
        self.layout_domains.unregister_domain(id);
        self.layout.remove_leaf(id)?;
        self.layout_dirty = true;
        self.paint_dirty.remove(&id);
        Ok(())
    }
}

fn layout_domain_kind_for(role: Role, style: &Style) -> Option<LayoutDomainKind> {
    if !has_definite_box(style) {
        return None;
    }
    match role {
        Role::Scroll | Role::VirtualList | Role::VirtualGrid | Role::VirtualTree => {
            Some(LayoutDomainKind::ScrollViewport)
        }
        Role::Table | Role::TableBody => Some(LayoutDomainKind::DataGrid),
        Role::Dialog => Some(LayoutDomainKind::Overlay),
        _ => None,
    }
}

/// 将元素无障碍角色映射为运行时 CSS 选择器标签名。
pub(crate) const fn css_tag_for_role(role: Role) -> &'static str {
    match role {
        Role::Button => "button",
        Role::TextInput | Role::SearchInput => "input",
        Role::Link => "a",
        Role::Dialog => "dialog",
        _ => "div",
    }
}

/// 将已挂载的 [`crate::components::css::StyleEngine`] 运行时样式按「链式/内联 > style! > CSS 类」优先级合并到 `element`。
fn apply_runtime_css(
    engine: Option<&crate::components::css::StyleEngine>,
    hovered: bool,
    focused: bool,
    element: &mut Element,
) {
    let Some(engine) = engine else {
        return;
    };
    let classes: Vec<&str> = element
        .classes
        .as_deref()
        .map(|src| src.split_whitespace().collect())
        .unwrap_or_default();
    let tag = css_tag_for_role(element.role);
    let css = engine.resolve_for(tag, &classes, hovered, focused, element.disabled);

    let mask = element.paint.tw_overrides | element.paint.inline_overrides;
    if mask & crate::components::element::TW_OVERRIDE_BG == 0
        && let Some(c) = css.background()
    {
        element.paint.material = None;
        element.paint.background = Some(crate::components::theme::ColorSource::Literal(c.into()));
    }
    if mask & crate::components::element::TW_OVERRIDE_FG == 0
        && let Some(c) = css.color()
    {
        element.paint.foreground = Some(crate::components::theme::ColorSource::Literal(c.into()));
    }
    if mask & crate::components::element::TW_OVERRIDE_PADDING == 0
        && let Some(p) = css.padding()
    {
        let pad = apex::layout::style::LengthPercentage::length(p.max(0.0));
        element.style.padding.top = pad;
        element.style.padding.right = pad;
        element.style.padding.bottom = pad;
        element.style.padding.left = pad;
    }
    if mask & crate::components::element::TW_OVERRIDE_GAP == 0
        && let Some(g) = css.gap()
    {
        let gap = apex::layout::style::LengthPercentage::length(g.max(0.0));
        element.style.gap.width = gap;
        element.style.gap.height = gap;
    }
    if mask & crate::components::element::TW_OVERRIDE_RADIUS == 0
        && let Some(r) = css.radius()
    {
        element.paint.radius = r.max(0.0);
    }
    if let Some(w) = css.width()
        && element.style.size.width == apex::layout::style::Dimension::auto()
    {
        element.style.size.width = apex::layout::style::Dimension::length(w.max(0.0));
    }
    if let Some(h) = css.height()
        && element.style.size.height == apex::layout::style::Dimension::auto()
    {
        element.style.size.height = apex::layout::style::Dimension::length(h.max(0.0));
    }
    if let Some(size) = css.font_size()
        && size.is_finite()
        && size > 0.0
    {
        element.font_size = size;
    }
    if let Some(op) = css.opacity() {
        let prev = element.paint.layer_spec.unwrap_or_default();
        element.paint.layer_spec = Some(prev.with_opacity(op.clamp(0.0, 1.0)));
    }
}

/// 由 `Element` 推导最终 Taffy 样式。
///
/// 与直接使用 `element.style` 的区别是它把排版令牌换算成布局约束：
/// `line-clamp-N` / `truncate` 需要「字号 × 行高倍数 × 行数」作为块高上限，
/// 并强制裁剪——这两个值只有在元素构造完成后才确定，所以不能写进 builder。
///
/// 行数限制有**两层**且都必须做：
/// - 这一层给出 `max_size.height` 与 `overflow: hidden`，让布局与裁剪正确；
/// - 测量阶段用返回的 `max_height` 夹内容高度（Taffy 不回传叶子 max_size）；
/// - `Mounted::max_rows` 另把原始行数交给整形层（`TextStyle::with_max_rows`），
///   避免最后一行被裁成半个——只夹高度会留下半行，观感像渲染错误。
fn layout_style_for(element: &Element) -> (Style, Option<f32>) {
    let mut style = element.style.clone();
    let rows = if element.truncate {
        Some(1u16)
    } else {
        element.line_clamp.filter(|rows| *rows > 0)
    };
    let mut max_height = None;
    if let Some(rows) = rows {
        let line_px = element.line_height.resolved_px(element.font_size);
        let max_h = line_px * f32::from(rows);
        if max_h.is_finite() && max_h > 0.0 {
            style.max_size.height = apex::layout::style::LengthPercentageAuto::length(max_h);
            style.overflow.x = apex::layout::style::Overflow::Hidden;
            style.overflow.y = apex::layout::style::Overflow::Hidden;
            // Taffy 对「内容驱动」的叶子不会把 max_size 回传给 measure 函数，
            // 因此把上限单独记下来，让测量阶段自己夹取。
            max_height = Some(max_h);
        }
    }
    (style, max_height)
}

impl Mounted {
    /// 本帧的过渡采样；没有正在进行的过渡时返回 `None`。
    ///
    /// 单独包一层是为了让绘制路径不必知道「过渡状态机是否运行」——`None` 表示
    /// 直接使用静态配色。
    #[must_use]
    pub(crate) const fn effective_transition_sample(
        &self,
    ) -> Option<crate::components::css::TransitionSample> {
        self.transition_sample
    }

    pub(crate) fn clips_children(&self) -> bool {
        self.paint.clip || self.is_scrollable()
    }

    pub(crate) fn is_keyboard_viewport(&self) -> bool {
        self.role == Role::CodeEditor
            || (matches!(
                self.role,
                Role::VirtualList | Role::TableBody | Role::VirtualGrid
            ) || (self.role == Role::Scroll && self.keyboard_scroll))
                && (self.scroll.max > 0.0 || self.scroll.x_max > 0.0)
            || !self.children.is_empty()
                && (self.role == Role::VirtualTree
                    || self
                        .rows
                        .as_ref()
                        .is_some_and(|rows| rows.sections.is_some()))
    }

    pub(crate) fn editor(&self) -> Option<&crate::components::widgets::code_editor::EditorView> {
        self.rows.as_ref()?.editor.as_ref()
    }

    fn scrolls_x(&self) -> bool {
        self.role == Role::VirtualGrid
    }

    pub(crate) fn is_scrollable(&self) -> bool {
        matches!(
            self.role,
            Role::Scroll
                | Role::VirtualList
                | Role::CodeEditor
                | Role::VirtualTree
                | Role::TableBody
                | Role::VirtualGrid
        )
    }

    fn new(
        element: Element,
        owner: Rc<Owner>,
        depth: usize,
        scope: Option<Rc<Scope>>,
        context: Weak<Scope>,
    ) -> Self {
        // 在移动任何字段之前先推导布局样式。
        let (style, max_height) = layout_style_for(&element);
        Self {
            key: element.key,
            role: element.role,
            label: element.label,
            disabled: element.disabled,
            cursor: element.cursor,
            edit: element.field.map(Edit::new),
            editor_line: element.editor_line,
            bitmap: element.bitmap,
            vector: element.vector,
            watermark_cache: None,
            watermark_portal: None,
            fixed_portal: None,
            handlers: element.handlers,
            browser_button_keys: element.browser_button_keys,
            activate: element.activate,
            accessibility: element.accessibility,
            children: Vec::new(),
            parent: None,
            scroll: Scroll::default(),
            tree_item: element.tree_item,
            rows: element.rows,
            logical_column: element.logical_column,
            table_column_count: element.table_column_count,
            owner,
            depth,
            scope,
            context,
            style,
            max_height,
            sticky: element.pending_sticky,
            transition_sample: None,
            max_rows: if element.truncate {
                Some(1)
            } else {
                element.line_clamp.filter(|rows| *rows > 0)
            },
            alignment: element.alignment,
            paint: element.paint,
            theme: element.theme,
            explicit_direction: element.explicit_direction,
            effective_direction: element.explicit_direction.unwrap_or(Direction::Ltr),
            show_scrollbar: element.show_scrollbar,
            keyboard_scroll: element.keyboard_scroll,
            font_size: element.font_size,
            font_weight: element.font_weight,
            font_family: element.font_family,
            tabular_numbers: element.tabular_numbers,
            italic: element.italic,
            line_height: element.line_height,
            classes: element.classes,
            ink: Vec::new(),
            geometry: Geometry::default(),
            resolved_theme: element.theme.unwrap_or_default(),
            visual_translation: [0.0; 2],
            content_rev: 1,
            dirty_boundary: DirtyBoundary::default(),
            relayout_boundary: element.relayout_boundary,
        }
    }
}

pub(crate) fn validate(view: &Element, depth: usize) -> Result<(), UiError> {
    let mut stack = vec![(view, depth)];
    while let Some((view, depth)) = stack.pop() {
        if depth > MAX_DEPTH {
            return Err(UiError::MaxDepth);
        }
        if let Some(field) = &view.field
            && !valid_text(&field.value, MAX_TEXT_BYTES)
        {
            return Err(UiError::TextInputValue);
        }
        let mut keys = HashSet::new();
        for child in &view.children {
            if let Some(key) = &child.key
                && !keys.insert(key.as_ref())
            {
                return Err(UiError::DuplicateKey(key.to_string()));
            }
            stack.push((child, depth + 1));
        }
    }
    Ok(())
}

/// Mirrors Scene's current inherited compositing contract for logical ancestors
/// bypassed by a visual portal. Geometry clips stay on the real fixed container;
/// opacity, nearest non-normal blend, and backdrop blur retain their rendered values.
fn portal_layer_spec(parent: Option<LayerSpec>, local: Option<LayerSpec>) -> Option<LayerSpec> {
    match (parent, local) {
        (None, None) => None,
        (Some(spec), None) | (None, Some(spec)) => Some(spec.with_clip(None)),
        (Some(parent), Some(local)) => Some(
            LayerSpec::new()
                .with_opacity(parent.opacity() * local.opacity())
                .with_blend(if local.blend() == BlendMode::Normal {
                    parent.blend()
                } else {
                    local.blend()
                })
                .with_backdrop_blur(parent.backdrop_blur().max(local.backdrop_blur())),
        ),
    }
}
