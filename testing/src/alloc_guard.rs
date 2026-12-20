//! 稳定帧零分配回归门禁辅助工具（见 `docs/PERFORMANCE-OPTIMIZATION.md` §11.1 / §13.1）。
//!
//! 在不篡改全局 `#[global_allocator]`、保持 `#![forbid(unsafe_code)]` 的前提下，
//! 提供确定性逐帧分配/字节预算校验器，供无头稳态帧回归测试统计与断言零增量分配。

/// 稳定帧分配预算采样记录。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AllocSample {
    frame: u64,
    alloc_count: u64,
    alloc_bytes: u64,
}

impl AllocSample {
    /// 帧序号。
    #[must_use]
    pub const fn frame(&self) -> u64 {
        self.frame
    }

    /// 该帧新增分配次数。
    #[must_use]
    pub const fn alloc_count(&self) -> u64 {
        self.alloc_count
    }

    /// 该帧新增分配字节数。
    #[must_use]
    pub const fn alloc_bytes(&self) -> u64 {
        self.alloc_bytes
    }
}

/// 稳定帧分配预算门禁校验器（默认要求稳态帧 `max_allocs == 0`）。
#[derive(Debug, Clone)]
pub struct SteadyFrameAllocBudget {
    max_allocs_per_frame: u64,
    max_bytes_per_frame: u64,
    samples: Vec<AllocSample>,
}

impl Default for SteadyFrameAllocBudget {
    fn default() -> Self {
        Self::zero_allocation()
    }
}

impl SteadyFrameAllocBudget {
    /// 严格零分配预算（`0 allocs / 0 bytes`）。
    #[must_use]
    pub const fn zero_allocation() -> Self {
        Self {
            max_allocs_per_frame: 0,
            max_bytes_per_frame: 0,
            samples: Vec::new(),
        }
    }

    /// 自定义每帧分配上限预算。
    #[must_use]
    pub const fn with_limits(max_allocs_per_frame: u64, max_bytes_per_frame: u64) -> Self {
        Self {
            max_allocs_per_frame,
            max_bytes_per_frame,
            samples: Vec::new(),
        }
    }

    /// 记录一帧采样。
    pub fn record(&mut self, frame: u64, alloc_count: u64, alloc_bytes: u64) {
        self.samples.push(AllocSample {
            frame,
            alloc_count,
            alloc_bytes,
        });
    }

    /// 所有已采样帧是否全部满足预算。
    #[must_use]
    pub fn passed(&self) -> bool {
        self.samples.iter().all(|s| {
            s.alloc_count <= self.max_allocs_per_frame && s.alloc_bytes <= self.max_bytes_per_frame
        })
    }

    /// 返回超限帧列表。
    #[must_use]
    pub fn violations(&self) -> Vec<AllocSample> {
        self.samples
            .iter()
            .copied()
            .filter(|s| {
                s.alloc_count > self.max_allocs_per_frame
                    || s.alloc_bytes > self.max_bytes_per_frame
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_allocation_budget_flags_any_steady_frame_heap_growth() {
        let mut gate = SteadyFrameAllocBudget::zero_allocation();
        gate.record(1, 0, 0);
        gate.record(2, 0, 0);
        assert!(gate.passed());
        gate.record(3, 1, 64);
        assert!(!gate.passed());
        assert_eq!(gate.violations().len(), 1);
    }
}
