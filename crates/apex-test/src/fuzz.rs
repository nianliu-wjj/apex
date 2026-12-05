//! Deterministic random-event fuzzing driver, unmount [`LeakGuard`], and frame-time [`BenchGate`].

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use apex_core::Point;

use crate::harness::{Harness, HarnessError};

/// Outcome of a deterministic random-event fuzz run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FuzzReport {
    steps_executed: usize,
    frames_rendered: usize,
}

impl FuzzReport {
    /// Total fuzz steps injected into the headless harness.
    #[must_use]
    pub const fn steps_executed(self) -> usize {
        self.steps_executed
    }

    /// Number of steps that resulted in a rendered software frame.
    #[must_use]
    pub const fn frames_rendered(self) -> usize {
        self.frames_rendered
    }
}

/// Reproducible pseudo-random event fuzzing driver exercising hit testing, clicking, scrolling,
/// and layout reconciliation without external fuzzing dependencies.
#[derive(Debug, Clone)]
pub struct FuzzDriver {
    state: u64,
}

impl FuzzDriver {
    /// Creates a deterministic fuzz driver initialized with `seed`.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                seed
            },
        }
    }

    fn next_u64(&mut self) -> u64 {
        // 确定性 xorshift64*，保证相同种子在任何平台回放出完全一致的随机事件序列。
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn next_f64(&mut self, max: f64) -> f64 {
        let unit = (self.next_u64() >> 11) as f64 / ((1_u64 << 53) as f64);
        unit * max.max(1.0)
    }

    /// Executes `steps` pseudo-random pointer/scroll/frame actions against `harness`.
    ///
    /// # Errors
    /// Propagates any [`HarnessError`] surfaced by the UI or software renderer.
    pub fn run(&mut self, harness: &mut Harness, steps: usize) -> Result<FuzzReport, HarnessError> {
        let size = harness.size();
        let max_x = f64::from((*size.width()).max(1));
        let max_y = f64::from((*size.height()).max(1));
        let mut rendered = 0usize;
        for _ in 0..steps {
            let op = self.next_u64() % 3;
            let x = self.next_f64(max_x);
            let y = self.next_f64(max_y);
            let p = Point::new(x, y);
            let did_render = match op {
                0 => harness.click(p)?,
                1 => {
                    let dy = (self.next_f64(120.0) - 60.0) as f32;
                    harness.scroll(p, dy)?
                }
                _ => harness.run_frame()?,
            };
            if did_render {
                rendered += 1;
            }
        }
        Ok(FuzzReport {
            steps_executed: steps,
            frames_rendered: rendered,
        })
    }
}

/// RAII resource token decremented automatically when a tracked component/scope cleans up.
#[derive(Debug)]
pub struct LeakToken {
    counter: Arc<AtomicUsize>,
}

impl Drop for LeakToken {
    fn drop(&mut self) {
        self.counter.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Tracks active allocations or mounted scopes to assert zero leaked resources after teardown.
#[derive(Debug, Default, Clone)]
pub struct LeakGuard {
    live: Arc<AtomicUsize>,
}

impl LeakGuard {
    /// Creates an empty leak guard.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Allocates a tracked [`LeakToken`], incrementing the live count until dropped.
    #[must_use]
    pub fn track(&self) -> LeakToken {
        self.live.fetch_add(1, Ordering::AcqRel);
        LeakToken {
            counter: Arc::clone(&self.live),
        }
    }

    /// Returns the number of still-alive tracked tokens.
    #[must_use]
    pub fn live_count(&self) -> usize {
        self.live.load(Ordering::Acquire)
    }

    /// Verifies that every tracked token has been dropped.
    ///
    /// # Errors
    /// Returns [`HarnessError::Render`] describing the remaining leaked count when non-zero.
    pub fn assert_zero_leaks(&self) -> Result<(), HarnessError> {
        let count = self.live_count();
        if count == 0 {
            Ok(())
        } else {
            Err(HarnessError::Render(format!(
                "detected {count} leaked resource token(s) after teardown"
            )))
        }
    }
}

/// Evaluation report produced by [`BenchGate::evaluate`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BenchGateReport {
    p50_ms: f64,
    p95_ms: f64,
    p99_ms: f64,
    passed: bool,
    hit_target_tier: bool,
}

impl BenchGateReport {
    /// Median sampled frame time in milliseconds.
    #[must_use]
    pub const fn p50_ms(self) -> f64 {
        self.p50_ms
    }

    /// 95th percentile sampled frame time in milliseconds.
    #[must_use]
    pub const fn p95_ms(self) -> f64 {
        self.p95_ms
    }

    /// 99th percentile sampled frame time in milliseconds.
    #[must_use]
    pub const fn p99_ms(self) -> f64 {
        self.p99_ms
    }

    /// True if `p95_ms` satisfies the mandatory floor budget (e.g., 120 Hz / 8.33 ms).
    #[must_use]
    pub const fn passed(self) -> bool {
        self.passed
    }

    /// True if `p50_ms` also meets the stretch high-refresh target (e.g., 180 Hz / 5.56 ms).
    #[must_use]
    pub const fn hit_target_tier(self) -> bool {
        self.hit_target_tier
    }
}

/// Automated performance regression gate verifying 120 Hz floor and 180 Hz target frame budgets.
#[derive(Debug, Clone, Copy)]
pub struct BenchGate {
    hard_limit_ms: f64,
    target_tier_ms: f64,
}

impl BenchGate {
    /// Creates a gate with mandatory ceiling `hard_limit_ms` (e.g. `8.33` for 120 Hz) and
    /// aspirational target `target_tier_ms` (e.g. `5.56` for 180 Hz).
    #[must_use]
    pub const fn new(hard_limit_ms: f64, target_tier_ms: f64) -> Self {
        Self {
            hard_limit_ms,
            target_tier_ms,
        }
    }

    /// Evaluates sampled frame durations (ms) against the configured thresholds.
    #[must_use]
    pub fn evaluate(self, samples_ms: &[f64]) -> BenchGateReport {
        if samples_ms.is_empty() {
            return BenchGateReport {
                p50_ms: 0.0,
                p95_ms: 0.0,
                p99_ms: 0.0,
                passed: true,
                hit_target_tier: true,
            };
        }
        let mut sorted = samples_ms.to_vec();
        sorted.sort_by(f64::total_cmp);
        let pct = |ratio: f64| -> f64 {
            let idx = ((sorted.len() as f64 * ratio).ceil() as usize)
                .saturating_sub(1)
                .min(sorted.len() - 1);
            sorted[idx]
        };
        let p50_ms = pct(0.50);
        let p95_ms = pct(0.95);
        let p99_ms = pct(0.99);
        BenchGateReport {
            p50_ms,
            p95_ms,
            p99_ms,
            passed: p95_ms <= self.hard_limit_ms,
            hit_target_tier: p50_ms <= self.target_tier_ms,
        }
    }
}
