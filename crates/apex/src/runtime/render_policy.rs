//! 渲染后端决策模型（见 `docs/apex-optimization-requirements.md` §3.1–§3.5，已冻结决策 A3）。
//!
//! 决策函数全部设计为无副作用纯函数，便于单测、基准与确定性排错：
//! - `Auto` + `Form`/`Tool` → 默认 CPU（不初始化 GPU，启动快、低内存）；
//! - `Auto` + `Media`/`Unknown` → 默认 GPU；GPU 不可用返回 `Unavailable`（不静默回退 CPU）；
//! - `GpuPreferred` → GPU 可用则 GPU，创建/恢复失败自动回退 CPU（Floem 语义）；
//! - `GpuRequired` → 强制 GPU，不可用即报错，绝不静默降级。

/// 应用声明的渲染策略。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RenderPolicy {
    /// 按窗口画像决策：`Form`/`Tool` → CPU，`Media`/`Unknown` → GPU（不可用报错）。
    #[default]
    Auto,
    /// 强制 CPU（远程桌面/VDI/CI/无头/低占用），不探测也不初始化 GPU。
    CpuOnly,
    /// GPU 优先：GPU 可用则走 GPU，创建或设备丢失恢复失败时自动回退 CPU（Floem 式）。
    GpuPreferred,
    /// 强制 GPU：不可用或恢复失败直接返回错误，绝不静默降级。
    GpuRequired,
}

/// 窗口画像：描述窗口主要内容形态，供 [`RenderPolicy::Auto`] 选型。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WindowProfile {
    /// 表单、设置页、文本阅读等轻量界面。
    Form,
    /// 列表、表格、诊断工具等稀疏更新界面。
    Tool,
    /// 动画、视频、大面积模糊、图表、自绘等富渲染界面。
    Media,
    /// 未显式声明画像的通用窗口（已确认决策 A3：`Auto` 下默认 GPU 且不回退 CPU）。
    #[default]
    Unknown,
}

/// 目标平台原生 GPU 图形 API。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GpuBackend {
    /// Windows DirectX 12。
    Dx12,
    /// macOS Metal。
    Metal,
    /// Linux / 跨平台 Vulkan。
    Vulkan,
}

impl GpuBackend {
    /// 返回当前编译目标平台的默认 GPU 后端。
    #[must_use]
    pub const fn platform_default() -> Self {
        #[cfg(target_os = "windows")]
        {
            Self::Dx12
        }
        #[cfg(target_os = "macos")]
        {
            Self::Metal
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            Self::Vulkan
        }
    }

    /// 后端短名（用于环境变量与结构化日志）。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dx12 => "dx12",
            Self::Metal => "metal",
            Self::Vulkan => "vulkan",
        }
    }
}

/// GPU 可用性探测结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpuProbe {
    available: bool,
    backend: GpuBackend,
}

impl GpuProbe {
    /// 是否探测到可用的 GPU 适配器与渲染表面支持。
    #[must_use]
    pub const fn is_available(&self) -> bool {
        self.available
    }

    /// 探测到的目标后端。
    #[must_use]
    pub const fn backend(&self) -> GpuBackend {
        self.backend
    }
    /// 构造「GPU 可用」探测结果。
    #[must_use]
    pub const fn available(backend: GpuBackend) -> Self {
        Self {
            available: true,
            backend,
        }
    }

    /// 构造「GPU 不可用」探测结果。
    #[must_use]
    pub const fn unavailable(backend: GpuBackend) -> Self {
        Self {
            available: false,
            backend,
        }
    }

    /// 按当前编译期是否启用 `gpu` feature 生成默认探测结果。
    ///
    /// 注意：真正的适配器可用性仍由 `GpuSurface::new` 在创建设备时确认；
    /// 当 `gpu` feature 关闭时，本函数直接返回不可用，避免尝试 GPU 路径。
    #[must_use]
    pub const fn compiled_default(preferred_backend: Option<GpuBackend>) -> Self {
        let backend = match preferred_backend {
            Some(b) => b,
            None => GpuBackend::platform_default(),
        };
        Self {
            available: cfg!(feature = "gpu"),
            backend,
        }
    }
}

/// 渲染后端最终选型结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendChoice {
    /// 启用指定原生 GPU 后端。
    Gpu(GpuBackend),
    /// 启用确定性 CPU 软件光栅后端。
    Software,
    /// 要求 GPU 但当前不可用，且策略禁止回退 CPU。
    Unavailable,
}

/// 后端决策原因（用于诊断日志、指标与回归测试断言）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecisionReason {
    /// 显式 `CpuOnly` 策略。
    PolicyCpu,
    /// 显式 `GpuPreferred` 或 `GpuRequired` 策略命中 GPU。
    PolicyGpu,
    /// `Auto` 策略下 `Form`/`Tool` 画像走 CPU。
    ProfileFormTool,
    /// `Auto` 策略下 `Media` 画像走 GPU。
    ProfileMedia,
    /// `Auto` 策略下 `Unknown` 画像按决策 A3 默认走 GPU。
    ProfileUnknownGpu,
    /// GPU 不可用（导致 `Unavailable` 或 `GpuPreferred` 降级软件）。
    GpuUnavailable,
    /// GPU 运行中发生设备丢失且重建失败。
    DeviceLost,
}

