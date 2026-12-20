use std::ops::Range;
use std::time::{Duration, Instant};

use apex::core::{NodeId, PhysicalSize, Point, Rect, Rgba};
use apex::layout::{AvailableSpace, Measurement, Size};
use apex::scene::{Fill, ImageQuad, Node, Primitive, Quad, Scene, ShadowQuad};
use apex::text::{
    AvailableExtentKey, CachedMeasurement, MeasureCacheKey, MeasurementCache, ShapedText,
    TextLineHeight, TextStyle, TextSystem,
};

use crate::components::edit::Edit;
use crate::components::element::ShadowStyle;

use crate::components::tree::{Mounted, compute_scrollbar_geometry};
use crate::components::widgets::animated_layout::LayoutFlip;
use crate::components::{
    BoxShadow, ColorToken, Elevation, Role, ShadowSpec, TextDecoration, Theme, Ui, UiError,
};

const SHIMMER_PERIOD: Duration = Duration::from_millis(1_200);
const SHIMMER_STEP: Duration = Duration::from_nanos(16_666_667);

#[derive(Default, Clone, Copy, PartialEq)]
pub(crate) struct Geometry {
    pub(crate) bounds: Option<Rect>,
    pub(crate) content: Option<Rect>,
}

impl Ui {
    /// Projects dirty layout and paint to the existing scene at the specified monitor scale.
    /// An unchanged view and viewport do not mutate the scene unless animation is due.
    /// # Errors
    /// Returns an error on invalid scale, layout failure or unavailable glyph resources.
    pub fn sync(
        &mut self,
        scene: &mut Scene,
        size: PhysicalSize,
        scale: f64,
    ) -> Result<(), UiError> {
        self.sync_at(scene, size, scale, Instant::now())
    }

    /// Like [`Self::sync`], using a timestamp from the host's monotonic clock for animations.
    /// # Errors
    /// Returns an error on invalid scale, layout failure or unavailable glyph resources.
    /// 推进所有 `transition-*` 节点的过渡状态并缓存本帧采样。
    ///
    /// 每个节点维护自己的 [`crate::components::css::CssTransitionState`]：目标值来自该节点当前
    /// 解析出的视觉属性，变化时从当前采样值起步插值。结束时删除状态机，避免长期占位。
    ///
    /// 返回是否仍有过渡在进行（调用方据此请求下一帧）。
    pub fn advance_transitions(&mut self, now: Instant) -> bool {
        // 先收集有过渡配置的节点，避免在遍历 `self.nodes` 时再可变借用它。
        let ids: Vec<NodeId> = self
            .nodes
            .iter()
            .filter(|(_, node)| node.paint.transition.is_some())
            .map(|(&id, _)| id)
            .collect();
        let mut running = false;
        for id in ids {
            let Some(node) = self.nodes.get(&id) else {
                continue;
            };
            let Some(spec) = node.paint.transition else {
                continue;
            };
            let targets = crate::components::css::TransitionTargets::new(
                node.paint.transition_opacity,
                node.paint.transition_translate,
                node.paint.transition_scale,
                node.paint.transition_background,
                node.paint.transition_foreground,
                node.paint.transition_border,
            );
            let reduced_motion = node.paint.reduced_motion;
            let state = self.transition_tracks.entry(id).or_default();
            let sample = state.advance(&targets, spec, now, reduced_motion);
            if state.is_advancing() {
                running = true;
            }
            if let Some(node) = self.nodes.get_mut(&id) {
                node.transition_sample = Some(sample);
            }
        }
        // 注意：**不能**在未推进时删除状态机。状态机保存「上一次的目标值」，
        // 删掉后下一次 sync 会重新初始化并直接吸附到新目标——过渡永远不发生。
        // 状态机随节点卸载一起清理（见 `Mounted` 移除路径）。
        //
        // 过渡没有固定总时长（每条通道可独立起止），因此有过渡进行时按 16 ms 步进
        // 请求重绘，直到全部吸附。这与浏览器每帧推进一次的实现一致。
        self.transition_deadline = running.then(|| now + Duration::from_millis(16));
        running
    }

