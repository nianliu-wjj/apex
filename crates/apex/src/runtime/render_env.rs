//! 渲染策略环境变量覆盖（见 `docs/apex-optimization-requirements.md` §3.4）。
//!
//! 支持三个只读环境变量：
//! - `APEX_RENDER`：`cpu` | `gpu`（映射 `GpuPreferred`）| `gpu-required` | `auto`
//! - `APEX_GPU_BACKEND`：`dx12` | `metal` | `vulkan`
//! - `APEX_GPU_POWER`：`high`（偏好高性能独立 GPU）

use crate::runtime::render_policy::{
    BackendDecision, GpuBackend, GpuProbe, RenderPolicy, WindowProfile, decide,
};

/// 环境变量解析后的渲染覆盖项。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RenderOverrides {
    policy: Option<RenderPolicy>,
    backend: Option<GpuBackend>,
    power_high: bool,
}

impl RenderOverrides {
    /// 显式构造渲染覆盖项。
    #[must_use]
    pub const fn new(
        policy: Option<RenderPolicy>,
        backend: Option<GpuBackend>,
        power_high: bool,
    ) -> Self {
        Self {
            policy,
            backend,
            power_high,
        }
    }

    /// 覆盖应用声明的 [`RenderPolicy`]。
    #[must_use]
    pub const fn policy(&self) -> Option<RenderPolicy> {
        self.policy
    }

    /// 覆盖首选原生 GPU API。
    #[must_use]
    pub const fn backend(&self) -> Option<GpuBackend> {
        self.backend
    }

    /// 是否偏好高性能 GPU 电源档位。
    #[must_use]
    pub const fn power_high(&self) -> bool {
        self.power_high
    }
    /// 从当前进程环境变量解析渲染覆盖项。
    #[must_use]
    pub fn from_env() -> Self {
        let render = std::env::var("APEX_RENDER").ok();
        let backend = std::env::var("APEX_GPU_BACKEND").ok();
        let power = std::env::var("APEX_GPU_POWER").ok();
        Self::parse(render.as_deref(), backend.as_deref(), power.as_deref())
    }

    /// 纯函数解析版本（便于并行单测，不修改全局进程环境）。
    #[must_use]
    pub fn parse(
        apex_render: Option<&str>,
        apex_gpu_backend: Option<&str>,
        apex_gpu_power: Option<&str>,
    ) -> Self {
        let policy = apex_render.and_then(|raw| match raw.trim().to_ascii_lowercase().as_str() {
            "cpu" => Some(RenderPolicy::CpuOnly),
            "gpu" => Some(RenderPolicy::GpuPreferred),
            "gpu-required" => Some(RenderPolicy::GpuRequired),
            "auto" => Some(RenderPolicy::Auto),
            _ => None,
        });
        let backend =
            apex_gpu_backend.and_then(|raw| match raw.trim().to_ascii_lowercase().as_str() {
                "dx12" => Some(GpuBackend::Dx12),
                "metal" => Some(GpuBackend::Metal),
                "vulkan" => Some(GpuBackend::Vulkan),
                _ => None,
            });
        let power_high = apex_gpu_power.is_some_and(|raw| raw.trim().eq_ignore_ascii_case("high"));
        Self {
            policy,
            backend,
            power_high,
        }
    }

    /// 合并环境变量覆盖与基础策略，产出最终 [`BackendDecision`]。
    #[must_use]
    pub fn resolve(
        self,
        base_policy: RenderPolicy,
        profile: WindowProfile,
        probe: GpuProbe,
    ) -> BackendDecision {
        let effective_policy = self.policy.unwrap_or(base_policy);
        let effective_probe = if probe.is_available() {
            GpuProbe::available(self.backend.unwrap_or(probe.backend()))
        } else {
            GpuProbe::unavailable(self.backend.unwrap_or(probe.backend()))
        };
        decide(effective_policy, profile, &effective_probe)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::render_policy::{BackendChoice, DecisionReason};

    #[test]
    fn env_parsing_maps_all_documented_values() {
        let cpu = RenderOverrides::parse(Some("cpu"), Some("vulkan"), Some("high"));
        assert_eq!(cpu.policy, Some(RenderPolicy::CpuOnly));
        assert_eq!(cpu.backend, Some(GpuBackend::Vulkan));
        assert!(cpu.power_high);

        let gpu = RenderOverrides::parse(Some("gpu"), Some("dx12"), None);
        assert_eq!(gpu.policy, Some(RenderPolicy::GpuPreferred));
        assert_eq!(gpu.backend, Some(GpuBackend::Dx12));
        assert!(!gpu.power_high);

        let req = RenderOverrides::parse(Some("gpu-required"), Some("metal"), Some("low"));
        assert_eq!(req.policy, Some(RenderPolicy::GpuRequired));
        assert_eq!(req.backend, Some(GpuBackend::Metal));
        assert!(!req.power_high);

        let auto = RenderOverrides::parse(Some("auto"), Some("invalid"), None);
        assert_eq!(auto.policy, Some(RenderPolicy::Auto));
        assert_eq!(auto.backend, None);
    }

    #[test]
    fn env_gpu_override_falls_back_to_software_when_gpu_unavailable() {
        let overrides = RenderOverrides::parse(Some("gpu"), None, None);
        let decision = overrides.resolve(
            RenderPolicy::Auto,
            WindowProfile::Unknown,
            GpuProbe::unavailable(GpuBackend::Dx12),
        );
        assert_eq!(decision.choice(), BackendChoice::Software);
        assert_eq!(decision.reason(), DecisionReason::GpuUnavailable);
    }

    #[test]
    fn env_cpu_override_forces_software_even_for_media_profile() {
        let overrides = RenderOverrides::parse(Some("cpu"), None, None);
        let decision = overrides.resolve(
            RenderPolicy::GpuRequired,
            WindowProfile::Media,
            GpuProbe::available(GpuBackend::Metal),
        );
        assert_eq!(decision.choice(), BackendChoice::Software);
        assert_eq!(decision.reason(), DecisionReason::PolicyCpu);
    }

    #[test]
    fn env_gpu_required_returns_unavailable_without_gpu() {
        let overrides = RenderOverrides::parse(Some("gpu-required"), Some("vulkan"), None);
        let decision = overrides.resolve(
            RenderPolicy::Auto,
            WindowProfile::Form,
            GpuProbe::unavailable(GpuBackend::Dx12),
        );
        assert_eq!(decision.choice(), BackendChoice::Unavailable);
        assert_eq!(decision.reason(), DecisionReason::GpuUnavailable);
    }
}
