//! 组件、功能/服务与行为三清单静态覆盖门禁（见 `docs/apex-optimization-requirements.md` §6.5 & §9.7）。

/// 单条组件覆盖规格。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComponentSpec {
    /// 规范组件 ID。
    pub id: &'static str,
    /// 是否已完成实现与契约验证。
    pub complete: bool,
    /// 是否登记为 N/A（不计入有效分母）。
    pub not_applicable: bool,
    /// 是否为 P0 阻塞项。
    pub p0: bool,
}

/// 单条功能/服务覆盖规格。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeatureSpec {
    /// 规范功能 ID。
    pub id: &'static str,
    /// 是否已完成。
    pub complete: bool,
    /// 是否登记为 N/A。
    pub not_applicable: bool,
    /// 是否为 P0 阻塞项。
    pub p0: bool,
}

/// 单条行为覆盖规格（交互 / 像素 / 无障碍 / 平台）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BehaviorSpec {
    /// 行为 ID。
    pub id: &'static str,
    /// 行为分类（`"interaction"` / `"pixel"` / `"a11y"` / `"platform"`）。
    pub kind: &'static str,
    /// 是否已完成。
    pub complete: bool,
    /// 是否为 P0 阻塞项。
    pub p0: bool,
}

/// 静态门禁覆盖率汇总报告。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoverageAuditReport {
    /// 有效分母（总项数减去 N/A 项数）。
    pub effective_total: usize,
    /// 完成项数。
    pub complete: usize,
    /// 未完成的 P0 项数。
    pub p0_missing: usize,
    /// 覆盖率（`0.0..=1.0`）。
    pub coverage: f64,
}

/// 计算组件清单静态覆盖率报告。
#[must_use]
pub fn component_coverage_report(specs: &[ComponentSpec]) -> CoverageAuditReport {
    let mut effective_total = 0usize;
    let mut complete = 0usize;
    let mut p0_missing = 0usize;
    for s in specs {
        if s.not_applicable {
            continue;
        }
        effective_total += 1;
        if s.complete {
            complete += 1;
        } else if s.p0 {
            p0_missing += 1;
        }
    }
    let coverage = if effective_total == 0 {
        1.0
    } else {
        complete as f64 / effective_total as f64
    };
    CoverageAuditReport {
        effective_total,
        complete,
        p0_missing,
        coverage,
    }
}

/// 计算功能清单静态覆盖率报告。
#[must_use]
pub fn feature_coverage_report(specs: &[FeatureSpec]) -> CoverageAuditReport {
    let mut effective_total = 0usize;
    let mut complete = 0usize;
    let mut p0_missing = 0usize;
    for s in specs {
        if s.not_applicable {
            continue;
        }
        effective_total += 1;
        if s.complete {
            complete += 1;
        } else if s.p0 {
            p0_missing += 1;
        }
    }
    let coverage = if effective_total == 0 {
        1.0
    } else {
        complete as f64 / effective_total as f64
    };
    CoverageAuditReport {
        effective_total,
        complete,
        p0_missing,
        coverage,
    }
}

/// 按行为类别（可选仅 P0）计算行为覆盖率报告。
#[must_use]
pub fn behavior_coverage_report(
    specs: &[BehaviorSpec],
    kind_filter: Option<&str>,
    p0_only: bool,
) -> CoverageAuditReport {
    let mut effective_total = 0usize;
    let mut complete = 0usize;
    let mut p0_missing = 0usize;
    for s in specs {
        if let Some(k) = kind_filter
            && s.kind != k
        {
            continue;
        }
        if p0_only && !s.p0 {
            continue;
        }
        effective_total += 1;
        if s.complete {
            complete += 1;
        } else if s.p0 {
            p0_missing += 1;
        }
    }
    let coverage = if effective_total == 0 {
        1.0
    } else {
        complete as f64 / effective_total as f64
    };
    CoverageAuditReport {
        effective_total,
        complete,
        p0_missing,
        coverage,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_coverage_reports_exclude_na_and_track_p0() {
        let comps = [
            ComponentSpec {
                id: "button",
                complete: true,
                not_applicable: false,
                p0: true,
            },
            ComponentSpec {
                id: "qml",
                complete: false,
                not_applicable: true,
                p0: false,
            },
        ];
        let r = component_coverage_report(&comps);
        assert_eq!(r.effective_total, 1);
        assert_eq!(r.p0_missing, 0);
        assert!((r.coverage - 1.0).abs() < 1e-9);
    }
}