    /// Projects the retained UI at `now`, driving animations and CSS transitions.
    ///
    /// # Errors
    /// Returns an error on invalid scale, layout failure or unavailable glyph resources.
    pub fn sync_at(
        &mut self,
        scene: &mut Scene,
        size: PhysicalSize,
        scale: f64,
        now: Instant,
    ) -> Result<(), UiError> {
        if !scale.is_finite() || scale <= 0.0 || !(scale as f32).is_normal() {
            return Err(UiError::Scale(scale));
        }
        // 自动推进托管的主题渐变过渡（`cpui.core-widgets.theme-fade` 主链路接线）。
        if let Some(mut transition) = self.active_theme_transition.take() {
            if let Some(sampled) = transition.sample(now) {
                self.set_theme(sampled);
            }
            if transition.is_running() {
                self.theme_transition_deadline = now.checked_add(Duration::from_millis(16));
                self.active_theme_transition = Some(transition);
            } else {
                self.theme_transition_deadline = None;
            }
        }
        self.stats.set_last_layout_time(Duration::ZERO);
        self.stats.set_last_paint_time(Duration::ZERO);
        self.stats.set_last_geometry_nodes(0);
        self.incremental_boundaries.clear();
        self.layout_full_this_frame = false;
        if !size.is_drawable() {
            // No drawable viewport: remove every fixed visual and keep its
            // logical owner dirty for the first subsequent drawable frame.
            let fixed: Vec<_> = self
                .nodes
                .iter()
                .filter_map(|(&id, node)| node.fixed_portal.map(|_| id))
                .collect();
            let mut descendants = std::collections::BTreeSet::new();
            let mut stack = fixed.clone();
            while let Some(id) = stack.pop() {
                if descendants.insert(id) {
                    stack.extend(self.nodes[&id].children.iter().copied());
                }
            }
            for id in fixed {
                self.remove_fixed_portal(scene, id)?;
            }
            // Keep real slot identities mounted while clearing their unavailable frame.
            for id in descendants {
                let node = self.nodes.get_mut(&id).ok_or(UiError::Missing(id))?;
                for ink in node.ink.drain(..) {
                    scene.remove(ink)?;
                }
                node.watermark_cache = None;
                scene.update(id, Node::default())?;
                self.paint_dirty.insert(id);
            }
            for (&id, node) in &mut self.nodes {
                if let Some(portal) = node.watermark_portal.take() {
                    scene.remove(portal.id)?;
                    node.watermark_cache = None;
                    self.paint_dirty.insert(id);
                }
            }
            self.watermark_portal_count = 0;
            self.order_watermark_portals(scene)?;
            self.viewport = None;
            self.shimmer_times = None;
            self.shared_deadline = None;
            self.number_deadline = None;
            self.container_deadline = None;
            self.layout_deadline = None;
            self.layout_flips.clear();
            self.pause_particle_systems();
            return Ok(());
        }
        let extent = logical_size(size, scale);
        let previous = self.viewport;
        let resized = previous.is_none_or(|(size, scale)| logical_size(size, scale) != extent);
        let scaled = previous.is_none_or(|(_, old_scale)| old_scale != scale);
        let viewport_bounds =
            Rect::from_xywh(0.0, 0.0, extent.width, extent.height).ok_or(UiError::Scale(scale))?;
        if resized || scaled {
            for (&id, node) in &self.nodes {
                if node
                    .paint
                    .watermark
                    .as_ref()
                    .is_some_and(|spec| spec.is_fullscreen() || spec.has_global_rotate())
                {
                    self.paint_dirty.insert(id);
                }
            }
        }
        self.sync_fixed_portals(scene, viewport_bounds)?;
        self.sample_shared_elements(now)?;
        let completions = self.sample_number_animations(now)?;
        let finished_containers = self.sample_animated_containers(now)?;
        let reflow = resized || self.layout_dirty;
        let full_geometry = reflow || scaled || self.geometry_dirty;
        // 虚拟列表滚动只登记 geometry_roots：仍需跑虚拟窗口挂载，但几何可限定在受影响子树。
        let geometry_pass = full_geometry || !self.geometry_roots.is_empty();
        let started =
            (geometry_pass || !self.transform_dirty.is_empty() || !self.layout_flips.is_empty())
                .then(Instant::now);
        if reflow {
            self.layout(scene, extent)?;
            self.layout_dirty = false;
        }
        if geometry_pass {
            self.layout_virtual_lists(scene, extent, reflow)?;
            self.layout_dirty = false;
            // Virtual reconciliation may mount new fixed wrappers during this frame.
            self.sync_fixed_portals(scene, viewport_bounds)?;
            self.retarget_layout_animations(
                now,
                previous.is_some() && !self.preferences.reduced_motion(),
            );
        }
        self.sample_layout_animations(now);
        if full_geometry || self.layout_full_this_frame {
            self.refresh_geometry(
                self.root,
                false,
                Projection::default(),
                scale as f32,
                scaled,
            )?;
            self.layout_dirty = false;
            self.geometry_dirty = false;
            self.geometry_roots.clear();
            self.incremental_boundaries.clear();
            self.transform_dirty.clear();
        } else {
            let mut roots: Vec<NodeId> = std::mem::take(&mut self.transform_dirty)
                .into_iter()
                .collect();
            roots.extend(std::mem::take(&mut self.geometry_roots));
            roots.extend(std::mem::take(&mut self.incremental_boundaries));
            if !roots.is_empty() {
                self.refresh_partial_geometry(&roots, scale as f32)?;
            }
        }
        if let Some(started) = started {
            self.stats.set_last_layout_time(started.elapsed());
        }
        self.viewport = Some((size, scale));
        self.refresh_focus();
        self.finish_tree_focus();
        self.reset_outside_press();
        self.refresh_pointer_style();
        // A trap, blur or declarative disable can clear a press during sync.
        if !self.transform_dirty.is_empty() {
            self.refresh_transformed_geometry(scale as f32)?;
            self.refresh_pointer_style();
        }
        let shimmer_progress = self.sample_shimmer(now);
        let paint_started = (!self.paint_dirty.is_empty()).then(Instant::now);
        let mut painted_watermark = full_geometry && self.watermark_portal_count != 0;
        let mut ink_scratch: Vec<Node> = Vec::new();
        let mut quad_scratch: Vec<ImageQuad> = Vec::new();
        while let Some(id) = self.paint_dirty.first().copied() {
            let focused = self.window_active && self.focused == Some(id);
            let hovered = self.pointer.hovered == Some(id);
            let runtime_css = self.style_engine.as_ref().and_then(|engine| {
                let node = self.nodes.get(&id)?;
                let classes: Vec<&str> = node
                    .classes
                    .as_deref()
                    .map(|src| src.split_whitespace().collect())
                    .unwrap_or_default();
                let tag = crate::components::tree::css_tag_for_role(node.role);
                let resolved = engine.resolve_for(tag, &classes, hovered, focused, node.disabled);
                (resolved != crate::components::css::ResolvedRuntimeStyle::default())
                    .then_some(resolved)
            });
            let appearance = Appearance {
                theme: self.theme_for(id),
                reduced_motion: self.preferences.reduced_motion(),
                reduced_transparency: self.preferences.reduced_transparency(),
                viewport_width: extent.width,
                focused,
                focus_visible: focused && self.focus_visible,
                editor_focused: self.window_active
                    && self.focused.is_some()
                    && self.nodes.get(&id).is_some_and(|node| {
                        node.editor_line.is_some() && node.parent == self.focused
                    }),
                hovered,
                pressed: self.is_pressed(id),
                input_hint: self.input_hint(id),
                shimmer_progress,
                runtime_css,
            };
            let node = self.nodes.get_mut(&id).ok_or(UiError::Missing(id))?;
            painted_watermark |= node.watermark_portal.is_some()
                || node
                    .paint
                    .watermark
                    .as_ref()
                    .is_some_and(|spec| spec.is_fullscreen());
            let had_portal = node.watermark_portal.is_some();
            let result = paint(
                scene,
                &mut self.text,
                id,
                node,
                scale,
                appearance,
                (self.root, viewport_bounds),
                &mut ink_scratch,
                &mut quad_scratch,
            );
            if node.watermark_portal.is_some() != had_portal {
                if had_portal {
                    self.watermark_portal_count -= 1;
                } else {
                    self.watermark_portal_count += 1;
                }
            }
            result?;
            self.paint_dirty.remove(&id);
            self.stats.set_painted(*self.stats.painted() + 1);
        }
        if painted_watermark || self.fixed_portal_count != 0 || self.watermark_portal_count != 0 {
            self.order_watermark_portals(scene)?;
        }
        // CSS 过渡必须在本帧 reconcile 与布局之后推进——否则读到的是上一帧的目标值，
        // 首次切换颜色时会出现「目标没变」的假象。
        self.advance_transitions(now);
        self.sample_particle_systems(scene, now)?;
        if let Some(started) = paint_started {
            self.stats.set_last_paint_time(started.elapsed());
        }
        // Virtual layout can mount new readouts after the initial animation sample.
        self.number_deadline = self
            .number_tracks
            .values()
            .filter_map(|track| track.deadline(now))
            .min();
        self.container_deadline = self
            .container_tracks
            .values()
            .filter_map(|track| track.deadline(now))
            .min();
        for (id, event) in finished_containers {
            if self.container_tracks.contains_key(&id) {
                event.emit(());
            }
        }
        for (event, value) in completions {
            event.emit(value);
        }
        Ok(())
    }

    /// Next time-based repaint, or `None` when no visible animation needs another frame.
    #[must_use]
    pub fn animation_deadline(&self) -> Option<Instant> {
        self.shimmer_deadline()
            .into_iter()
            .chain(self.shared_deadline)
            .chain(self.number_deadline)
            .chain(self.container_deadline)
            .chain(self.transition_deadline)
            .chain(self.layout_deadline)
            .chain(self.particle_deadline)
            .chain(self.theme_transition_deadline)
            .min()
    }

    fn shimmer_deadline(&self) -> Option<Instant> {
        self.shimmer_times
            .and_then(|(_, sample)| sample.checked_add(SHIMMER_STEP))
    }

    fn sample_shimmer(&mut self, now: Instant) -> Option<f64> {
        if self.preferences.reduced_motion() {
            return None;
        }
        let due = self.shimmer_deadline().is_none_or(|at| now >= at);
        let mut visible = false;
        for id in self.shimmers.iter().copied() {
            if self.visible_bounds(id).is_some() {
                visible = true;
                if due {
                    self.paint_dirty.insert(id);
                }
            }
        }
        if !visible {
            self.shimmer_times = None;
            return None;
        }
        let (epoch, last) = self.shimmer_times.get_or_insert((now, now));
        if due {
            *last = now.max(*last);
        }
        // Sample elapsed time rather than iterating missed frames after a stall.
        let period = SHIMMER_PERIOD.as_nanos();
        let phase = last.duration_since(*epoch).as_nanos() % period;
        Some(phase as f64 / period as f64)
    }

