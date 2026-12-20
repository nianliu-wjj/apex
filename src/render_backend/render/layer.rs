//! GPU 图层隔离、物理像素对齐、纹理池 LRU 预算与设备丢失恢复（见 §3.8）。
//!
//! 遵循决策 A9：默认 `Inline`；仅当独立重绘频率、自定义渲染、整层效果或大块静态缓存
//! 成立时启用离屏 `Texture` 图层。本模块维护与后端解耦的图层调度、物理像素对齐、
//! 滞回重建、64 MiB LRU 预算和设备丢失状态机，无需 GPU 硬件即可做完整确定性测试。

use std::collections::{HashMap, HashSet};

use apex_base::core::Rect;

/// 默认离屏图层总显存驻留预算（64 MiB，见 §3.8.7）。
pub const DEFAULT_LAYER_BUDGET_BYTES: usize = 64 * 1024 * 1024;

/// 尺寸桶步长（像素），用于池化复用并抑制缩放拖拽抖动。
pub const SIZE_BUCKET_STEP_PX: u32 = 64;

/// 缩放重建滞回阈值（像素）：物理尺寸变化 ≤ 1 px 时复用原纹理，避免抖动。
pub const RESIZE_HYSTERESIS_PX: u32 = 1;

/// 2D 仿射变换（用于整层合成变换）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerTransform2D {
    matrix: [f32; 4],
    translate: [f32; 2],
}

impl Default for LayerTransform2D {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl LayerTransform2D {
    /// 单位变换。
    pub const IDENTITY: Self = Self {
        matrix: [1.0, 0.0, 0.0, 1.0],
        translate: [0.0, 0.0],
    };

    /// 构造 2D 仿射变换。
    #[must_use]
    pub const fn new(matrix: [f32; 4], translate: [f32; 2]) -> Self {
        Self { matrix, translate }
    }

    /// 2×2 线性矩阵 `[m00, m01, m10, m11]`。
    #[must_use]
    pub const fn matrix(&self) -> [f32; 4] {
        self.matrix
    }

    /// 平移偏移 `[tx, ty]`。
    #[must_use]
    pub const fn translate(&self) -> [f32; 2] {
        self.translate
    }

    /// 构造纯平移变换。
    #[must_use]
    pub const fn translation(tx: f32, ty: f32) -> Self {
        Self {
            matrix: [1.0, 0.0, 0.0, 1.0],
            translate: [tx, ty],
        }
    }

    /// 是否为单位变换。
    #[must_use]
    pub fn is_identity(self) -> bool {
        self == Self::IDENTITY
    }
}

/// 离屏纹理重绘与缓存淘汰策略（见 §3.8.2 / §3.8.7）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TexturePolicy {
    /// 仅在面板 `request_repaint` 后下一帧重绘；随面板卸载释放。
    OnDemand,
    /// 每帧重绘（视频/持续动画/3D）；**不受 LRU 预算淘汰**。
    Continuous,
    /// 静态/滚动大块内容缓存：主窗口重绘不触发重渲染；受单层上限与总预算 LRU 管理。
    Cached {
        /// 单层缓存字节上限。
        max_bytes: usize,
    },
}

/// 整层合成效果参数。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerEffects {
    opacity: f32,
    transform: LayerTransform2D,
    blur_sigma: f32,
    rounded_clip: Option<[f32; 4]>,
}

impl LayerEffects {
    /// 构造整层合成效果参数。
    #[must_use]
    pub const fn new(
        opacity: f32,
        transform: LayerTransform2D,
        blur_sigma: f32,
        rounded_clip: Option<[f32; 4]>,
    ) -> Self {
        Self {
            opacity,
            transform,
            blur_sigma,
            rounded_clip,
        }
    }

    /// 整层不透明度。
    #[must_use]
    pub const fn opacity(&self) -> f32 {
        self.opacity
    }

    /// 整层合成变换。
    #[must_use]
    pub const fn transform(&self) -> LayerTransform2D {
        self.transform
    }

    /// 模糊标准差 σ。
    #[must_use]
    pub const fn blur_sigma(&self) -> f32 {
        self.blur_sigma
    }

