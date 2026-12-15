//! wgpu-hal 原生句柄导入校验与安全回退协议（见 §3.8.5.1）。
//!
//! 本模块留在 `#![forbid(unsafe_code)]` 的 `apex-render` 中，负责：
//! - 平台原生句柄种类与能力探测描述符（Vulkan DMA-BUF / Metal IOSurface / DX12 SharedHandle）；
//! - 三条硬约束的前置安全校验（只读 `TEXTURE_BINDING` usage、精确格式匹配、有限非零尺寸）；
//! - 导入失败时安全回退 CPU 上传路径，且每类错误只打一次告警日志（`log_once` 语义）。

use std::collections::HashSet;

/// 平台原生外部纹理句柄类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NativeHandleKind {
    /// Linux / Vulkan DMA-BUF（fd + DRM modifier）。
    VulkanDmaBuf,
    /// macOS / Metal IOSurface / CVPixelBuffer。
    MetalIoSurface,
    /// Windows / DX12 共享 NT 句柄。
    Dx12SharedHandle,
}

/// 原生纹理使用标志（与 §3.8.5.1 约束 1 对齐）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NativeTextureUsage {
    /// 只读采样（`TEXTURE_BINDING`）。
    pub texture_binding: bool,
    /// 渲染附件写入（v1 禁止导入，需跨生产者 fence/keyed-mutex）。
    pub render_attachment: bool,
}

impl NativeTextureUsage {
    /// v1 唯一允许导入的只读采样 usage。
    pub const SAMPLE_ONLY: Self = Self {
        texture_binding: true,
        render_attachment: false,
    };
}

/// 原生纹理格式标识符（要求与 hal descriptor 精确一一匹配）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NativeTextureFormat {
    /// 8-bit BGRA sRGB（Windows/macOS 常见）。
    Bgra8UnormSrgb,
    /// 8-bit RGBA sRGB。
    Rgba8UnormSrgb,
    /// 16-bit 线性浮点 RGBA（scRGB / HDR）。
    Rgba16Float,
}

/// HAL 导入能力探测结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HalImportCapability {
    /// 目标句柄类型。
    pub kind: NativeHandleKind,
    /// wgpu 实例/设备是否已启用所需外部内存扩展。
    pub extension_enabled: bool,
    /// 是否与 UI 渲染处于同一设备队列（v1 同队列硬契约）。
    pub same_queue: bool,
}

/// 待校验的原生句柄导入描述符。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HalImportDescriptor {
    /// 句柄种类。
    pub kind: NativeHandleKind,
    /// 物理像素尺寸 `(width, height)`。
    pub size_px: (u32, u32),
    /// 生产者声明格式。
    pub producer_format: NativeTextureFormat,
    /// 目标 hal 描述符格式（必须与生产者格式完全一致）。
    pub target_format: NativeTextureFormat,
    /// 资源 usage（v1 仅允许只读采样）。
    pub usage: NativeTextureUsage,
}

/// HAL 导入拒绝原因（触发自动回退 CPU 上传）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HalImportRejectReason {
    /// 平台所需扩展未启用（例如 Vulkan `VK_EXT_external_memory_dma_buf`）。
    ExtensionMissing,
    /// 跨队列导入在 v1 禁止。
    CrossQueueUnsupported,
    /// 尺寸非法（0 或超限）。
    InvalidExtent,
    /// usage 不符合只读采样契约。
    DisallowedUsage,
    /// 格式不精确匹配。
    FormatMismatch,
}

/// HAL 导入决策结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HalImportPlan {
    /// 通过全部安全约束，允许进入隔离的平台 HAL 导入路径。
    AllowNativeImport,
    /// 校验未通过或能力缺失，降级到 CPU 对齐上传路径（见 [`crate::external::pack_rows_aligned`]）。
    FallbackCpuUpload(HalImportRejectReason),
}

/// HAL 导入校验器与 `log_once` 告警去重器。
#[derive(Debug, Default)]
pub struct HalImportValidator {
    logged_rejections: HashSet<(NativeHandleKind, HalImportRejectReason)>,
}

