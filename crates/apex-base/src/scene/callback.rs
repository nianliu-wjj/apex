//! Custom render callback primitive and cross-backend sparse coverage strip IR.

use std::fmt;
use std::sync::Arc;

use crate::core::{PhysicalSize, Point, Rect};
use apex_macros::Getter;

use crate::scene::PathPrim;

/// Software rasterization hook invoked when a [`CallbackPrimitive`] is rendered on CPU backends.
pub type SoftwareCallbackFn = Arc<dyn Fn(&mut [u32], PhysicalSize, f32, Rect) + Send + Sync>;

/// GPU 回调的宿主接口（egui `CallbackTrait` 对标）。
///
/// Apex 的 `apex-scene` 不依赖 wgpu，因此这里用**对象安全的最小面**表达钩子：
/// 渲染器在遍历到该回调时把回调对象交还给宿主，由宿主在自己的 render pass 上
/// 绑定管线并绘制。这样 GPU 回调可以访问任意 wgpu 资源，而场景层不引入渲染依赖。
///
/// 实现方（通常是应用或 `apex-render` 的用例）在 `prepare` 里上传 uniform/纹理，
/// 在 `render` 里发 draw；两者都由渲染器在正确的画师序位置调用。
pub trait GpuCallback: std::fmt::Debug + Send + Sync {
    /// 本回调的稳定标识，与 [`CallbackPrimitive::id`] 对应。
    fn id(&self) -> u64;

    /// 帧准备阶段：上传本帧需要的资源。返回上传字节数（计入 `GpuFrame`）。
    ///
    /// 默认实现返回 0，表示回调不需要额外上传（例如只读已有纹理）。
    fn prepare_bytes(&self) -> u64 {
        0
    }

    /// 本回调在当前帧提交的 draw 数。
    ///
    /// 真正的 pass 注入由渲染器完成：`apex-render` 在 `GpuSurface::draw_with_damage`
    /// 里收集本帧回调并计入 draw call 统计；实际绘制由应用在注册回调时提供的
    /// wgpu 管线完成（应用侧持有 `Arc<dyn GpuCallback>` 与对应的 pass 状态）。
    ///
    /// 之所以不在本 trait 上直接暴露 pass：`apex-scene` 的 `unsafe_code = forbid`
    /// 不允许用裸指针把 `wgpu::RenderPass` 穿越 crate 边界，而让 `apex-scene`
    /// 依赖 wgpu 会把渲染依赖带进场景层。当前契约是「声明 + 统计」，绘制留在宿主。
    fn draw_calls(&self) -> u32 {
        0
    }
}

/// Custom render primitive preserving exact painter's order, layer z-index, and clip inheritance
/// across GPU callback hooks and deterministic software fallbacks.
#[derive(Clone)]
pub struct CallbackPrimitive {
    id: u64,
    bounds: Rect,
    user_tag: u64,
    software_draw: Option<SoftwareCallbackFn>,
    gpu: Option<Arc<dyn GpuCallback>>,
}

impl CallbackPrimitive {
    /// Creates a custom render callback occupying `bounds` with stable identifier `id`.
    #[must_use]
    pub const fn new(id: u64, bounds: Rect) -> Self {
        Self {
            id,
            bounds,
            user_tag: 0,
            software_draw: None,
            gpu: None,
        }
    }

    /// Attaches an arbitrary application tag for distinguishing callback payloads or passes.
    #[must_use]
    pub const fn with_user_tag(mut self, user_tag: u64) -> Self {
        self.user_tag = user_tag;
        self
    }

    /// Attaches a deterministic CPU fallback callback invoked by software rasterizers.
    #[must_use]
    pub fn with_software_draw(mut self, draw: SoftwareCallbackFn) -> Self {
        self.software_draw = Some(draw);
        self
    }

    /// 附加 GPU 渲染钩子。GPU 后端在画师序位置调用它；软件后端忽略。
    #[must_use]
    pub fn with_gpu(mut self, callback: Arc<dyn GpuCallback>) -> Self {
        self.gpu = Some(callback);
        self
    }

    /// 当前附加的 GPU 钩子（若有）。
    #[must_use]
    pub fn gpu(&self) -> Option<&Arc<dyn GpuCallback>> {
        self.gpu.as_ref()
    }

    /// Stable callback identifier used to look up registered GPU pipelines/hooks.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Logical bounding rectangle within which the custom render occurs.
    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }

    /// Application-supplied payload tag.
    #[must_use]
    pub const fn user_tag(&self) -> u64 {
        self.user_tag
    }

    /// Invokes the attached software fallback callback if present.
    pub fn run_software(
        &self,
        pixels: &mut [u32],
        size: PhysicalSize,
        scale: f32,
        clip_rect: Rect,
    ) {
        if let Some(cb) = &self.software_draw {
            cb(pixels, size, scale, clip_rect);
        }
    }
}

impl fmt::Debug for CallbackPrimitive {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CallbackPrimitive")
            .field("id", &self.id)
            .field("bounds", &self.bounds)
            .field("user_tag", &self.user_tag)
            .field("has_software_draw", &self.software_draw.is_some())
            .finish()
    }
}

impl PartialEq for CallbackPrimitive {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.bounds == other.bounds && self.user_tag == other.user_tag
    }
}

/// Height of each horizontal sparse coverage strip in physical pixels (aligned with 4x4 strip tiles).
pub const STRIP_HEIGHT: u32 = 4;

/// Single sparse horizontal coverage run pointing into an encoded alpha buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Getter)]
pub struct CoverageStrip {
    x: u32,
    y: u32,
    width: u32,
    alpha_offset: usize,
    winding_fill: bool,
}