    /// 可选圆角裁剪半径。
    #[must_use]
    pub const fn rounded_clip(&self) -> Option<[f32; 4]> {
        self.rounded_clip
    }
}

impl Default for LayerEffects {
    fn default() -> Self {
        Self {
            opacity: 1.0,
            transform: LayerTransform2D::IDENTITY,
            blur_sigma: 0.0,
            rounded_clip: None,
        }
    }
}

/// 图层隔离规格（见 §3.8.2）。
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub enum IsolationLayerSpec {
    /// 默认内联绘制，不分配离屏纹理。
    #[default]
    Inline,
    /// 分配独立离屏纹理并在合成阶段应用整层效果。
    Texture {
        /// 重绘与缓存策略。
        policy: TexturePolicy,
        /// 整层效果。
        effects: LayerEffects,
    },
}

/// 离屏纹理像素格式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayerTextureFormat {
    /// SDR sRGB 8-bit 预乘 RGBA（4 bytes/px）。
    Rgba8UnormSrgb,
    /// HDR/线性中间目标 16-bit 浮点 RGBA（8 bytes/px）。
    Rgba16Float,
}

impl LayerTextureFormat {
    /// 每像素字节数。
    #[must_use]
    pub const fn bytes_per_pixel(self) -> usize {
        match self {
            Self::Rgba8UnormSrgb => 4,
            Self::Rgba16Float => 8,
        }
    }
}

/// 对齐到物理像素网格的图层几何（见 §3.8.6）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhysicalLayerRect {
    origin_px: [i32; 2],
    size_px: [u32; 2],
    aligned_logical: Rect,
}

impl PhysicalLayerRect {
    /// 吸附整数物理像素后的左上角原点（物理像素）。
    #[must_use]
    pub const fn origin_px(&self) -> [i32; 2] {
        self.origin_px
    }

    /// 向上取整后的纹理尺寸（物理像素，至少 `1×1`）。
    #[must_use]
    pub const fn size_px(&self) -> [u32; 2] {
        self.size_px
    }

    /// 按实际纹理尺寸换回的逻辑矩形。
    #[must_use]
    pub const fn aligned_logical(&self) -> Rect {
        self.aligned_logical
    }
    /// 把逻辑矩形在给定 DPI 缩放因子下吸附到整数物理像素网格。
    #[must_use]
    pub fn align(logical: Rect, scale: f32) -> Option<Self> {
        if !scale.is_finite() || scale <= 0.0 {
            return None;
        }
        let [l, t, r, b] = logical.edges();
        let ox = (l * scale).round() as i32;
        let oy = (t * scale).round() as i32;
        let w = ((r - l) * scale).ceil().max(1.0) as u32;
        let h = ((b - t) * scale).ceil().max(1.0) as u32;
        let aligned_logical = Rect::from_xywh(
            ox as f32 / scale,
            oy as f32 / scale,
            w as f32 / scale,
            h as f32 / scale,
        )?;
        Some(Self {
            origin_px: [ox, oy],
            size_px: [w, h],
            aligned_logical,
        })
    }

    /// 按尺寸桶步长向上规整池化纹理尺寸。
    #[must_use]
    pub const fn bucketed_size(self) -> [u32; 2] {
        [
            round_up_bucket(self.size_px[0]),
            round_up_bucket(self.size_px[1]),
        ]
    }

    /// 结合滞回阈值判断是否必须重建纹理（变化 > 1px 才重建）。
    #[must_use]
    pub const fn needs_recreate(previous_px: [u32; 2], next_px: [u32; 2]) -> bool {
        previous_px[0].abs_diff(next_px[0]) > RESIZE_HYSTERESIS_PX
            || previous_px[1].abs_diff(next_px[1]) > RESIZE_HYSTERESIS_PX
    }
}

const fn round_up_bucket(px: u32) -> u32 {
    let clamped = if px == 0 { 1 } else { px };
    let rem = clamped % SIZE_BUCKET_STEP_PX;
    if rem == 0 {
        clamped
    } else {
        clamped.saturating_add(SIZE_BUCKET_STEP_PX - rem)
    }
}

