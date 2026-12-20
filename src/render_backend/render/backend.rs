//! 可插拔 GPU 后端抽象（对应 Floem 的 `vger` / `vello` / `skia` 模型，见 §3.2.1）。
//!
//! Apex 默认以自研 SDF/路径管线（[`GpuBackendKind::Sdf`]）作为主 GPU 后端，
//! 不引入额外重依赖；通过本模块固定「默认 + 可选 + 回退」契约，后续接入 Vello/Skia
//! 只需实现 [`GpuRasterBackend`]，无需改动上层场景或运行时代码。

#[cfg(feature = "gpu")]
use apex_base::core::{Color, PhysicalSize};
#[cfg(feature = "gpu")]
use apex_base::scene::{DamageTracker, PaintItem};

#[cfg(feature = "gpu")]
use crate::render::surface::{GpuDraw, GpuError, GpuSurface};

/// GPU 矢量光栅后端类型。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GpuBackendKind {
    /// Apex 自研实例化 SDF + `path.wgsl` 路径管线（默认）。
    #[default]
    Sdf,
    /// 可选 Vello 后端（需额外 feature 启用，默认不编译）。
    Vello,
    /// 可选 Skia 后端（需额外 feature 与安全/许可审计，默认不编译）。
    Skia,
}

impl GpuBackendKind {
    /// 后端名称（用于日志、诊断与基准报告）。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Sdf => "sdf",
            Self::Vello => "vello",
            Self::Skia => "skia",
        }
    }

    /// 该后端是否在当前构建中已启用。
    #[must_use]
    pub const fn is_compiled(self) -> bool {
        match self {
            Self::Sdf => cfg!(feature = "gpu"),
            Self::Vello | Self::Skia => false,
        }
    }
}

/// GPU 后端能力声明（供决策层与图层隔离策略查询）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpuBackendCapabilities {
    kind: GpuBackendKind,
    supports_paths: bool,
    supports_hdr_intermediate: bool,
    supports_external_texture: bool,
    supports_kawase_blur: bool,
}

impl GpuBackendCapabilities {
    /// Apex 默认 SDF/路径后端能力档案。
    pub const SDF: Self = Self {
        kind: GpuBackendKind::Sdf,
        supports_paths: true,
        supports_hdr_intermediate: true,
        supports_external_texture: true,
        supports_kawase_blur: true,
    };

    /// 后端种类。
    #[must_use]
    pub const fn kind(&self) -> GpuBackendKind {
        self.kind
    }

    /// 是否支持任意闭合矢量路径绘制。
    #[must_use]
    pub const fn supports_paths(&self) -> bool {
        self.supports_paths
    }

    /// 是否支持 HDR 线性中间目标。
    #[must_use]
    pub const fn supports_hdr_intermediate(&self) -> bool {
        self.supports_hdr_intermediate
    }

    /// 是否支持外部纹理导入。
    #[must_use]
    pub const fn supports_external_texture(&self) -> bool {
        self.supports_external_texture
    }

    /// 是否支持大半径 Kawase 降采样模糊链。
    #[must_use]
    pub const fn supports_kawase_blur(&self) -> bool {
        self.supports_kawase_blur
    }
}

/// 可插拔 GPU 光栅后端契约。
///
/// 仅在 `gpu` feature 开启时定义绘制方法，确保无 GPU 构建不拉入 `wgpu` 依赖。
#[cfg(feature = "gpu")]
pub trait GpuRasterBackend: Send {
    /// 返回当前后端类型标识。
    fn kind(&self) -> GpuBackendKind;

    /// 返回当前后端支持的特性矩阵。
    fn capabilities(&self) -> GpuBackendCapabilities;

    /// 按画师序和可选损伤区提交一帧绘制。
    ///
    /// # Errors
    /// 当 GPU 表面丢失、尺寸非法或渲染管线出错时返回 [`GpuError`]。
    fn draw(
        &mut self,
        size: PhysicalSize,
        clear: Color,
        scale: f32,
        items: &[PaintItem],
        damage: Option<&DamageTracker>,
    ) -> Result<GpuDraw, GpuError>;
}

#[cfg(feature = "gpu")]
impl GpuRasterBackend for GpuSurface {
    fn kind(&self) -> GpuBackendKind {
        GpuBackendKind::Sdf
    }

    fn capabilities(&self) -> GpuBackendCapabilities {
        GpuBackendCapabilities::SDF
    }

    fn draw(
        &mut self,
        size: PhysicalSize,
        clear: Color,
        scale: f32,
        items: &[PaintItem],
        damage: Option<&DamageTracker>,
    ) -> Result<GpuDraw, GpuError> {
        self.draw_with_damage(size, clear, scale, items, damage, || {})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_backend_is_sdf_with_full_capabilities() {
        assert_eq!(GpuBackendKind::default(), GpuBackendKind::Sdf);
        assert_eq!(GpuBackendKind::Sdf.as_str(), "sdf");
        assert_eq!(GpuBackendKind::Vello.as_str(), "vello");
        assert_eq!(GpuBackendKind::Skia.as_str(), "skia");
        const {
            assert!(GpuBackendCapabilities::SDF.supports_paths);
            assert!(GpuBackendCapabilities::SDF.supports_hdr_intermediate);
            assert!(GpuBackendCapabilities::SDF.supports_external_texture);
            assert!(GpuBackendCapabilities::SDF.supports_kawase_blur);
        }
        assert!(!GpuBackendKind::Vello.is_compiled());
        assert!(!GpuBackendKind::Skia.is_compiled());
    }
}