/// 渲染后端决策结论（选型 + 原因）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackendDecision {
    choice: BackendChoice,
    reason: DecisionReason,
}

impl BackendDecision {
    /// 最终选择的渲染路径。
    #[must_use]
    pub const fn choice(self) -> BackendChoice {
        self.choice
    }

    /// 做出该选择的原因。
    #[must_use]
    pub const fn reason(self) -> DecisionReason {
        self.reason
    }
    /// 是否决定走软件渲染。
    #[must_use]
    pub const fn is_software(self) -> bool {
        matches!(self.choice, BackendChoice::Software)
    }

    /// 是否决定走 GPU 渲染。
    #[must_use]
    pub const fn is_gpu(self) -> bool {
        matches!(self.choice, BackendChoice::Gpu(_))
    }

    /// 在给定策略与画像下是否需要探测 GPU。
    ///
    /// `CpuOnly` 与 `Auto + (Form | Tool)` 完全跳过 GPU 探测，保证 0 GPU 初始化开销。
    #[must_use]
    pub const fn should_probe_gpu(policy: RenderPolicy, profile: WindowProfile) -> bool {
        match policy {
            RenderPolicy::CpuOnly => false,
            RenderPolicy::GpuPreferred | RenderPolicy::GpuRequired => true,
            RenderPolicy::Auto => !matches!(profile, WindowProfile::Form | WindowProfile::Tool),
        }
    }
}

/// 渲染后端核心决策纯函数（不创建任何 GPU 设备）。
///
/// 严格执行已冻结决策 A3：`Auto` 下的 `Unknown` 默认 GPU 且**不回退 CPU**；
/// 需要软件兜底的应用应显式选用 [`RenderPolicy::GpuPreferred`]，或将窗口画像设为
/// [`WindowProfile::Form`] / [`WindowProfile::Tool`]。
#[must_use]
pub const fn decide(
    policy: RenderPolicy,
    profile: WindowProfile,
    gpu: &GpuProbe,
) -> BackendDecision {
    use BackendChoice::{Gpu, Software, Unavailable};
    use DecisionReason as R;

    match policy {
        RenderPolicy::CpuOnly => BackendDecision {
            choice: Software,
            reason: R::PolicyCpu,
        },
        RenderPolicy::GpuRequired => {
            if gpu.available {
                BackendDecision {
                    choice: Gpu(gpu.backend),
                    reason: R::PolicyGpu,
                }
            } else {
                BackendDecision {
                    choice: Unavailable,
                    reason: R::GpuUnavailable,
                }
            }
        }
        RenderPolicy::GpuPreferred => {
            if gpu.available {
                BackendDecision {
                    choice: Gpu(gpu.backend),
                    reason: R::PolicyGpu,
                }
            } else {
                BackendDecision {
                    choice: Software,
                    reason: R::GpuUnavailable,
                }
            }
        }
        RenderPolicy::Auto => match profile {
            WindowProfile::Form | WindowProfile::Tool => BackendDecision {
                choice: Software,
                reason: R::ProfileFormTool,
            },
            WindowProfile::Media => {
                if gpu.available {
                    BackendDecision {
                        choice: Gpu(gpu.backend),
                        reason: R::ProfileMedia,
                    }
                } else {
                    BackendDecision {
                        choice: Unavailable,
                        reason: R::GpuUnavailable,
                    }
                }
            }
            WindowProfile::Unknown => {
                if gpu.available {
                    BackendDecision {
                        choice: Gpu(gpu.backend),
                        reason: R::ProfileUnknownGpu,
                    }
                } else {
                    BackendDecision {
                        choice: Unavailable,
                        reason: R::GpuUnavailable,
                    }
                }
            }
        },
    }
}