/// 图层唯一标识（通常映射为宿主 `NodeId` 的原始值）。
pub type LayerId = u64;

/// 图层池化分配结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerAllocation {
    /// 成功持有离屏纹理句柄。
    Texture {
        /// 纹理池句柄。
        texture_id: u64,
        /// 实际分配的池化桶尺寸（物理像素）。
        bucket_px: [u32; 2],
        /// 本帧是否需要重渲染内容（`Cached` 命中时为 `false`）。
        needs_render: bool,
    },
    /// 预算超限或分配失败，安全回退为 `Inline` 绘制（不崩）。
    FallbackInline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct BucketKey {
    width: u32,
    height: u32,
    format: LayerTextureFormat,
}

#[derive(Debug, Clone)]
struct ResidentLayer {
    texture_id: u64,
    bucket: BucketKey,
    logical_px: [u32; 2],
    bytes: usize,
    policy: TexturePolicy,
    last_used_frame: u64,
    dirty: bool,
    visible: bool,
    /// 隐藏后已停留的帧数；`Cached` 层延迟 1 帧再淘汰，避免显隐闪烁（§3.8.7）。
    hidden_frames: u8,
}

/// 纹理池与 LRU 驻留预算管理器（默认 64 MiB，见 §3.8.7）。
#[derive(Debug)]
pub struct LayerTexturePool {
    budget_bytes: usize,
    used_bytes: usize,
    frame_index: u64,
    next_texture_id: u64,
    device_generation: u64,
    residents: HashMap<LayerId, ResidentLayer>,
    free_buckets: HashMap<BucketKey, Vec<u64>>,
    fallback_logged: HashSet<LayerId>,
    simulated_alloc_failure: bool,
}

impl Default for LayerTexturePool {
    fn default() -> Self {
        Self::new(DEFAULT_LAYER_BUDGET_BYTES)
    }
}

impl LayerTexturePool {
    /// 用指定显存字节预算创建纹理池。
    #[must_use]
    pub fn new(budget_bytes: usize) -> Self {
        Self {
            budget_bytes: budget_bytes.max(1024),
            used_bytes: 0,
            frame_index: 0,
            next_texture_id: 1,
            device_generation: 1,
            residents: HashMap::new(),
            free_buckets: HashMap::new(),
            fallback_logged: HashSet::new(),
            simulated_alloc_failure: false,
        }
    }

    /// 当前总字节预算。
    #[must_use]
    pub const fn budget_bytes(&self) -> usize {
        self.budget_bytes
    }

    /// 当前已驻留字节数。
    #[must_use]
    pub const fn used_bytes(&self) -> usize {
        self.used_bytes
    }

    /// 当前设备代数（每次设备丢失重建递增）。
    #[must_use]
    pub const fn device_generation(&self) -> u64 {
        self.device_generation
    }

    /// 当前驻留图层数。
    #[must_use]
    pub fn resident_count(&self) -> usize {
        self.residents.len()
    }

    /// 标记指定图层需要重绘（`OnDemand` / `Cached` 失效）。
    pub fn mark_dirty(&mut self, id: LayerId) {
        if let Some(layer) = self.residents.get_mut(&id) {
            layer.dirty = true;
        }
    }

    /// 标记图层隐藏状态；非 `Cached` 立即释放，`Cached` 延迟一帧淘汰（§3.8.7）。
    pub fn set_visible(&mut self, id: LayerId, visible: bool) {
        if let Some(layer) = self.residents.get_mut(&id) {
            layer.visible = visible;
            if visible {
                layer.hidden_frames = 0;
            }
        }
        if !visible
            && let Some(layer) = self.residents.get(&id)
            && !matches!(layer.policy, TexturePolicy::Cached { .. })
        {
            self.release_layer(id);
        }
    }

    /// 推进帧序号，对隐藏超过 1 帧的 `Cached` 图层执行延迟淘汰。
    pub fn begin_frame(&mut self) {
        self.frame_index = self.frame_index.saturating_add(1);
        let mut to_evict = Vec::new();
        for (&id, layer) in &mut self.residents {
            if !layer.visible {
                layer.hidden_frames = layer.hidden_frames.saturating_add(1);
                if layer.hidden_frames > 1 {
                    to_evict.push(id);
                }
            }
        }
        for id in to_evict {
            self.release_layer(id);
        }
    }

