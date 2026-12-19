//! 多窗口共享 GPU 设备上下文与自定义画师序 GPU 回调注册表（见 `REQUIREMENTS.md` §11.3 P3 & `EGUI-10`）。
//!
//! - [`SharedGpuContext`]：在多窗口应用中共享单一 `wgpu::Instance`/`Adapter`/`Device`/`Queue`，
//!   避免每窗口重复初始化驱动与显存翻倍；
//! - [`GpuCallbackRegistry`]：按 `CallbackPrimitive::id()` 注册自定义渲染回调，支持在画师序位置
//!   与裁剪矩形内提交宿主自定义 GPU 管线。

use std::collections::HashMap;
use std::sync::Arc;

use apex_base::core::Rect;

/// 自定义 GPU 渲染回调的轻量上下文摘要（与后端解耦，便于单元测试和无头统计）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CustomPassContext {
    clip_rect: Rect,
    scale: f32,
}

impl CustomPassContext {
    /// 构造自定义渲染回调上下文。
    #[must_use]
    pub const fn new(clip_rect: Rect, scale: f32) -> Self {
        Self { clip_rect, scale }
    }

    /// 目标逻辑裁剪矩形。
    #[must_use]
    pub const fn clip_rect(&self) -> Rect {
        self.clip_rect
    }

    /// 当前监视器缩放因子。
    #[must_use]
    pub const fn scale(&self) -> f32 {
        self.scale
    }
}

type CustomPassHook = Arc<dyn Fn(CustomPassContext) -> u32 + Send + Sync>;

/// 按 `CallbackPrimitive::id()` 索引的自定义 GPU 渲染回调注册表（`EGUI-10`）。
#[derive(Default, Clone)]
pub struct GpuCallbackRegistry {
    hooks: HashMap<u64, CustomPassHook>,
}

impl GpuCallbackRegistry {
    /// 注册一个自定义回调钩子（返回本次提交的 draw call 数量）。
    pub fn register(
        &mut self,
        callback_id: u64,
        hook: impl Fn(CustomPassContext) -> u32 + Send + Sync + 'static,
    ) {
        self.hooks.insert(callback_id, Arc::new(hook));
    }

    /// 注销指定回调。
    pub fn unregister(&mut self, callback_id: u64) -> bool {
        self.hooks.remove(&callback_id).is_some()
    }

    /// 在画师序位置执行对应 ID 的已注册回调，返回提交的 draw call 数。
    #[must_use]
    pub fn execute(&self, callback_id: u64, ctx: CustomPassContext) -> u32 {
        self.hooks.get(&callback_id).map_or(0, |hook| hook(ctx))
    }

    /// 已注册回调数。
    #[must_use]
    pub fn len(&self) -> usize {
        self.hooks.len()
    }

    /// 注册表是否为空。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.hooks.is_empty()
    }
}

/// 跨多窗口共享的 GPU 实例/适配器/设备/队列句柄（见 `REQUIREMENTS.md` §11.3 P3）。
#[cfg(feature = "gpu")]
#[derive(Clone)]
pub struct SharedGpuContext {
    instance: Arc<wgpu::Instance>,
    adapter: Arc<wgpu::Adapter>,
    device: Arc<wgpu::Device>,
    queue: Arc<wgpu::Queue>,
}

#[cfg(feature = "gpu")]
impl SharedGpuContext {
    /// 共享 wgpu 实例。
    #[must_use]
    pub fn instance(&self) -> &Arc<wgpu::Instance> {
        &self.instance
    }

    /// 共享 GPU 适配器。
    #[must_use]
    pub fn adapter(&self) -> &Arc<wgpu::Adapter> {
        &self.adapter
    }

    /// 共享逻辑设备。
    #[must_use]
    pub fn device(&self) -> &Arc<wgpu::Device> {
        &self.device
    }

    /// 共享命令队列。
    #[must_use]
    pub fn queue(&self) -> &Arc<wgpu::Queue> {
        &self.queue
    }

    /// 将已创建的 wgpu 四元组封装为跨窗口共享上下文。
    #[must_use]
    pub fn from_parts(
        instance: wgpu::Instance,
        adapter: wgpu::Adapter,
        device: wgpu::Device,
        queue: wgpu::Queue,
    ) -> Self {
        Self {
            instance: Arc::new(instance),
            adapter: Arc::new(adapter),
            device: Arc::new(device),
            queue: Arc::new(queue),
        }
    }

    /// 异步探测并初始化全局共享 GPU 上下文（所有窗口复用同一设备与显存池）。
    pub async fn create_default() -> Result<Self, String> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
            })
            .await
            .map_err(|e| format!("failed to request shared GPU adapter: {e}"))?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .map_err(|e| format!("failed to request shared GPU device: {e}"))?;
        Ok(Self::from_parts(instance, adapter, device, queue))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_callback_registry_executes_and_unregisters_by_id() -> Result<(), &'static str> {
        let mut reg = GpuCallbackRegistry::default();
        reg.register(42, |ctx| if ctx.scale > 0.0 { 3 } else { 0 });
        assert_eq!(reg.len(), 1);
        let clip = Rect::from_xywh(0.0, 0.0, 100.0, 100.0).ok_or("clip")?;
        assert_eq!(
            reg.execute(
                42,
                CustomPassContext {
                    clip_rect: clip,
                    scale: 2.0
                }
            ),
            3
        );
        assert!(reg.unregister(42));
        assert!(reg.is_empty());
        Ok(())
    }
}
