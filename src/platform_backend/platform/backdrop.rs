//! 窗口背景四字段意图模型（#95，对齐 Fluent-Qt `requestedEffect`/`effectiveEffect`/`backend`/`fidelity`）。
//!
//! 明确区分「应用请求的材质意图」与「当前操作系统/合成器实际可呈现的效果与保真度」：
//! - 组件与截图门禁只消费 `effective()` 与 `fidelity()`；
//! - 当系统开启「减少透明度」或合成器不可用时，诚实降级为 `Solid` 或 `Emulated` 自绘并保留原 `requested()` 供恢复。

/// 应用请求的窗口背景材质意图。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BackdropRequest {
    /// 纯色不透明背景。
    #[default]
    Solid,
    /// Windows 11 Mica 桌面壁纸采样材质。
    Mica,
    /// Windows Acrylic / 亚克力模糊材质。
    Acrylic,
    /// macOS `NSVisualEffectView` Vibrancy 毛玻璃。
    Vibrancy,
    /// macOS 26+ Liquid Glass / 高保真玻璃材质。
    Glass,
}

/// 实际承载该背景材质的底层后端。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BackdropBackend {
    /// 纯色填充（无材质）。
    Solid,
    /// 框架 CPU/GPU 自绘近似材质回退。
    PaintedMaterial,
    /// Windows DWM `DWMWA_SYSTEMBACKDROP_TYPE`。
    DwmSystemBackdrop,
    /// macOS AppKit `NSVisualEffectView` / `NSGlassEffectView`。
    MacVibrancy,
    /// Linux Wayland / KWin 合成器模糊扩展。
    LinuxCompositor,
}

/// 背景材质呈现保真度四档分级。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BackdropFidelity {
    /// 退化为纯色不透明表面。
    Solid,
    /// 由框架自绘近似模拟（非系统原生合成）。
    Emulated,
    /// 由桌面合成器模糊合成（如 Linux Wayland）。
    Composited,
    /// 操作系统原生窗口材质（DWM Mica/Acrylic 或 macOS Vibrancy/Glass）。
    Native,
}

/// 解析后的四字段窗口背景意图快照（Fluent-Qt 对标）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BackdropResolved {
    requested: BackdropRequest,
    effective: BackdropRequest,
    backend: BackdropBackend,
    fidelity: BackdropFidelity,
}

impl BackdropResolved {
    /// 构造解析结果。
    #[must_use]
    pub const fn new(
        requested: BackdropRequest,
        effective: BackdropRequest,
        backend: BackdropBackend,
        fidelity: BackdropFidelity,
    ) -> Self {
        Self {
            requested,
            effective,
            backend,
            fidelity,
        }
    }

    /// 应用请求的原始背景意图。
    #[must_use]
    pub const fn requested(&self) -> BackdropRequest {
        self.requested
    }

    /// 实际生效的背景效果（组件与截图应当读取此字段）。
    #[must_use]
    pub const fn effective(&self) -> BackdropRequest {
        self.effective
    }

    /// 实际承载后端。
    #[must_use]
    pub const fn backend(&self) -> BackdropBackend {
        self.backend
    }

    /// 呈现保真度等级。
    #[must_use]
    pub const fn fidelity(&self) -> BackdropFidelity {
        self.fidelity
    }
}

/// 按目标平台、系统「减少透明度」偏好及原生合成器可用性解析最终四字段背景契约。
#[must_use]
pub const fn resolve_backdrop_for_platform(
    requested: BackdropRequest,
    reduced_transparency: bool,
    native_compositor_available: bool,
) -> BackdropResolved {
    if matches!(requested, BackdropRequest::Solid) || reduced_transparency {
        return BackdropResolved::new(
            requested,
            BackdropRequest::Solid,
            BackdropBackend::Solid,
            BackdropFidelity::Solid,
        );
    }
    if !native_compositor_available {
        return BackdropResolved::new(
            requested,
            requested,
            BackdropBackend::PaintedMaterial,
            BackdropFidelity::Emulated,
        );
    }
    #[cfg(target_os = "windows")]
    {
        match requested {
            BackdropRequest::Mica | BackdropRequest::Acrylic => BackdropResolved::new(
                requested,
                requested,
                BackdropBackend::DwmSystemBackdrop,
                BackdropFidelity::Native,
            ),
            BackdropRequest::Vibrancy | BackdropRequest::Glass => BackdropResolved::new(
                requested,
                requested,
                BackdropBackend::PaintedMaterial,
                BackdropFidelity::Emulated,
            ),
            BackdropRequest::Solid => BackdropResolved::new(
                requested,
                BackdropRequest::Solid,
                BackdropBackend::Solid,
                BackdropFidelity::Solid,
            ),
        }
    }
    #[cfg(target_os = "macos")]
    {
        match requested {
            BackdropRequest::Vibrancy | BackdropRequest::Glass => BackdropResolved::new(
                requested,
                requested,
                BackdropBackend::MacVibrancy,
                BackdropFidelity::Native,
            ),
            BackdropRequest::Mica | BackdropRequest::Acrylic => BackdropResolved::new(
                requested,
                requested,
                BackdropBackend::PaintedMaterial,
                BackdropFidelity::Emulated,
            ),
            BackdropRequest::Solid => BackdropResolved::new(
                requested,
                BackdropRequest::Solid,
                BackdropBackend::Solid,
                BackdropFidelity::Solid,
            ),
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        BackdropResolved::new(
            requested,
            requested,
            BackdropBackend::LinuxCompositor,
            BackdropFidelity::Composited,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backdrop_model_respects_reduced_transparency_and_compositor_fallback() {
        let reduced = resolve_backdrop_for_platform(BackdropRequest::Mica, true, true);
        assert_eq!(reduced.requested(), BackdropRequest::Mica);
        assert_eq!(reduced.effective(), BackdropRequest::Solid);
        assert_eq!(reduced.fidelity(), BackdropFidelity::Solid);

        let emulated = resolve_backdrop_for_platform(BackdropRequest::Acrylic, false, false);
        assert_eq!(emulated.requested(), BackdropRequest::Acrylic);
        assert_eq!(emulated.effective(), BackdropRequest::Acrylic);
        assert_eq!(emulated.backend(), BackdropBackend::PaintedMaterial);
        assert_eq!(emulated.fidelity(), BackdropFidelity::Emulated);
    }
}