    /// DPI 变化时使所有图层失效并归还纹理池，下一帧按新 DPI 惰性重建（§3.8.6）。
    pub fn on_dpi_changed(&mut self) {
        #[cfg(feature = "logging")]
        apex_base::log::info!(
            target: "apex.render",
            residents = self.residents.len(),
            "invalidating isolated layers after DPI change"
        );
        let ids: Vec<LayerId> = self.residents.keys().copied().collect();
        for id in ids {
            self.release_layer(id);
        }
    }

    /// GPU 设备丢失回调：清空所有驻留与池中纹理句柄（§3.8.6）。
    pub fn gpu_released(&mut self) {
        #[cfg(feature = "logging")]
        apex_base::log::warn!(
            target: "apex.render",
            generation = self.device_generation,
            residents = self.residents.len(),
            "releasing all isolated GPU layer textures on device lost"
        );
        self.residents.clear();
        self.free_buckets.clear();
        self.used_bytes = 0;
    }

    /// GPU 设备重建完成回调：递增设备代数，后续绘制将惰性重建所有图层。
    pub fn gpu_init(&mut self) {
        self.device_generation = self.device_generation.saturating_add(1);
        self.fallback_logged.clear();
        #[cfg(feature = "logging")]
        apex_base::log::info!(
            target: "apex.render",
            generation = self.device_generation,
            "isolated layer pool ready on recovered GPU device"
        );
    }

    /// 为指定图层获取或分配离屏纹理。
    ///
    /// 若单层超过自身上限、模拟分配失败或淘汰所有可淘汰层后仍无法满足总预算，
    /// 回退 [`LayerAllocation::FallbackInline`] 并只记录一次告警日志（§3.8.7 / §3.8.11 #5）。
    pub fn acquire(
        &mut self,
        id: LayerId,
        rect: PhysicalLayerRect,
        format: LayerTextureFormat,
        policy: TexturePolicy,
    ) -> LayerAllocation {
        let bucket_px = rect.bucketed_size();
        let bucket = BucketKey {
            width: bucket_px[0],
            height: bucket_px[1],
            format,
        };
        let bytes = (bucket.width as usize)
            .saturating_mul(bucket.height as usize)
            .saturating_mul(format.bytes_per_pixel());

        if let TexturePolicy::Cached { max_bytes } = policy
            && bytes > max_bytes
        {
            self.log_fallback_once(id, "layer exceeds per-layer Cached max_bytes");
            return LayerAllocation::FallbackInline;
        }

        // 检查现有驻留层：尺寸在滞回阈值内且格式未变时直接复用。
        if let Some(existing) = self.residents.get_mut(&id)
            && existing.bucket.format == format
            && !PhysicalLayerRect::needs_recreate(existing.logical_px, rect.size_px)
        {
            existing.last_used_frame = self.frame_index;
            existing.visible = true;
            existing.hidden_frames = 0;
            existing.policy = policy;
            let needs_render = match policy {
                TexturePolicy::Continuous => true,
                TexturePolicy::OnDemand | TexturePolicy::Cached { .. } => {
                    let was_dirty = existing.dirty;
                    existing.dirty = false;
                    was_dirty
                }
            };
            return LayerAllocation::Texture {
                texture_id: existing.texture_id,
                bucket_px: [existing.bucket.width, existing.bucket.height],
                needs_render,
            };
        }

        // 旧尺寸超滞回或格式变更：先归还旧纹理再按新桶分配。
        if self.residents.contains_key(&id) {
            self.release_layer(id);
        }

        if self.simulated_alloc_failure {
            self.log_fallback_once(id, "texture allocation failed");
            return LayerAllocation::FallbackInline;
        }

        // 若超总预算，按 LRU 淘汰最久未用的非 Continuous 层（Continuous 豁免，§3.8.7）。
        if self.used_bytes.saturating_add(bytes) > self.budget_bytes {
            self.evict_lru_for(bytes);
        }

        if self.used_bytes.saturating_add(bytes) > self.budget_bytes
            && !matches!(policy, TexturePolicy::Continuous)
        {
            self.log_fallback_once(id, "layer pool budget exhausted");
            return LayerAllocation::FallbackInline;
        }

        let texture_id = self
            .free_buckets
            .get_mut(&bucket)
            .and_then(Vec::pop)
            .unwrap_or_else(|| {
                let id = self.next_texture_id;
                self.next_texture_id = self.next_texture_id.saturating_add(1);
                id
            });

        self.used_bytes = self.used_bytes.saturating_add(bytes);
        self.residents.insert(
            id,
            ResidentLayer {
                texture_id,
                bucket,
                logical_px: rect.size_px,
                bytes,
                policy,
                last_used_frame: self.frame_index,
                dirty: false,
                visible: true,
                hidden_frames: 0,
            },
        );
        self.fallback_logged.remove(&id);

        LayerAllocation::Texture {
            texture_id,
            bucket_px,
            needs_render: true,
        }
    }