    /// 计算某个节点祖先链累积的隐藏状态与投影（与整树 `refresh_geometry` 的遍历口径一致）。
    fn ancestor_state(&self, id: NodeId) -> Result<(bool, Projection), UiError> {
        let Some(node) = self.nodes.get(&id) else {
            return Ok((false, Projection::default()));
        };
        let mut ancestors = Vec::new();
        let (mut parent, mut child) = (node.parent, id);
        while let Some(pid) = parent {
            ancestors.push((pid, child));
            child = pid;
            parent = self.nodes.get(&pid).and_then(|node| node.parent);
        }
        let mut hidden = false;
        let mut projection = Projection::default();
        for &(pid, child) in ancestors.iter().rev() {
            let node = self.nodes.get(&pid).ok_or(UiError::Missing(pid))?;
            if node.paint.fixed_watermark_container.is_some() {
                hidden = false;
                projection = Projection::default();
            }
            hidden |= node.clips_children() && node.geometry.bounds.is_none();
            let flip = self.layout_flips.get(&pid);
            let rect = if flip.is_some() {
                self.layout.rect(pid)
            } else {
                None
            };
            let parent = projection.visual(node, flip.zip(rect), self.is_pressed(pid));
            projection = parent.scrolled(node);
            if let Some((pinned, position)) = parent.pinned_child(node)
                && pinned == child
            {
                projection.offset[1] = position;
            }
        }
        Ok((hidden, projection))
    }

    /// 仅刷新给定根节点（及其子树）的几何；若某根的祖先也在集合中则跳过，避免重复遍历。
    fn refresh_partial_geometry(&mut self, roots: &[NodeId], scale: f32) -> Result<(), UiError> {
        let mut selected = crate::fast_hash::FastSet::default();
        let mut ids = Vec::with_capacity(roots.len());
        for &id in roots {
            if self.nodes.contains_key(&id) && selected.insert(id) {
                ids.push(id);
            }
        }
        for id in ids {
            let mut parent = self.nodes.get(&id).and_then(|node| node.parent);
            let mut covered = false;
            while let Some(pid) = parent {
                if selected.contains(&pid) {
                    covered = true;
                    break;
                }
                parent = self.nodes.get(&pid).and_then(|node| node.parent);
            }
            if covered {
                continue;
            }
            let (hidden, projection) = self.ancestor_state(id)?;
            self.refresh_geometry(id, hidden, projection, scale, false)?;
        }
        Ok(())
    }

    fn refresh_transformed_geometry(&mut self, scale: f32) -> Result<(), UiError> {
        let dirty: Vec<NodeId> = std::mem::take(&mut self.transform_dirty)
            .into_iter()
            .collect();
        self.refresh_partial_geometry(&dirty, scale)
    }

    fn refresh_geometry(
        &mut self,
        root: NodeId,
        hidden: bool,
        projection: Projection,
        scale: f32,
        scaled: bool,
    ) -> Result<(), UiError> {
        let mut stack = vec![(root, hidden, projection, None::<(f32, f32)>)];
        let mut count = 0;
        while let Some((id, hidden, projection, parent_origin)) = stack.pop() {
            count += 1;
            if hidden && !scaled {
                let Some(node) = self.nodes.get(&id) else {
                    return Err(UiError::Missing(id));
                };
                if node.paint.fixed_watermark_container.is_none()
                    && node.role != Role::Scroll
                    && node.geometry.bounds.is_none()
                    && node.geometry.content.is_none()
                {
                    for &child in node.children.iter().rev() {
                        stack.push((child, true, projection, None));
                    }
                    continue;
                }
            }
            let pressed = self.is_pressed(id);
            let node = self.nodes.get_mut(&id).ok_or(UiError::Missing(id))?;
            let (hidden, projection) = if node.paint.fixed_watermark_container.is_some() {
                (false, Projection::default())
            } else {
                (hidden, projection)
            };
            let (rect, raw_content) = if hidden {
                (None, None)
            } else {
                match self.layout.rect_and_content_within(id, parent_origin) {
                    Some((rect, content)) => (Some(rect), content),
                    None => (None, None),
                }
            };
            let flip = if self.layout_flips.is_empty() {
                None
            } else {
                self.layout_flips.get(&id).zip(rect)
            };
            let projection = projection.visual(node, flip, pressed);
            let snap_scale = (!projection.subpixel).then_some(scale);
            let bounds = rect.and_then(|rect| projection.bounds(rect, snap_scale));
            let content = if bounds.is_some()
                && (node.label.is_some() || node.editor_line.is_some() || node.role == Role::Image)
            {
                raw_content.and_then(|content| {
                    if node.role == Role::Image || node.paint.center_text {
                        projection.bounds(content, None)
                    } else {
                        projection.text(content)
                    }
                })
            } else {
                None
            };
            let geometry = Geometry { bounds, content };
            let visual = node.label.is_some()
                || node.paint.watermark.is_some()
                || node.paint.fixed_watermark_container.is_some()
                || node.paint.background.is_some()
                || node.paint.material.is_some()
                || node.paint.elevation.is_some()
                || node.paint.shadow.is_some()
                || node.paint.ring.is_some()
                || node.paint.focus_ring.is_some()
                || node.paint.layer_spec.is_some()
                || node.classes.is_some()
                || node.clips_children();
            if visual
                && (node.geometry != geometry
                    || scaled && (content.is_some() || node.paint.watermark.is_some()))
            {
                self.paint_dirty.insert(id);
            }
            node.geometry = geometry;
            if node.role == Role::Scroll && node.rows.is_none() {
                let content = node
                    .children
                    .first()
                    .and_then(|child| self.layout.rect(*child));
                let viewport = self.layout.content_rect(id);
                node.scroll.max = content.zip(viewport).map_or(0.0, |(content, viewport)| {
                    let delta = content.edges()[3] - viewport.edges()[3];
                    if delta.is_finite() {
                        f64::from(delta.max(0.0))
                    } else {
                        0.0
                    }
                });
                node.scroll.offset = node.scroll.offset.min(node.scroll.max);
            }
            let hide_children = hidden || node.clips_children() && bounds.is_none();
            let pinned = projection.pinned_child(node);
            let projection = projection.scrolled(node);
            let child_origin = rect.map(|rect| {
                let [x, y, _, _] = rect.edges();
                (x, y)
            });
            stack.extend(node.children.iter().rev().map(|&id| {
                let mut projection = projection;
                if let Some((heading, position)) = pinned
                    && heading == id
                {
                    projection.offset[1] = position;
                }
                (id, hide_children, projection, child_origin)
            }));
        }
        self.stats
            .set_last_geometry_nodes(*self.stats.last_geometry_nodes() + count);
        Ok(())
    }

    pub(crate) fn layout(&mut self, scene: &Scene, extent: Size<f32>) -> Result<(), UiError> {
        if scene.get(self.root).is_none() {
            return Err(UiError::Missing(self.root));
        }
        let mut failed = None;
        let full_before = self.layout.full_layout_generation();
        let (nodes, text, measure_cache) = (&self.nodes, &mut self.text, &mut self.measure_cache);
        let _visited = self.layout.compute_incremental(
            extent.map(AvailableSpace::Definite),
            |id, known, available| match measure(nodes, text, measure_cache, id, known, available) {
                Ok(value) => value,
                Err(error) => {
                    if failed.is_none() {
                        failed = Some((id, error));
                    }
                    None
                }
            },
        )?;
        self.layout_domains.clear_all_dirty();
        if let Some((id, error)) = failed {
            self.layout.invalidate(id)?;
            self.layout_dirty = true;
            self.layout_full_this_frame = true;
            return Err(error);
        }
        if self.layout.full_layout_generation() != full_before {
            self.layout_full_this_frame = true;
        } else if let Some(boundaries) = self.layout.last_incremental_boundaries() {
            self.incremental_boundaries.extend_from_slice(boundaries);
        }
        self.stats.set_layouts(*self.stats.layouts() + 1);
        Ok(())
    }
}