/// GPU 设备丢失后的恢复决策（见 §3.4 回退规则表）。
///
/// - 恢复成功：继续使用原 GPU 后端；
/// - 恢复失败且策略为 [`RenderPolicy::GpuPreferred`]：回退至软件后端（保留 Scene 与组件状态）；
/// - 恢复失败且策略为 [`RenderPolicy::Auto`] 或 [`RenderPolicy::GpuRequired`]：返回 `Unavailable`，
///   由上层向用户暴露明确错误而不静默降级。
#[must_use]
pub const fn decide_device_lost(
    policy: RenderPolicy,
    recovery_succeeded: bool,
    backend: GpuBackend,
) -> BackendDecision {
    if recovery_succeeded {
        return BackendDecision {
            choice: BackendChoice::Gpu(backend),
            reason: DecisionReason::PolicyGpu,
        };
    }
    match policy {
        RenderPolicy::CpuOnly | RenderPolicy::GpuPreferred => BackendDecision {
            choice: BackendChoice::Software,
            reason: DecisionReason::DeviceLost,
        },
        RenderPolicy::Auto | RenderPolicy::GpuRequired => BackendDecision {
            choice: BackendChoice::Unavailable,
            reason: DecisionReason::DeviceLost,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exhaustive_4x4x2_decision_matrix_matches_spec_a3() {
        let policies = [
            RenderPolicy::Auto,
            RenderPolicy::CpuOnly,
            RenderPolicy::GpuPreferred,
            RenderPolicy::GpuRequired,
        ];
        let profiles = [
            WindowProfile::Form,
            WindowProfile::Tool,
            WindowProfile::Media,
            WindowProfile::Unknown,
        ];
        let gpu_on = GpuProbe::available(GpuBackend::Vulkan);
        let gpu_off = GpuProbe::unavailable(GpuBackend::Vulkan);

        for policy in policies {
            for profile in profiles {
                let d_on = decide(policy, profile, &gpu_on);
                let d_off = decide(policy, profile, &gpu_off);

                match (policy, profile) {
                    (RenderPolicy::CpuOnly, _) => {
                        assert_eq!(d_on.choice, BackendChoice::Software);
                        assert_eq!(d_on.reason, DecisionReason::PolicyCpu);
                        assert_eq!(d_off.choice, BackendChoice::Software);
                        assert!(!BackendDecision::should_probe_gpu(policy, profile));
                    }
                    (RenderPolicy::GpuRequired, _) => {
                        assert_eq!(d_on.choice, BackendChoice::Gpu(GpuBackend::Vulkan));
                        assert_eq!(d_off.choice, BackendChoice::Unavailable);
                        assert_eq!(d_off.reason, DecisionReason::GpuUnavailable);
                        assert!(BackendDecision::should_probe_gpu(policy, profile));
                    }
                    (RenderPolicy::GpuPreferred, _) => {
                        assert_eq!(d_on.choice, BackendChoice::Gpu(GpuBackend::Vulkan));
                        assert_eq!(d_off.choice, BackendChoice::Software);
                        assert_eq!(d_off.reason, DecisionReason::GpuUnavailable);
                        assert!(BackendDecision::should_probe_gpu(policy, profile));
                    }
                    (RenderPolicy::Auto, WindowProfile::Form | WindowProfile::Tool) => {
                        assert_eq!(d_on.choice, BackendChoice::Software);
                        assert_eq!(d_on.reason, DecisionReason::ProfileFormTool);
                        assert_eq!(d_off.choice, BackendChoice::Software);
                        assert!(!BackendDecision::should_probe_gpu(policy, profile));
                    }
                    (RenderPolicy::Auto, WindowProfile::Media) => {
                        assert_eq!(d_on.choice, BackendChoice::Gpu(GpuBackend::Vulkan));
                        assert_eq!(d_on.reason, DecisionReason::ProfileMedia);
                        assert_eq!(d_off.choice, BackendChoice::Unavailable);
                        assert_eq!(d_off.reason, DecisionReason::GpuUnavailable);
                        assert!(BackendDecision::should_probe_gpu(policy, profile));
                    }
                    (RenderPolicy::Auto, WindowProfile::Unknown) => {
                        assert_eq!(d_on.choice, BackendChoice::Gpu(GpuBackend::Vulkan));
                        assert_eq!(d_on.reason, DecisionReason::ProfileUnknownGpu);
                        assert_eq!(d_off.choice, BackendChoice::Unavailable);
                        assert_eq!(d_off.reason, DecisionReason::GpuUnavailable);
                        assert!(BackendDecision::should_probe_gpu(policy, profile));
                    }
                }
            }
        }
    }

    #[test]
    fn device_lost_recovery_respects_policy_fallback_contract() {
        // 恢复成功统一继续 GPU。
        for policy in [
            RenderPolicy::Auto,
            RenderPolicy::GpuPreferred,
            RenderPolicy::GpuRequired,
        ] {
            let ok = decide_device_lost(policy, true, GpuBackend::Dx12);
            assert_eq!(ok.choice, BackendChoice::Gpu(GpuBackend::Dx12));
        }

        // 恢复失败：GpuPreferred 切软件；Auto / GpuRequired 明确报错不静默降级。
        let pref_fail = decide_device_lost(RenderPolicy::GpuPreferred, false, GpuBackend::Dx12);
        assert_eq!(pref_fail.choice, BackendChoice::Software);
        assert_eq!(pref_fail.reason, DecisionReason::DeviceLost);

        let auto_fail = decide_device_lost(RenderPolicy::Auto, false, GpuBackend::Dx12);
        assert_eq!(auto_fail.choice, BackendChoice::Unavailable);
        assert_eq!(auto_fail.reason, DecisionReason::DeviceLost);

        let req_fail = decide_device_lost(RenderPolicy::GpuRequired, false, GpuBackend::Dx12);
        assert_eq!(req_fail.choice, BackendChoice::Unavailable);
        assert_eq!(req_fail.reason, DecisionReason::DeviceLost);
    }
}