impl HalImportValidator {
    /// 校验原生导入描述符；任一硬约束失败均返回 `FallbackCpuUpload` 且同类失败只记录一次日志。
    pub fn validate(
        &mut self,
        cap: HalImportCapability,
        desc: HalImportDescriptor,
    ) -> HalImportPlan {
        let reason = if !cap.extension_enabled {
            Some(HalImportRejectReason::ExtensionMissing)
        } else if !cap.same_queue {
            Some(HalImportRejectReason::CrossQueueUnsupported)
        } else if desc.size_px.0 == 0
            || desc.size_px.1 == 0
            || desc.size_px.0 > 16_384
            || desc.size_px.1 > 16_384
        {
            Some(HalImportRejectReason::InvalidExtent)
        } else if !desc.usage.texture_binding || desc.usage.render_attachment {
            Some(HalImportRejectReason::DisallowedUsage)
        } else if desc.producer_format != desc.target_format {
            Some(HalImportRejectReason::FormatMismatch)
        } else {
            None
        };

        match reason {
            None => HalImportPlan::AllowNativeImport,
            Some(r) => {
                if self.logged_rejections.insert((desc.kind, r)) {
                    #[cfg(feature = "logging")]
                    apex_log::warn!(
                        target: "apex.render",
                        kind = ?desc.kind,
                        reason = ?r,
                        "native HAL texture import rejected; falling back to CPU upload"
                    );
                }
                HalImportPlan::FallbackCpuUpload(r)
            }
        }
    }

    /// 返回去重后已记录的不同拒绝类别数。
    #[must_use]
    pub fn logged_rejection_count(&self) -> usize {
        self.logged_rejections.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_desc() -> HalImportDescriptor {
        HalImportDescriptor {
            kind: NativeHandleKind::Dx12SharedHandle,
            size_px: (1920, 1080),
            producer_format: NativeTextureFormat::Bgra8UnormSrgb,
            target_format: NativeTextureFormat::Bgra8UnormSrgb,
            usage: NativeTextureUsage::SAMPLE_ONLY,
        }
    }

    #[test]
    fn validates_all_three_hard_constraints_and_logs_fallback_once() {
        let mut validator = HalImportValidator::default();
        let cap_ok = HalImportCapability {
            kind: NativeHandleKind::Dx12SharedHandle,
            extension_enabled: true,
            same_queue: true,
        };
        assert_eq!(
            validator.validate(cap_ok, valid_desc()),
            HalImportPlan::AllowNativeImport
        );

        // 约束 1：不允许导入为 RENDER_ATTACHMENT。
        let mut bad_usage = valid_desc();
        bad_usage.usage.render_attachment = true;
        assert_eq!(
            validator.validate(cap_ok, bad_usage),
            HalImportPlan::FallbackCpuUpload(HalImportRejectReason::DisallowedUsage)
        );
        // 同类重复失败只记一次日志。
        assert_eq!(
            validator.validate(cap_ok, bad_usage),
            HalImportPlan::FallbackCpuUpload(HalImportRejectReason::DisallowedUsage)
        );
        assert_eq!(validator.logged_rejection_count(), 1);

        // 约束 2：格式必须精确匹配。
        let mut bad_fmt = valid_desc();
        bad_fmt.target_format = NativeTextureFormat::Rgba8UnormSrgb;
        assert_eq!(
            validator.validate(cap_ok, bad_fmt),
            HalImportPlan::FallbackCpuUpload(HalImportRejectReason::FormatMismatch)
        );

        // 约束 3：扩展缺失回退 CPU 上传。
        let cap_missing = HalImportCapability {
            extension_enabled: false,
            ..cap_ok
        };
        assert_eq!(
            validator.validate(cap_missing, valid_desc()),
            HalImportPlan::FallbackCpuUpload(HalImportRejectReason::ExtensionMissing)
        );
        assert_eq!(validator.logged_rejection_count(), 3);
    }
}