// Composes inherited FLIP scale, scroll/visual translation and subpixel-layout mode: axes * point - offset.
#[derive(Clone, Copy)]
struct Projection {
    axes: [f32; 2],
    offset: [f32; 2],
    /// 当为 `true` 时，跳过 `bounds` 的物理像素吸附，避免分数 DPI 下 1px 逻辑间隔被放大。
    subpixel: bool,
}

impl Default for Projection {
    fn default() -> Self {
        Self {
            axes: [1.0; 2],
            offset: [0.0; 2],
            subpixel: false,
        }
    }
}

impl Projection {
    fn visual(mut self, node: &Mounted, flip: Option<(&LayoutFlip, Rect)>, pressed: bool) -> Self {
        self.subpixel |= node.paint.subpixel_layout;
        let press = if pressed && node.browser_button_keys && !node.disabled {
            node.paint.press_travel
        } else {
            [0.0; 2]
        };
        for (i, travel) in press.into_iter().enumerate() {
            self.offset[i] -= self.axes[i] * (node.visual_translation[i] + travel);
        }
        if let Some((flip, rect)) = flip {
            let (delta, scale) = flip.transform();
            let anchor = rect.edges();
            let axes = std::array::from_fn(|i| self.axes[i] * scale[i]);
            let offset = std::array::from_fn(|i| {
                self.offset[i] + (axes[i] - self.axes[i]) * anchor[i] - self.axes[i] * delta[i]
            });
            if axes.iter().all(|v| *v > 0.0 && v.is_normal())
                && offset.iter().all(|v| v.is_finite())
            {
                return Self {
                    axes,
                    offset,
                    subpixel: self.subpixel,
                };
            }
        }
        self
    }

    fn scrolled(mut self, node: &Mounted) -> Self {
        let [x, y] = node
            .rows
            .as_ref()
            .map_or([0.0; 2], |rows| [rows.horizontal_origin(), rows.origin()]);
        self.offset[0] += self.axes[0] * (node.scroll.x - x) as f32;
        self.offset[1] += self.axes[1] * (node.scroll.offset - y) as f32;
        self
    }

    fn pinned_child(self, node: &Mounted) -> Option<(NodeId, f32)> {
        let push = node.rows.as_ref()?.pinned_translation()?;
        Some((*node.children.last()?, self.offset[1] + self.axes[1] * push))
    }

    fn bounds(self, rect: Rect, dpi: Option<f32>) -> Option<Rect> {
        let edges = rect.edges();
        let [left, top, right, bottom] = std::array::from_fn(|i| {
            let edge = self.axes[i % 2] * edges[i] - self.offset[i % 2];
            dpi.map_or(edge, |scale| (edge * scale).round() / scale)
        });
        Rect::from_edges(left, top, right, bottom)
    }

    fn text(self, rect: Rect) -> Option<Rect> {
        if self.axes == [1.0; 2] {
            return self.bounds(rect, None);
        }
        // Keep shaping and caret coordinates in the destination text space; clips follow bounds.
        let [x, y, ..] = rect.edges();
        let [w, h] = rect.size();
        Rect::from_xywh(
            self.axes[0] * x - self.offset[0],
            self.axes[1] * y - self.offset[1],
            w,
            h,
        )
    }
}

fn logical_size(size: PhysicalSize, scale: f64) -> Size<f32> {
    Size {
        width: (f64::from(*size.width()) / scale) as f32,
        height: (f64::from(*size.height()) / scale) as f32,
    }
}

fn measure(
    nodes: &crate::fast_hash::FastMap<NodeId, Mounted>,
    text: &mut TextSystem,
    measure_cache: &mut MeasurementCache,
    id: NodeId,
    known: Size<Option<f32>>,
    available: Size<AvailableSpace>,
) -> Result<Option<Measurement>, UiError> {
    let node = nodes.get(&id).ok_or(UiError::Missing(id))?;
    if node.paint.fixed_text {
        return Ok(None);
    }
    let Some(label) = &node.label else {
        return Ok(None);
    };
    // 整形结果只取决于换行宽度（known.width 或水平可用空间），与垂直约束无关：
    // 缓存按换行宽度归一化，命中后再按当前 known.height 与行数上限计算最终高度。
    let wrap = known.width.or(match available.width {
        AvailableSpace::Definite(width) => Some(width.max(0.0)),
        AvailableSpace::MinContent => Some(0.0),
        AvailableSpace::MaxContent => None,
    });
    let wrap_key = if node.edit.is_some() {
        AvailableExtentKey::MaxContent
    } else {
        wrap.map_or(AvailableExtentKey::MaxContent, AvailableExtentKey::definite)
    };
    let cache_key = MeasureCacheKey::new(
        id,
        node.content_rev,
        wrap,
        None,
        wrap_key,
        AvailableExtentKey::MaxContent,
    );
    let shaped_metrics = measure_cache
        .get(&cache_key)
        .map(|hit| (hit.width(), hit.height(), hit.baseline()));
    let (width, height, raw_baseline) = if let Some(hit) = shaped_metrics {
        hit
    } else {
        let (label, wrap) = if node.edit.is_some() {
            ("M", None)
        } else {
            (label.as_ref(), wrap)
        };
        // 显示期大小写变换只影响渲染文本，不影响可访问名与测量缓存键（键已含 content_rev）。
        let transformed = node.paint.text_transform.apply(label);
        let shaped = text.shape(&transformed, style(node), wrap)?;
        let [width, height] = shaped.size();
        let baseline = shaped.first_baseline();
        measure_cache.insert(cache_key, CachedMeasurement::new(width, height, baseline));
        (width, height, baseline)
    };
    let final_w = known.width.unwrap_or(width);
    // `line-clamp-N` / `truncate` 写入的上限在测量阶段夹取：Taffy 不会把叶子的
    // max_size 回传给 measure 函数，只夹布局结果的话内容高度仍会撑开容器。
    let final_h = known.height.unwrap_or(height);
    let final_h = node.max_height.map_or(final_h, |cap| final_h.min(cap));
    let baseline = raw_baseline.map(|baseline| {
        if node.paint.center_text {
            baseline + (final_h - height) * 0.5
        } else {
            baseline
        }
    });
    Ok(Some(Measurement::with_all(
        Size {
            width: final_w,
            height: final_h,
        },
        baseline,
    )))
}

#[derive(Clone, Copy)]
struct Appearance {
    theme: Theme,
    reduced_motion: bool,
    reduced_transparency: bool,
    viewport_width: f32,
    focused: bool,
    focus_visible: bool,
    editor_focused: bool,
    hovered: bool,
    pressed: bool,
    input_hint: Option<&'static str>,
    shimmer_progress: Option<f64>,
    runtime_css: Option<crate::components::css::ResolvedRuntimeStyle>,
}

