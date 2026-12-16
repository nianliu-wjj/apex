//! 代际防陈旧、可取消的通用异步资源状态机 [`Resource`]（§8.13）。
//!
//! 防止慢速旧请求覆盖新请求结果（`generation` 单调递增），统一承载 Loading / Ready / Failed(retryable) 状态。

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// 线程安全的轻量级资源取消令牌。
#[derive(Debug, Default, Clone)]
pub struct ResourceCancelToken {
    cancelled: Arc<AtomicBool>,
}

impl ResourceCancelToken {
    /// 触发取消标记。
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    /// 检查是否已被取消。
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }
}

/// 通用异步资源生命周期状态。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub enum ResourceState<T, E> {
    /// 尚未加载。
    #[default]
    Idle,
    /// 正在加载对应代际的请求。
    Loading {
        /// 当前在途请求代际号。
        generation: u64,
    },
    /// 加载成功并持有最新数据。
    Ready(T),
    /// 加载失败。
    Failed {
        /// 错误载荷。
        error: E,
        /// 是否允许重试。
        retryable: bool,
    },
}

/// 代际隔离、支持取消令牌的异步资源状态机。
#[derive(Debug)]
pub struct Resource<T, E> {
    state: ResourceState<T, E>,
    generation: u64,
    cancel: Option<ResourceCancelToken>,
}

impl<T, E> Default for Resource<T, E> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T, E> Resource<T, E> {
    /// 创建初始处于 [`ResourceState::Idle`] 的资源句柄。
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: ResourceState::Idle,
            generation: 0,
            cancel: None,
        }
    }

    /// 启动新一轮请求：自动取消上一轮在途请求，递增代际号并返回 `(generation, ResourceCancelToken)`。
    pub fn start(&mut self) -> (u64, ResourceCancelToken) {
        if let Some(prev) = self.cancel.take() {
            prev.cancel();
        }
        self.generation = self.generation.wrapping_add(1);
        let token = ResourceCancelToken::default();
        self.cancel = Some(token.clone());
        self.state = ResourceState::Loading {
            generation: self.generation,
        };
        (self.generation, token)
    }

    /// 回填指定代际的异步结果；若已过期则静默丢弃并返回 `false`。
    pub fn resolve(&mut self, generation: u64, result: Result<T, E>, retryable: bool) -> bool {
        if generation != self.generation {
            return false;
        }
        self.cancel = None;
        self.state = match result {
            Ok(value) => ResourceState::Ready(value),
            Err(error) => ResourceState::Failed { error, retryable },
        };
        true
    }

    /// 主动取消当前在途请求并回到 `Idle`。
    pub fn cancel(&mut self) {
        if let Some(token) = self.cancel.take() {
            token.cancel();
        }
        if matches!(self.state, ResourceState::Loading { .. }) {
            self.state = ResourceState::Idle;
        }
    }

    /// 当前资源状态只读引用。
    #[must_use]
    pub const fn state(&self) -> &ResourceState<T, E> {
        &self.state
    }

    /// 当前最新代际号。
    #[must_use]
    pub const fn generation(&self) -> u64 {
        self.generation
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resource_cancels_previous_and_drops_stale_generations() {
        let mut res: Resource<String, &'static str> = Resource::new();
        let (g1, tok1) = res.start();
        let (g2, tok2) = res.start();
        assert!(tok1.is_cancelled());
        assert!(!tok2.is_cancelled());

        // 过期结果必须被丢弃，不能覆盖最新代际。
        assert!(!res.resolve(g1, Ok(String::from("stale")), true));
        assert!(matches!(res.state(), ResourceState::Loading { generation } if *generation == g2));

        assert!(res.resolve(g2, Ok(String::from("fresh")), true));
        assert_eq!(res.state(), &ResourceState::Ready(String::from("fresh")));
    }
}