    /// 卸载或释放图层，把纹理还回自由桶池。
    pub fn release_layer(&mut self, id: LayerId) {
        if let Some(layer) = self.residents.remove(&id) {
            self.used_bytes = self.used_bytes.saturating_sub(layer.bytes);
            self.free_buckets
                .entry(layer.bucket)
                .or_default()
                .push(layer.texture_id);
        }
    }

    /// 测试专用：注入模拟分配失败以验证 `Inline` 回退与单次日志契约。
    #[cfg(test)]
    pub(crate) fn set_simulated_alloc_failure(&mut self, fail: bool) {
        self.simulated_alloc_failure = fail;
    }

    /// 返回曾触发过 `Inline` 回退告警的图层计数（用于断言只记录一次）。
    #[must_use]
    pub fn fallback_logged_count(&self) -> usize {
        self.fallback_logged.len()
    }

    fn evict_lru_for(&mut self, incoming_bytes: usize) {
        while self.used_bytes.saturating_add(incoming_bytes) > self.budget_bytes {
            let candidate = self
                .residents
                .iter()
                .filter(|(_, layer)| !matches!(layer.policy, TexturePolicy::Continuous))
                .min_by_key(|(_, layer)| layer.last_used_frame)
                .map(|(&id, _)| id);
            let Some(victim) = candidate else {
                break;
            };
            self.release_layer(victim);
        }
    }

    fn log_fallback_once(&mut self, id: LayerId, reason: &str) {
        if self.fallback_logged.insert(id) {
            #[cfg(feature = "logging")]
            apex_base::log::warn!(
                target: "apex.render",
                layer_id = id,
                reason = reason,
                "falling back isolated layer to Inline"
            );
            let _ = reason;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn aligned_rect(
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        scale: f32,
    ) -> Result<PhysicalLayerRect, &'static str> {
        let logical = Rect::from_xywh(x, y, w, h).ok_or("invalid rect")?;
        PhysicalLayerRect::align(logical, scale).ok_or("invalid align")
    }

    #[test]
    fn fractional_dpi_snaps_origin_to_integer_physical_pixels() -> Result<(), &'static str> {
        let a = aligned_rect(10.3, 20.7, 100.2, 50.1, 1.5)?;
        // 10.3 * 1.5 = 15.45 -> 15; 20.7 * 1.5 = 31.05 -> 31
        assert_eq!(a.origin_px, [15, 31]);
        // ceil(100.2 * 1.5) = 151; ceil(50.1 * 1.5) = 76
        assert_eq!(a.size_px, [151, 76]);
        assert_eq!(a.bucketed_size(), [192, 128]);
        assert!(!PhysicalLayerRect::needs_recreate([100, 100], [101, 99]));
        assert!(PhysicalLayerRect::needs_recreate([100, 100], [102, 100]));
        Ok(())
    }

    #[test]
    fn lru_evicts_oldest_cached_layer_and_exempts_continuous_layers() -> Result<(), &'static str> {
        // 64x64 RGBA8 = 16 KiB; 预算 32 KiB 最多装 2 个桶。
        let mut pool = LayerTexturePool::new(32 * 1024);
        let r = aligned_rect(0.0, 0.0, 64.0, 64.0, 1.0)?;