impl Appearance {
    fn background(self, node: &Mounted, recipe: Option<ColorToken>) -> Option<Fill> {
        if let Some(material) = node.paint.material {
            return Some(material.resolve(self.reduced_transparency).fill(self.theme));
        }
        let token = match node.role {
            Role::Button | Role::TextInput | Role::SearchInput if node.disabled => {
                Some(ColorToken::Disabled)
            }
            Role::SpinButton if node.disabled && node.edit.is_some() => Some(ColorToken::Disabled),
            Role::Button if recipe.is_some() => recipe,
            Role::Button if let Some(button) = node.paint.quiet_button => Some(match () {
                () if self.pressed => ColorToken::SubtlePressed,
                () if self.hovered && button.is_sidebar() => ColorToken::SidebarAccent,
                () if self.hovered => ColorToken::SubtleHover,
                () if button.selected() && button.is_sidebar() => ColorToken::SidebarPrimary,
                () if button.selected() => ColorToken::Selected,
                () if button.is_sidebar() => ColorToken::Sidebar,
                () => ColorToken::Subtle,
            }),
            Role::Button | Role::TreeItem if self.pressed => Some(ColorToken::Pressed),
            Role::Button | Role::TreeItem if self.hovered => Some(ColorToken::Hover),
            Role::Button => Some(ColorToken::Action),
            Role::TextInput | Role::SearchInput => Some(ColorToken::Surface),
            Role::SpinButton if node.edit.is_some() => Some(ColorToken::Surface),
            _ => None,
        };
        let color = node.paint.background.map_or_else(
            || token.map(|token| self.theme.color(token).into()),
            |source| Some(source.resolve(self.theme)),
        );
        let base = color?;
        if let (Some(phase), Some(progress)) = (node.paint.shimmer_phase, self.shimmer_progress) {
            let highlight = self.theme.color(ColorToken::OnDisabled);
            let tint_at = |offset: f64| {
                let angle = std::f64::consts::TAU * (progress + f64::from(phase) - offset);
                let opacity = 0.09 * (1.0 + angle.cos());
                Rgba::new(base.color().mix_oklab(highlight, opacity), *base.alpha())
            };
            return Some(Fill::Vertical {
                top: tint_at(0.0),
                bottom: tint_at(0.25),
            });
        }
        Some(Fill::Solid(base))
    }

    fn foreground(self, node: &Mounted, recipe: Option<ColorToken>) -> Rgba {
        let token = match node.role {
            Role::Button | Role::TextInput | Role::SearchInput if node.disabled => {
                ColorToken::OnDisabled
            }
            Role::SpinButton if node.disabled && node.edit.is_some() => ColorToken::OnDisabled,
            Role::Button if let Some(token) = recipe => token,
            Role::Button if let Some(button) = node.paint.quiet_button => {
                match (
                    button.is_sidebar(),
                    button.selected() && !self.hovered && !self.pressed,
                ) {
                    (true, true) => ColorToken::SidebarPrimaryForeground,
                    (false, true) => ColorToken::OnSelected,
                    (true, false) if self.hovered && !self.pressed => {
                        ColorToken::SidebarAccentForeground
                    }
                    (true, false) => ColorToken::SidebarForeground,
                    (false, false) => ColorToken::Text,
                }
            }
            Role::Button => ColorToken::OnAction,
            _ => ColorToken::Text,
        };
        node.paint.foreground.map_or_else(
            || self.theme.color(token).into(),
            |source| source.resolve(self.theme),
        )
    }
}

fn shadow_quad(bounds: Rect, radius: f32, spec: ShadowSpec, inset: bool) -> ShadowQuad {
    ShadowQuad::new(bounds, spec.color())
        .with_radius(radius)
        .with_blur(spec.blur())
        .with_spread(spec.spread())
        .with_offset(spec.offset())
        .with_inset(inset)
}

