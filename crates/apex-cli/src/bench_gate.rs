//! Automated performance budget regression gate enforcing `docs/APEX.md` §12.1 thresholds.

/// Sampled performance telemetry evaluated against Apex release budgets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BenchMetrics {
    idle_gpu_submits: u64,
    static_1080p_p50_ms: f64,
    static_1080p_p99_ms: f64,
    list_100k_scroll_ms: f64,
    draw_calls: u32,
    shaping_hit_rate: f64,
    glyph_hit_rate: f64,
    hello_binary_mb: f64,
}

impl BenchMetrics {
    /// Constructs a metrics sample for regression gate evaluation.
    #[allow(clippy::too_many_arguments)]
    #[must_use]
    pub const fn new(
        idle_gpu_submits: u64,
        static_1080p_p50_ms: f64,
        static_1080p_p99_ms: f64,
        list_100k_scroll_ms: f64,
        draw_calls: u32,
        shaping_hit_rate: f64,
        glyph_hit_rate: f64,
        hello_binary_mb: f64,
    ) -> Self {
        Self {
            idle_gpu_submits,
            static_1080p_p50_ms,
            static_1080p_p99_ms,
            list_100k_scroll_ms,
            draw_calls,
            shaping_hit_rate,
            glyph_hit_rate,
            hello_binary_mb,
        }
    }
}

/// One violated performance budget constraint.
#[derive(Debug, Clone, PartialEq)]
pub struct BudgetViolation {
    metric: &'static str,
    actual: f64,
    limit: f64,
}

impl BudgetViolation {
    /// Metric name.
    #[must_use]
    pub const fn metric(&self) -> &'static str {
        self.metric
    }

    /// Observed value.
    #[must_use]
    pub const fn actual(&self) -> f64 {
        self.actual
    }

    /// Enforced hard threshold.
    #[must_use]
    pub const fn limit(&self) -> f64 {
        self.limit
    }
}

/// Result of [`evaluate_budget`].
#[derive(Debug, Clone, PartialEq)]
pub struct BudgetReport {
    violations: Vec<BudgetViolation>,
}

impl BudgetReport {
    /// Returns true when all hard performance budgets passed.
    #[must_use]
    pub fn passed(&self) -> bool {
        self.violations.is_empty()
    }

    /// List of failed metrics.
    #[must_use]
    pub fn violations(&self) -> &[BudgetViolation] {
        &self.violations
    }
}

/// Evaluates `metrics` against the hard failure thresholds in `docs/APEX.md` §12.1.
#[must_use]
pub fn evaluate_budget(metrics: BenchMetrics) -> BudgetReport {
    let mut violations = Vec::new();
    if metrics.idle_gpu_submits > 0 {
        violations.push(BudgetViolation {
            metric: "idle_gpu_submits",
            actual: metrics.idle_gpu_submits as f64,
            limit: 0.0,
        });
    }
    if metrics.static_1080p_p50_ms > 8.0 {
        violations.push(BudgetViolation {
            metric: "static_1080p_p50_ms",
            actual: metrics.static_1080p_p50_ms,
            limit: 8.0,
        });
    }
    if metrics.static_1080p_p99_ms > 16.0 {
        violations.push(BudgetViolation {
            metric: "static_1080p_p99_ms",
            actual: metrics.static_1080p_p99_ms,
            limit: 16.0,
        });
    }
    if metrics.list_100k_scroll_ms > 10.0 {
        violations.push(BudgetViolation {
            metric: "list_100k_scroll_ms",
            actual: metrics.list_100k_scroll_ms,
            limit: 10.0,
        });
    }
    if metrics.draw_calls > 150 {
        violations.push(BudgetViolation {
            metric: "draw_calls",
            actual: f64::from(metrics.draw_calls),
            limit: 150.0,
        });
    }
    if metrics.shaping_hit_rate < 0.85 {
        violations.push(BudgetViolation {
            metric: "shaping_hit_rate",
            actual: metrics.shaping_hit_rate,
            limit: 0.85,
        });
    }
    if metrics.glyph_hit_rate < 0.90 {
        violations.push(BudgetViolation {
            metric: "glyph_hit_rate",
            actual: metrics.glyph_hit_rate,
            limit: 0.90,
        });
    }
    if metrics.hello_binary_mb > 18.0 {
        violations.push(BudgetViolation {
            metric: "hello_binary_mb",
            actual: metrics.hello_binary_mb,
            limit: 18.0,
        });
    }
    BudgetReport { violations }
}