        pool.begin_frame();
        assert!(matches!(
            pool.acquire(
                1,
                r,
                LayerTextureFormat::Rgba8UnormSrgb,
                TexturePolicy::Continuous
            ),
            LayerAllocation::Texture {
                needs_render: true,
                ..
            }
        ));
        pool.begin_frame();
        assert!(matches!(
            pool.acquire(
                2,
                r,
                LayerTextureFormat::Rgba8UnormSrgb,
                TexturePolicy::Cached {
                    max_bytes: 32 * 1024
                }
            ),
            LayerAllocation::Texture {
                needs_render: true,
                ..
            }
        ));
        // 第三个 Cached 层到来：淘汰层 2，绝不淘汰 Continuous 层 1。
        pool.begin_frame();
        assert!(matches!(
            pool.acquire(
                3,
                r,
                LayerTextureFormat::Rgba8UnormSrgb,
                TexturePolicy::Cached {
                    max_bytes: 32 * 1024
                }
            ),
            LayerAllocation::Texture {
                needs_render: true,
                ..
            }
        ));
        assert!(
            pool.residents.contains_key(&1),
            "Continuous layer must be exempt"
        );
        assert!(
            !pool.residents.contains_key(&2),
            "Oldest Cached layer must be evicted"
        );
        assert!(pool.residents.contains_key(&3));
        Ok(())
    }

    #[test]
    fn cached_layer_skips_rerender_on_clean_frames_and_delays_hidden_eviction_by_one_frame()
    -> Result<(), &'static str> {
        let mut pool = LayerTexturePool::default();
        let r = aligned_rect(0.0, 0.0, 64.0, 64.0, 1.0)?;
        let policy = TexturePolicy::Cached {
            max_bytes: 1024 * 1024,
        };
        pool.begin_frame();
        assert!(matches!(
            pool.acquire(10, r, LayerTextureFormat::Rgba8UnormSrgb, policy),
            LayerAllocation::Texture {
                needs_render: true,
                ..
            }
        ));
        // 主窗口重绘但层未脏：不重渲染。
        pool.begin_frame();
        assert!(matches!(
            pool.acquire(10, r, LayerTextureFormat::Rgba8UnormSrgb, policy),
            LayerAllocation::Texture {
                needs_render: false,
                ..
            }
        ));
        // 隐藏后延迟 1 帧保留，第 2 帧才淘汰。
        pool.set_visible(10, false);
        pool.begin_frame();
        assert_eq!(pool.resident_count(), 1);
        pool.begin_frame();
        assert_eq!(pool.resident_count(), 0);
        Ok(())
    }

    #[test]
    fn alloc_failure_falls_back_to_inline_and_logs_once_until_device_recovery()
    -> Result<(), &'static str> {
        let mut pool = LayerTexturePool::default();
        let r = aligned_rect(0.0, 0.0, 64.0, 64.0, 1.0)?;
        pool.set_simulated_alloc_failure(true);
        assert_eq!(
            pool.acquire(
                7,
                r,
                LayerTextureFormat::Rgba8UnormSrgb,
                TexturePolicy::OnDemand
            ),
            LayerAllocation::FallbackInline
        );
        assert_eq!(
            pool.acquire(
                7,
                r,
                LayerTextureFormat::Rgba8UnormSrgb,
                TexturePolicy::OnDemand
            ),
            LayerAllocation::FallbackInline
        );
        assert_eq!(pool.fallback_logged_count(), 1);

        // 设备丢失 + 重建后恢复正常分配。
        pool.gpu_released();
        pool.gpu_init();
        assert_eq!(pool.device_generation(), 2);
        pool.set_simulated_alloc_failure(false);
        assert!(matches!(
            pool.acquire(
                7,
                r,
                LayerTextureFormat::Rgba8UnormSrgb,
                TexturePolicy::OnDemand
            ),
            LayerAllocation::Texture {
                needs_render: true,
                ..
            }
        ));
        Ok(())
    }
}