#[allow(clippy::too_many_arguments)]
fn paint(
    scene: &mut Scene,
    text: &mut TextSystem,
    id: NodeId,
    node: &mut Mounted,
    scale: f64,
    appearance: Appearance,
    fixed: (NodeId, Rect),
    ink: &mut Vec<Node>,
    quads: &mut Vec<ImageQuad>,
) -> Result<(), UiError> {
    let (root, viewport) = fixed;
    paint_watermark_portal(scene, text, node, root, viewport, scale)?;
    let geometry = node.geometry;
    // 若节点声明了 Tailwind/UnoCSS 原子类，结合实时交互态/主题/方向/视口宽求值并合并到当前绘制状态。
    let utility_style = node.classes.as_deref().map(|classes| {
        let is_dark = appearance
            .theme
            .color(ColorToken::Canvas)
            .relative_luminance()
            < 0.25;
        let container_w = geometry
            .bounds
            .map_or(appearance.viewport_width, |b| b.size()[0]);
        let state = crate::components::css::StyleState::new()
            .with_hovered(appearance.hovered)
            .with_pressed(appearance.pressed)
            .with_focused(appearance.focused, appearance.focus_visible)
            .with_disabled(node.disabled)
            .with_environment(
                is_dark,
                appearance.theme == Theme::CONTRAST,
                node.effective_direction == crate::components::Direction::Rtl,
                appearance.reduced_motion,
            )
            .with_widths(appearance.viewport_width, container_w);
        crate::components::css::UtilityCompiler::default().evaluate(classes, &state)
    });
    let palette = node.paint.button_recipe.map(|(variant, state)| {
        crate::components::widgets::ResolvedRecipe::palette(
            variant,
            state
                .with_hovered(state.is_hovered() || appearance.hovered)
                .with_pressed(state.is_pressed() || appearance.pressed),
        )
    });
    // 滤镜链烘焙到该节点自身的颜色上（背景/前景/边框），不作用于子节点与纹理，
    // 这与 CSS 的 filter 语义有差距，但避免了离屏合成的开销——已在 README 记录。
    let filter = utility_style
        .as_ref()
        .map_or_else(Default::default, |u| u.filter());
    // 过渡采样优先于静态配色：过渡进行中时用它给出的中间值。
    let sample = node.effective_transition_sample();
    let tw_mask = node.paint.tw_overrides | node.paint.inline_overrides;
    let foreground = sample.map_or_else(
        || {
            let class_fg = (tw_mask & crate::components::element::TW_OVERRIDE_FG == 0)
                .then(|| {
                    appearance
                        .runtime_css
                        .and_then(|c| c.color().map(Into::into))
                        .or_else(|| utility_style.as_ref().and_then(|u| u.foreground()))
                })
                .flatten();
            filter.apply(
                class_fg
                    .unwrap_or_else(|| appearance.foreground(node, palette.map(|(_, ink)| ink))),
            )
        },
        |sample| sample.foreground(),
    );
    let focused = appearance.focused;
    let focus_ring = node.paint.focus_ring.filter(|(_, keyboard_only)| {
        if *keyboard_only {
            appearance.focus_visible
        } else {
            focused
        }
    });
    let has_outer_focus =
        focus_ring.is_some_and(|(ring, _)| ring.offset() > 0.0 || ring.halo().is_some());
    // CSS 变换只影响该节点自身绘制的图元，不移动子节点布局（与 CSS 一致）：
    // 这里把 bounds/content 映射到变换后的位置，后续 Quad / 边框 / 文本都基于它。
    // 恒等变换时 map_rect 直接返回原矩形，没有额外开销。
    let transform = utility_style
        .as_ref()
        .map_or_else(Default::default, |u| u.transform());
    let geometry = if transform.is_identity() {
        geometry
    } else {
        let mapped = geometry.bounds.map(|bounds| Geometry {
            bounds: transform.map_rect(bounds, bounds),
            content: geometry
                .content
                .and_then(|content| transform.map_rect(bounds, content)),
        });
        mapped.unwrap_or(geometry)
    };
    let effective_radius = if tw_mask & crate::components::element::TW_OVERRIDE_RADIUS != 0 {
        node.paint.radius
    } else {
        appearance
            .runtime_css
            .and_then(|c| c.radius())
            .or_else(|| utility_style.as_ref().and_then(|u| u.radius()))
            .unwrap_or(node.paint.radius)
    } * transform.radius_factor();
    let effective_bg = sample
        .and_then(|sample| sample.background())
        .map(Fill::Solid)
        .or_else(|| {
            let class_bg = (tw_mask & crate::components::element::TW_OVERRIDE_BG == 0)
                .then(|| {
                    appearance
                        .runtime_css
                        .and_then(|c| c.background().map(|bg| Fill::Solid(bg.into())))
                        .or_else(|| utility_style.as_ref().and_then(|u| u.background_fill()))
                })
                .flatten();
            class_bg
                .or_else(|| appearance.background(node, palette.map(|(fill, _)| fill)))
                .map(|fill| apply_filter_to_fill(&filter, fill))
        });
    let mut draw = geometry
        .bounds
        .zip(effective_bg)
        .map(|(bounds, fill)| Quad::new(bounds, fill).rounded(effective_radius).into());
    ink.clear();
    let mut has_outer_shadow = false;
    if geometry.bounds.is_none()
        && !node
            .paint
            .watermark
            .as_ref()
            .is_some_and(|spec| spec.is_fullscreen())
    {
        node.watermark_cache = None;
    }
    if let Some(bounds) = geometry.bounds {
        let ring_draw = if tw_mask & crate::components::element::TW_OVERRIDE_RING != 0 {
            node.paint
                .ring
                .map(|(src, w)| (src.resolve(appearance.theme), w))
        } else {
            utility_style.as_ref().and_then(|u| u.ring()).or_else(|| {
                node.paint
                    .ring
                    .map(|(src, w)| (src.resolve(appearance.theme), w))
            })
        };
        let single = if tw_mask & crate::components::element::TW_OVERRIDE_SHADOW != 0 {
            None
        } else {
            utility_style
                .as_ref()
                .and_then(|u| u.shadow())
                .map(|(spec, inset)| {
                    if inset {
                        BoxShadow::Inset(spec)
                    } else {
                        BoxShadow::Outset(spec)
                    }
                })
        }
        .or_else(|| {
            let lvl = node
                .paint
                .elevation
                .filter(|&lvl| lvl != 0 && node.paint.shadow.is_none())?;
            let is_dark = appearance
                .theme
                .color(ColorToken::Canvas)
                .relative_luminance()
                < 0.25;
            let elev = if is_dark {
                Elevation::dark()
            } else {
                Elevation::light()
            };
            Some(BoxShadow::Outset(elev.level(usize::from(lvl))))
        });
        let shadows = if single.is_some() {
            single.as_slice()
        } else {
            node.paint
                .shadow
                .as_ref()
                .map_or(&[][..], ShadowStyle::as_slice)
        };
        if !shadows.is_empty() {
            let hide_outset = appearance.pressed
                && node.browser_button_keys
                && node.paint.press_travel != [0.0; 2];
            if !hide_outset {
                for spec in shadows.iter().rev().filter_map(|shadow| match shadow {
                    BoxShadow::Outset(spec) => Some(*spec),
                    BoxShadow::Inset(_) => None,
                }) {
                    ink.push(visual(
                        shadow_quad(bounds, effective_radius, spec, false),
                        None,
                    ));
                    has_outer_shadow = true;
                }
            }
            if has_outer_shadow && let Some(draw) = draw.take() {
                // Put the fill after its own shadows without lowering them behind ancestor fills.
                ink.push(visual(draw, None));
            }
            let border_width = ring_draw.map_or(0.0, |(_, width)| width);
            let [l, t, r, b] = bounds.edges();
            if let Some(padding_box) = Rect::from_edges(
                l + border_width,
                t + border_width,
                r - border_width,
                b - border_width,
            ) {
                for spec in shadows.iter().rev().filter_map(|shadow| match shadow {
                    BoxShadow::Inset(spec) => Some(*spec),
                    BoxShadow::Outset(_) => None,
                }) {
                    ink.push(visual(
                        shadow_quad(padding_box, effective_radius - border_width, spec, true),
                        None,
                    ));
                }
            }
        }
        if let Some((ring_color, width)) = ring_draw.filter(|(_, width)| *width > 0.0) {
            if effective_radius > 0.0 {
                ink.push(visual(
                    Quad::new(bounds, Fill::Solid(ring_color))
                        .rounded(effective_radius)
                        .stroked(width),
                    None,
                ));
            } else {
                let [l, t, r, b] = bounds.edges();
                for [x0, y0, x1, y1] in [
                    [l, t, r, (t + width).min(b)],
                    [l, (b - width).max(t + width), r, b],
                    [l, t + width, (l + width).min(r), b - width],
                    [(r - width).max(l + width), t + width, r, b - width],
                ] {
                    if let Some(rect) = Rect::from_edges(x0, y0, x1, y1) {
                        ink.push(visual(Quad::new(rect, Fill::Solid(ring_color)), None));
                    }
                }
            }
        }
    }
    if let Some(bounds) = geometry.content
        && let Some(bitmap) = &node.bitmap
    {
        ink.push(visual(ImageQuad::new(bitmap.clone(), bounds), None));
    }
    // 矢量视图：位图优先（两者同时存在时按 bitmap 渲染），否则按当前几何与主题
    // 缩放并着色。缩放发生在绘制阶段而不是构造阶段，因此尺寸变化不需要重新解析，
    // 主题切换也不需要重建视图。
    if node.bitmap.is_none()
        && let Some(spec) = &node.vector
        && let Some(bounds) = geometry.content
    {
        let [left, top, ..] = bounds.edges();
        let tint = spec.tint.resolve(appearance.theme);
        let paths = spec
            .frame
            .paths_at_tinted([left, top], bounds.size(), Some(tint));
        for path in paths {
            ink.push(visual(path, Some(bounds)));
        }
    }
    if let Some(spec) = &node.paint.watermark
        && !spec.is_fullscreen()
        && let Some(bounds) = geometry.bounds
    {
        let images = match spec.paint_at(text, &mut node.watermark_cache, bounds, viewport, scale) {
            Ok(images) => images,
            Err(error) => {
                node.watermark_cache = None;
                for item in node.ink.drain(..) {
                    scene.remove(item)?;
                }
                scene.update(id, Node::default().with_clip(Some(bounds)))?;
                return Err(error.into());
            }
        };
        for image in images {
            ink.push(visual(image, Some(bounds)).with_layer(spec.z_index()));
        }
    }
    if let Some(line) = &mut node.editor_line {
        line.candidate = None;
        if let Some(content) = geometry.content {
            paint_editor_line(text, line, content, scale, appearance, ink)?;
        }
    } else if let Some(content) = geometry.content
        && let Some(label) = &node.label
        && node.role != Role::CodeEditor
    {
        let [left, top, ..] = content.edges();
        let [width, _] = content.size();
        let mut origin = Point::new(left.into(), top.into());
        let (shaped, focused_caret, decoration) = if let Some(edit) = &node.edit {
            let (display, shaped) = edit.shape_display(text, style(node))?;
            let cursor = edit
                .displayed_cursor()
                .map(|byte| display.visual_byte(byte));
            let range = edit.decoration_range();
            (
                shaped,
                cursor,
                display.visual_byte(range.start)..display.visual_byte(range.end),
            )
        } else {
            let wrap = (!(node.paint.center_text && node.paint.fixed_text)).then_some(width);
            let transformed = node.paint.text_transform.apply(label);
            (text.shape(&transformed, style(node), wrap)?, None, 0..0)
        };
        if node.paint.center_text {
            let [ink_w, ink_h] = shaped.size();
            let [w, h] = content.size();
            let x = if node.paint.fixed_text {
                left + (w - ink_w) * 0.5
            } else {
                left
            };
            origin = Point::new(f64::from(x), f64::from(top + (h - ink_h) * 0.5));
        }
        let clip = if node.edit.is_some() || node.paint.fixed_text {
            Some(content)
        } else {
            geometry.bounds.filter(|_| has_outer_focus)
        };
        let caret = if let Some(edit) = &mut node.edit {
            edit.update_character_geometry(&shaped);
            let cursor = focused_caret
                .and_then(|byte| shaped.caret(byte))
                .or_else(|| {
                    (focused_caret.is_some())
                        .then(|| Rect::from_xywh(0.0, 0.0, 1.0, node.font_size))
                        .flatten()
                });
            let position =
                field_decoration(edit, &shaped, content, cursor, decoration, appearance, ink);
            origin.set_x(f64::from(left - edit.horizontal_offset));
            position
        } else {
            None
        };
        if let Some(edit) = &node.edit
            && edit.field.value.is_empty()
            && !edit.composing()
            && let Some(placeholder) = &edit.field.placeholder
        {
            let style = style(node);
            let hint = text.shape(placeholder, style, None)?;
            let color = if node.disabled {
                foreground
            } else {
                appearance.theme.color(ColorToken::TextSecondary).into()
            };
            push_text(text, &hint, origin, scale, color, clip, ink, quads)?;
        }
        if let Some(([dx, dy], color)) = node.paint.text_shadow {
            let offset = Point::new(*origin.x() + f64::from(dx), *origin.y() + f64::from(dy));
            push_text(text, &shaped, offset, scale, color, clip, ink, quads)?;
        }
        push_text(text, &shaped, origin, scale, foreground, clip, ink, quads)?;
        if node.paint.text_decoration != TextDecoration::None {
            for rect in shaped.decoration_rects(node.paint.text_decoration) {
                let translation = Projection {
                    offset: [-(*origin.x() as f32), -(*origin.y() as f32)],
                    ..Projection::default()
                };
                if let Some(rect) = translation.bounds(rect, None) {
                    ink.push(visual(Quad::new(rect, Fill::Solid(foreground)), clip));
                }
            }
        }
        if let Some(caret) = caret {
            ink.push(visual(Quad::new(caret, Fill::Solid(foreground)), clip));
        }
        if let Some(hint) = appearance.input_hint {
            let shaped = text.shape(hint, TextStyle::default().with_size(12.0), Some(width))?;
            let origin = Point::new(left.into(), f64::from(top + 20.0));
            push_text(text, &shaped, origin, scale, foreground, clip, ink, quads)?;
        }
    }
    if let Some((ring, _)) = focus_ring
        && let Some(bounds) = geometry.bounds
    {
        let [l, t, r, b] = bounds.edges();
        let offset = ring.offset();
        let rect =
            Rect::from_edges(l - offset, t - offset, r + offset, b + offset).unwrap_or(bounds);
        let stroke = Quad::new(rect, Fill::Solid(ring.color().into()))
            .rounded(ring.radius())
            .stroked(ring.width());
        if let Some((color, width)) = ring.halo() {
            let [l, t, r, b] = rect.edges();
            if let Some(halo) = Rect::from_edges(l - width, t - width, r + width, b + width) {
                ink.push(visual(
                    Quad::new(halo, Fill::Solid(color.into()))
                        .rounded(stroke.radius() + width)
                        .stroked(width),
                    None,
                ));
            }
        }
        ink.push(visual(stroke, None));
    } else if node.paint.focus_ring.is_none()
        && focused
        && let Some(bounds) = geometry.bounds
    {
        let [l, t, r, b] = bounds.edges();
        let outer = if node
            .paint
            .quiet_button
            .is_some_and(|button| button.is_sidebar())
        {
            ColorToken::SidebarRing
        } else {
            ColorToken::Focus
        };
        for (inset, width, token) in [(0.0, 2.0, outer), (2.0, 1.0, ColorToken::FocusInner)] {
            let [l, t, r, b] = [l + inset, t + inset, r - inset, b - inset];
            let color = appearance.theme.color(token).into();
            for [x0, y0, x1, y1] in [
                [l, t, r, (t + width).min(b)],
                [l, (b - width).max(t + width), r, b],
                [l, t + width, (l + width).min(r), b - width],
                [(r - width).max(l + width), t + width, r, b - width],
            ] {
                if let Some(rect) = Rect::from_edges(x0, y0, x1, y1) {
                    ink.push(visual(Quad::new(rect, Fill::Solid(color)), None));
                }
            }
        }
    }
    // 普通滚动视口启用 `.scrollbar(true)` 时在右侧叠加绘制轨道与比例滑块。
    if node.show_scrollbar
        && node.is_scrollable()
        && let Some(bounds) = geometry.bounds
        && let Some(scrollbar) =
            compute_scrollbar_geometry(bounds, node.scroll.offset, node.scroll.max)
    {
        let track_color = Rgba::new(appearance.theme.color(ColorToken::Disabled), 120);
        let thumb_color = Rgba::new(appearance.theme.color(ColorToken::Action), 190);
        ink.push(
            Node::default()
                .with_draw(Some(
                    Quad::new(scrollbar.track(), Fill::Solid(track_color))
                        .rounded(3.0)
                        .into(),
                ))
                .with_layer(1),
        );
        ink.push(
            Node::default()
                .with_draw(Some(
                    Quad::new(scrollbar.thumb(), Fill::Solid(thumb_color))
                        .rounded(3.0)
                        .into(),
                ))
                .with_layer(2),
        );
    }
    let effective_layer_spec = utility_style
        .as_ref()
        .and_then(|u| u.to_layer_spec())
        .or(node.paint.layer_spec);
    let node_clip = geometry.bounds.filter(|_| {
        node.clips_children() || (node.label.is_some() && !has_outer_shadow && !has_outer_focus)
    });
    scene.update(
        id,
        Node::default()
            .with_draw(draw)
            .with_clip(node_clip)
            .with_layer_spec(effective_layer_spec),
    )?;
    while node.ink.len() > ink.len() {
        if let Some(item) = node.ink.pop() {
            scene.remove(item)?;
        }
    }
    for (index, item) in ink.drain(..).enumerate() {
        if let Some(&id) = node.ink.get(index) {
            scene.update(id, item)?;
        } else {
            node.ink.push(scene.insert(Some(id), item)?);
        }
    }
    Ok(())
}