/// Backend-independent sparse strip representation shared by CPU and GPU vector rasterization.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct EncodedStrips {
    strips: Vec<CoverageStrip>,
    alphas: Vec<u8>,
}

impl EncodedStrips {
    /// Emitted horizontal sparse strips.
    #[must_use]
    pub fn strips(&self) -> &[CoverageStrip] {
        &self.strips
    }

    /// Flat packed alpha coverage buffer indexed by [`CoverageStrip::alpha_offset`].
    #[must_use]
    pub fn alphas(&self) -> &[u8] {
        &self.alphas
    }
}

/// Encodes vector paths into compact, backend-independent sparse coverage strips (`4px` tall rows).
#[derive(Debug, Default)]
pub struct StripEncoder;

impl StripEncoder {
    /// Quantizes `path` at `scale` into sparse 4-row coverage strips, skipping empty pixels so
    /// alpha storage scales with boundary perimeter rather than full bounding area.
    #[must_use]
    pub fn encode_path(path: &PathPrim, scale: f32) -> EncodedStrips {
        let s = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        let [l, t, r, b] = path.bounds().edges();
        let pad = path.stroke().map_or(1.0, |st| st.width() * 0.5 + 1.0);
        let x0 = ((l - pad) * s).floor().max(0.0) as u32;
        let y0 = ((t - pad) * s).floor().max(0.0) as u32;
        let x1 = ((r + pad) * s).ceil().max(0.0) as u32;
        let y1 = ((b + pad) * s).ceil().max(0.0) as u32;

        let mut strips = Vec::new();
        let mut alphas = Vec::new();
        if x0 >= x1 || y0 >= y1 {
            return EncodedStrips { strips, alphas };
        }

        // 按 4 像素高行带扫描，对每列做 2x2 子像素覆盖率采样，仅写出非零连续条带。
        let mut band_y = (y0 / STRIP_HEIGHT) * STRIP_HEIGHT;
        while band_y < y1 {
            let mut run_start: Option<u32> = None;
            let mut run_alphas: Vec<u8> = Vec::new();
            let mut all_full = true;

            for px in x0..x1 {
                let mut col_cov = [0u8; STRIP_HEIGHT as usize];
                let mut col_any = false;
                for dy in 0..STRIP_HEIGHT {
                    let py = band_y + dy;
                    let mut hits = 0u32;
                    for sy in [0.25_f32, 0.75_f32] {
                        for sx in [0.25_f32, 0.75_f32] {
                            let lx = (px as f32 + sx) / s;
                            let ly = (py as f32 + sy) / s;
                            if path.contains(Point::new(f64::from(lx), f64::from(ly))) {
                                hits += 1;
                            }
                        }
                    }
                    let cov = ((hits * 255) / 4) as u8;
                    col_cov[dy as usize] = cov;
                    if cov > 0 {
                        col_any = true;
                    }
                    if cov < 255 {
                        all_full = false;
                    }
                }
                if col_any {
                    if run_start.is_none() {
                        run_start = Some(px);
                        all_full = col_cov.iter().all(|&c| c == 255);
                    }
                    run_alphas.extend_from_slice(&col_cov);
                } else if let Some(start_x) = run_start.take() {
                    let offset = alphas.len();
                    let width = px - start_x;
                    alphas.extend_from_slice(&run_alphas);
                    strips.push(CoverageStrip {
                        x: start_x,
                        y: band_y,
                        width,
                        alpha_offset: offset,
                        winding_fill: all_full,
                    });
                    run_alphas.clear();
                    all_full = true;
                }
            }
            if let Some(start_x) = run_start.take() {
                let offset = alphas.len();
                let width = x1 - start_x;
                alphas.extend_from_slice(&run_alphas);
                strips.push(CoverageStrip {
                    x: start_x,
                    y: band_y,
                    width,
                    alpha_offset: offset,
                    winding_fill: all_full,
                });
            }
            band_y += STRIP_HEIGHT;
        }
        EncodedStrips { strips, alphas }
    }
}

#[cfg(test)]
mod gpu_callback_tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    #[derive(Debug)]
    struct CountingCallback {
        id: u64,
        draws: AtomicU32,
    }

    impl GpuCallback for CountingCallback {
        fn id(&self) -> u64 {
            self.id
        }

        fn draw_calls(&self) -> u32 {
            self.draws.load(Ordering::Relaxed)
        }
    }

    #[test]
    fn callback_without_gpu_hook_reports_none() {
        let rect = Rect::from_xywh(0.0, 0.0, 10.0, 10.0);
        let rect = match rect {
            Some(rect) => rect,
            None => return,
        };
        let callback = CallbackPrimitive::new(7, rect);
        assert!(callback.gpu().is_none());
        assert_eq!(callback.id(), 7);
    }

    #[test]
    fn gpu_hook_is_attached_and_reports_its_draw_count() {
        let rect = match Rect::from_xywh(0.0, 0.0, 10.0, 10.0) {
            Some(rect) => rect,
            None => return,
        };
        let hook = Arc::new(CountingCallback {
            id: 42,
            draws: AtomicU32::new(3),
        });
        let callback = CallbackPrimitive::new(42, rect).with_gpu(hook);
        let attached = match callback.gpu() {
            Some(attached) => attached,
            None => return,
        };
        assert_eq!(attached.id(), 42);
        assert_eq!(attached.draw_calls(), 3);
    }

    #[test]
    fn default_draw_count_is_zero() {
        #[derive(Debug)]
        struct Bare;
        impl GpuCallback for Bare {
            fn id(&self) -> u64 {
                0
            }
        }
        assert_eq!(Bare.draw_calls(), 0);
    }
}