fn paint_watermark_portal(
    scene: &mut Scene,
    text: &mut TextSystem,
    node: &mut Mounted,
    root: NodeId,
    viewport: Rect,
    scale: f64,
) -> Result<(), UiError> {
    let spec = node
        .paint
        .watermark
        .clone()
        .filter(|spec| spec.is_fullscreen());
    let Some(spec) = spec else {
        if let Some(portal) = node.watermark_portal.take() {
            scene.remove(portal.id)?;
        }
        return Ok(());
    };
    let result = spec.paint_at(text, &mut node.watermark_cache, viewport, viewport, scale);
    let images = match result {
        Ok(images) => images,
        Err(error) => {
            node.watermark_cache = None;
            if let Some(portal) = node.watermark_portal.take() {
                scene.remove(portal.id)?;
            }
            return Err(error.into());
        }
    };
    if images.is_empty() {
        if let Some(portal) = node.watermark_portal.take() {
            scene.remove(portal.id)?;
        }
        return Ok(());
    }
    // Allocate only after complete raster/budget validation. The logical leaf
    // remains under its real parent; this visual is always owned by Ui.root.
    if node.watermark_portal.is_none() {
        let id = scene.insert(Some(root), Node::default().with_clip(Some(viewport)))?;
        node.watermark_portal = Some(Box::new(
            crate::components::widgets::watermark::WatermarkPortal {
                id,
                ink: Vec::new(),
            },
        ));
    }
    let result: Result<(), UiError> = (|| {
        let portal = node
            .watermark_portal
            .as_mut()
            .ok_or(UiError::Missing(root))?;
        scene.update(portal.id, Node::default().with_clip(Some(viewport)))?;
        while portal.ink.len() > images.len() {
            if let Some(id) = portal.ink.pop() {
                scene.remove(id)?;
            }
        }
        for (index, image) in images.into_iter().enumerate() {
            let visual = Node::default()
                .with_draw(Some(image.into()))
                .with_clip(Some(viewport))
                .with_layer(spec.z_index());
            if let Some(&id) = portal.ink.get(index) {
                scene.update(id, visual)?;
            } else {
                portal.ink.push(scene.insert(Some(portal.id), visual)?);
            }
        }
        Ok(())
    })();
    if result.is_err()
        && let Some(portal) = node.watermark_portal.take()
    {
        scene.remove(portal.id)?;
    }
    result
}

fn paint_editor_line(
    text: &mut TextSystem,
    line: &mut crate::components::widgets::code_editor::EditorLine,
    row: Rect,
    scale: f64,
    appearance: Appearance,
    ink: &mut Vec<Node>,
) -> Result<(), UiError> {
    use crate::components::widgets::code_editor::{gutter, shape};
    let [left, top, right, bottom] = row.edges();
    let gutter_end = (left + gutter(line.model.line_count())).min(right);
    let fill = |token| Fill::Solid(appearance.theme.color(token).into());
    let window = line.model.visual(line.index);
    if window.current {
        ink.push(visual(Quad::new(row, fill(ColorToken::Subtle)), None));
    }
    if let Some(gutter) = Rect::from_edges(left, top, gutter_end, bottom) {
        ink.push(visual(Quad::new(gutter, fill(ColorToken::Layer)), None));
        let number = shape(text, &(line.index + 1).to_string())?;
        let origin = Point::new(
            f64::from(gutter_end - 6.0 - number.size()[0]),
            f64::from(top + 2.0),
        );
        let shade = if window.current {
            ColorToken::Text
        } else {
            ColorToken::TextSecondary
        };
        ink.extend(
            text.paint(&number, origin, scale, appearance.theme.color(shade).into())?
                .into_iter()
                .map(|glyph| visual(glyph, Some(gutter))),
        );
    }
    let start = gutter_end + 6.0;
    let Some(code) = Rect::from_edges(gutter_end, top, (right - 6.0).max(gutter_end), bottom)
    else {
        return Ok(());
    };
    let y = top + 2.0;
    let foregrounds = line.model.foregrounds(&window, appearance.theme);
    let shape = text.shape_with_foregrounds(
        &window.text,
        crate::components::widgets::code_editor::style(),
        None,
        &foregrounds,
    )?;
    let place = |rect: Rect| {
        let [l, t, r, b] = rect.edges();
        Rect::from_edges(start + l, y + t, start + r, y + b)
    };
    if !window.selection.is_empty() && appearance.editor_focused {
        for rect in shape
            .selection(window.selection)
            .into_iter()
            .filter_map(place)
        {
            ink.push(visual(
                Quad::new(rect, fill(ColorToken::Selection)),
                Some(code),
            ));
        }
    }
    if window.selects_newline && appearance.editor_focused {
        let x = shape
            .caret(window.text.len())
            .map_or(0.0, |rect| rect.edges()[0]);
        if let Some(rect) = Rect::from_edges(start + x, y, start + x + 5.0, bottom - 2.0) {
            ink.push(visual(
                Quad::new(rect, fill(ColorToken::Selection)),
                Some(code),
            ));
        }
    }
    ink.extend(
        text.paint(
            &shape,
            Point::new(f64::from(start), f64::from(y)),
            scale,
            appearance.theme.color(ColorToken::Text).into(),
        )?
        .into_iter()
        .map(|glyph| visual(glyph, Some(code))),
    );
    if !window.preedit.is_empty() {
        for rect in shape
            .selection(window.preedit)
            .into_iter()
            .filter_map(place)
        {
            let [l, _, r, b] = rect.edges();
            if let Some(underline) = Rect::from_edges(l, b - 1.0, r, b) {
                ink.push(visual(
                    Quad::new(underline, fill(ColorToken::Focus)),
                    Some(code),
                ));
            }
        }
    }
    if appearance.editor_focused
        && let Some(byte) = window.caret
    {
        let caret = shape
            .caret(byte)
            .and_then(place)
            .or_else(|| Rect::from_xywh(start, y, 1.0, 16.0));
        line.candidate = caret.and_then(|rect| rect.intersect(code));
        if let Some(caret) = line.candidate {
            ink.push(visual(Quad::new(caret, fill(ColorToken::Text)), Some(code)));
        }
    }
    Ok(())
}

fn field_decoration(
    edit: &mut Edit,
    shaped: &ShapedText,
    content: Rect,
    cursor: Option<Rect>,
    range: Range<usize>,
    appearance: Appearance,
    ink: &mut Vec<Node>,
) -> Option<Rect> {
    if let Some(cursor) = cursor {
        let [left, _, right, _] = cursor.edges();
        let [width, _] = content.size();
        edit.horizontal_offset = edit
            .horizontal_offset
            .clamp((right - width).min(left), left);
    }
    let [left, top, ..] = content.edges();
    let origin_x = left - edit.horizontal_offset;
    let composing = edit.composing();
    if appearance.focused && !range.is_empty() {
        for rect in shaped.selection(range) {
            let [left, top_edge, right, bottom] = rect.edges();
            let top_edge = if composing { bottom - 1.0 } else { top_edge };
            if let Some(rect) = Rect::from_edges(
                left + origin_x,
                top_edge + top,
                right + origin_x,
                bottom + top,
            ) {
                let token = if composing {
                    ColorToken::Focus
                } else {
                    ColorToken::Selection
                };
                let color = appearance.theme.color(token);
                ink.push(visual(
                    Quad::new(rect, Fill::Solid(color.into())),
                    Some(content),
                ));
            }
        }
    }
    let caret = cursor.and_then(|rect| {
        let [left, top_edge, right, bottom] = rect.edges();
        Rect::from_edges(
            left + origin_x,
            top_edge + top,
            right + origin_x,
            bottom + top,
        )
    });
    edit.cursor_rect = caret.and_then(|rect| rect.intersect(content));
    caret.filter(|_| appearance.focused)
}

/// 对填充应用颜色滤镜。
///
/// 只处理实色：渐变需要对每个色标分别过滤并重建填充，代价更高且当前需求不足以
/// 证明其必要性；渐变保持原样而不是悄悄返回错误颜色。
fn apply_filter_to_fill(filter: &crate::components::css::FilterSpec, fill: Fill) -> Fill {
    match fill {
        Fill::Solid(color) => Fill::Solid(filter.apply(color)),
        other => other,
    }
}

/// 把一段已整形文本绘制成图元并追加进 `ink`，字形四元组经 `quads` 复用缓冲区中转。
#[allow(clippy::too_many_arguments)]
fn push_text(
    text: &mut TextSystem,
    shaped: &ShapedText,
    origin: Point,
    scale: f64,
    color: Rgba,
    clip: Option<Rect>,
    ink: &mut Vec<Node>,
    quads: &mut Vec<ImageQuad>,
) -> Result<(), UiError> {
    text.paint_into(shaped, origin, scale, color, quads)?;
    ink.extend(quads.drain(..).map(|quad| visual(quad, clip)));
    Ok(())
}

fn visual(draw: impl Into<Primitive>, clip: Option<Rect>) -> Node {
    Node::default().with_draw(Some(draw.into())).with_clip(clip)
}

pub(crate) fn style(node: &Mounted) -> TextStyle<'_> {
    TextStyle::default()
        .with_size(node.font_size)
        .with_weight(node.font_weight)
        .with_family(node.font_family.as_deref())
        .with_tabular_numbers(node.tabular_numbers)
        .with_italic(node.italic)
        .with_line_height(node.line_height)
        .with_letter_spacing(node.paint.letter_spacing)
        // 只在显式设置了 `text-*` 时覆盖对齐；否则保留 `centered_lines` 的旧通道。
        .with_optional_alignment(node.alignment)
        // 行数上限在整形层表达，避免只夹高度留下半行。
        .with_max_rows(usize::from(node.max_rows.unwrap_or(0)))
        .with_centered_lines(node.paint.center_text && !node.paint.fixed_text)
        .with_quantized_layout(
            node.browser_button_keys && node.line_height == TextLineHeight::Normal,
        )
}
