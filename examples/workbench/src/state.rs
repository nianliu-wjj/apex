//! Reactive workbench state, tab routing, stress-lab configuration, and form validation.

use std::cell::Cell;
use std::rc::Rc;

use apex::components::{
    ConfigOverrides, Density, FieldRule, FieldState, FormModel, SortOrder, TableQuery, Theme,
    UiConfig, ValidationIssue, ValidationTrigger,
};
use apex::reactive::{Computed, Reactive, Signal};

use crate::telemetry::{SamplingMode, TargetRefreshRate, TelemetrySnapshot};

/// Minimum number of animated stress cards rendered in the Stress Lab tab.
pub const MIN_STRESS_NODES: usize = 16;

/// Maximum number of animated stress cards rendered in the Stress Lab tab.
pub const MAX_STRESS_NODES: usize = 256;

/// Default number of animated stress cards rendered on startup.
pub const DEFAULT_STRESS_NODES: usize = 48;

/// Number of source rows in the workbench virtual table.
pub const VIRTUAL_ROW_COUNT: usize = 100_000;

/// Primary workspace tabs exposed by the Apex Workbench application.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum WorkbenchTab {
    /// Animated load grid for observing live FPS under varying node counts.
    #[default]
    StressLab,
    /// Interactive showcase of Apex Base+Recipe widgets and form validation.
    ComponentLab,
    /// 100,000-row virtualized data table demonstrating smooth scrolling frame times.
    VirtualTable,
}

impl WorkbenchTab {
    /// Zero-based index for widget tab models.
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::StressLab => 0,
            Self::ComponentLab => 1,
            Self::VirtualTable => 2,
        }
    }

    /// Converts a tab bar index back into a [`WorkbenchTab`].
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::ComponentLab,
            2 => Self::VirtualTable,
            _ => Self::StressLab,
        }
    }

    /// Human-readable Chinese tab title.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::StressLab => "性能压测场",
            Self::ComponentLab => "组件实验室",
            Self::VirtualTable => "十万行虚拟表",
        }
    }
}

/// Validates a contact email string using Apex's [`FormModel`] + [`FieldRule`] pipeline.
///
/// # Errors
/// Returns the first human-readable validation error message when `email` is invalid.
pub fn validate_contact_email(email: &str) -> Result<(), String> {
    let reactive = Reactive::default();
    let mut form = FormModel::new();
    let mut field = FieldState::new(&reactive, "email", email);
    field.add_rule(FieldRule::new(ValidationTrigger::Submit, |value| {
        if value.trim().is_empty() {
            Err(ValidationIssue::error("邮箱不能为空，请输入通知邮箱地址。"))
        } else {
            Ok(())
        }
    }));
    field.add_rule(FieldRule::new(ValidationTrigger::Submit, |value| {
        let trimmed = value.trim();
        let valid_parts = trimmed
            .split_once('@')
            .is_some_and(|(local, domain)| !local.is_empty() && domain.contains('.'));
        if valid_parts {
            Ok(())
        } else {
            Err(ValidationIssue::error(
                "邮箱格式无效，需包含 '@' 与域名后缀（例如 dev@apex.local）。",
            ))
        }
    }));
    form.register(field);
    let report = form.validate_all();
    if let Some(err) = report
        .errors()
        .get("email")
        .and_then(|errors| errors.first().cloned())
    {
        return Err(err);
    }
    Ok(())
}

/// Shared UI-thread reactive state handle for the entire Apex Workbench application.
///
/// Cheaply cloneable for UI event closures and the [`crate::app::WorkbenchObserver`] running on
/// the same desktop UI thread.
#[derive(Clone)]
pub struct WorkbenchState {
    active_tab: Signal<WorkbenchTab>,
    sampling_mode: Signal<SamplingMode>,
    target_rate: Signal<TargetRefreshRate>,
    dark_theme: Signal<bool>,
    compact_density: Signal<bool>,
    fps_expanded: Signal<bool>,
    telemetry: Signal<TelemetrySnapshot>,
    stress_node_count: Signal<usize>,
    animation_running: Signal<bool>,
    animation_phase: Rc<Cell<f32>>,
    // Component Lab signals
    auto_sync: Signal<bool>,
    verbose_hints: Signal<bool>,
    slider_value: Signal<f64>,
    email_input: Signal<String>,
    email_feedback: Signal<(bool, String)>,
    accordion_open: Signal<usize>,
    wide_id_column: Signal<bool>,
    table_descending: Signal<bool>,
    table_running_only: Signal<bool>,
    table_rows: Computed<Rc<Vec<usize>>>,
    // Non-reactive monotonic counters polled by WorkbenchObserver without triggering UI rebuilds
    config_revision: Rc<Cell<u64>>,
    reset_nonce: Rc<Cell<u64>>,
}

impl WorkbenchState {
    /// Creates all reactive signals for the workbench on `graph`.
    #[must_use]
    pub fn new(
        graph: &Reactive,
        initial_mode: SamplingMode,
        initial_rate: TargetRefreshRate,
        vsync_enabled: bool,
    ) -> Self {
        let initial_snap = TelemetrySnapshot::initial(initial_mode, initial_rate, vsync_enabled);
        let table_descending = graph.signal(false);
        let table_running_only = graph.signal(false);
        let table_rows = graph.computed({
            let descending = table_descending.clone();
            let running_only = table_running_only.clone();
            move || {
                let mut query = TableQuery::new(VIRTUAL_ROW_COUNT);
                if running_only.get() {
                    query = query.filter(|row| row.is_multiple_of(3));
                }
                if descending.get() {
                    query = query.sort_by(usize::cmp, SortOrder::Desc);
                }
                Rc::new(query.collect_indices())
            }
        });
        Self {
            active_tab: graph.signal(WorkbenchTab::StressLab),
            sampling_mode: graph.signal(initial_mode),
            target_rate: graph.signal(initial_rate),
            dark_theme: graph.signal(true),
            compact_density: graph.signal(false),
            fps_expanded: graph.signal(true),
            telemetry: graph.signal(initial_snap),
            stress_node_count: graph.signal(DEFAULT_STRESS_NODES),
            animation_running: graph.signal(true),
            animation_phase: Rc::new(Cell::new(0.0_f32)),
            auto_sync: graph.signal(true),
            verbose_hints: graph.signal(true),
            slider_value: graph.signal(64.0_f64),
            email_input: graph.signal(String::from("dev@apex.local")),
            email_feedback: graph.signal((
                true,
                String::from("输入邮箱后点击「校验并提交」即可体验 FormModel 实时表单验证。"),
            )),
            accordion_open: graph.signal(0usize),
            wide_id_column: graph.signal(false),
            table_descending,
            table_running_only,
            table_rows,
            config_revision: Rc::new(Cell::new(0)),
            reset_nonce: Rc::new(Cell::new(0)),
        }
    }

    /// Returns the currently active workspace tab.
    #[must_use]
    pub fn active_tab(&self) -> WorkbenchTab {
        self.active_tab.get()
    }

    /// Switches the active workspace tab and logs the transition.
    pub fn set_active_tab(&self, tab: WorkbenchTab) {
        if self.active_tab.get() == tab {
            return;
        }
        self.active_tab.set(tab);
        apex::log::info!(
            target: "apex.workbench.state",
            tab = tab.label(),
            "Switched active workbench tab"
        );
    }

    /// Returns the current FPS sampling mode.
    #[must_use]
    pub fn sampling_mode(&self) -> SamplingMode {
        self.sampling_mode.get()
    }

    /// Toggles between Continuous Refresh and On-Demand Zero-Idle modes.
    pub fn toggle_sampling_mode(&self) {
        let next = self.sampling_mode.get().toggle();
        self.sampling_mode.set(next);
        self.bump_config_revision();
        apex::log::info!(
            target: "apex.workbench.state",
            mode = next.label(),
            "User toggled sampling mode"
        );
    }

    /// Returns the active target refresh-rate tier.
    #[must_use]
    pub fn target_rate(&self) -> TargetRefreshRate {
        self.target_rate.get()
    }

    /// Sets the target refresh-rate tier and bumps configuration revision for the observer.
    pub fn set_target_rate(&self, rate: TargetRefreshRate) {
        if self.target_rate.get() == rate {
            return;
        }
        self.target_rate.set(rate);
        self.bump_config_revision();
        apex::log::info!(
            target: "apex.workbench.state",
            target_hz = rate.hz(),
            budget_ms = rate.budget_ms(),
            "User changed target refresh rate"
        );
    }

    /// Returns whether dark theme is active.
    #[must_use]
    pub fn is_dark_theme(&self) -> bool {
        self.dark_theme.get()
    }

    /// Toggles between dark and light themes.
    pub fn toggle_theme(&self) {
        let next = !self.dark_theme.get();
        self.dark_theme.set(next);
        apex::log::info!(
            target: "apex.workbench.state",
            theme = if next { "dark" } else { "light" },
            "User toggled theme"
        );
    }

    /// Returns the active widget density (`Compact` or `Comfortable`).
    #[must_use]
    pub fn density(&self) -> Density {
        if self.compact_density.get() {
            Density::Compact
        } else {
            Density::Comfortable
        }
    }

    /// Toggles between comfortable and compact density.
    pub fn toggle_density(&self) {
        let next = !self.compact_density.get();
        self.compact_density.set(next);
        apex::log::info!(
            target: "apex.workbench.state",
            density = if next { "compact" } else { "comfortable" },
            "User toggled UI density"
        );
    }

    /// Resolves the active [`UiConfig`] combining current theme and density.
    #[must_use]
    pub fn ui_config(&self) -> UiConfig {
        let theme = if self.is_dark_theme() {
            Theme::DARK
        } else {
            Theme::LIGHT
        };
        UiConfig::merge(
            &UiConfig::new(),
            &ConfigOverrides::new().theme(theme).density(self.density()),
        )
    }

    /// Returns whether the bottom FPS monitor bar is expanded.
    #[must_use]
    pub fn is_fps_expanded(&self) -> bool {
        self.fps_expanded.get()
    }

    /// Collapses or expands the bottom real-time FPS monitor bar.
    pub fn toggle_fps_expanded(&self) {
        let next = !self.fps_expanded.get();
        self.fps_expanded.set(next);
        apex::log::info!(
            target: "apex.workbench.state",
            expanded = next,
            "User toggled bottom FPS monitor bar"
        );
    }

    /// Reads the latest published telemetry snapshot.
    #[must_use]
    pub fn telemetry(&self) -> TelemetrySnapshot {
        self.telemetry.get()
    }

    /// Publishes a newly aggregated telemetry snapshot into the reactive UI graph.
    pub fn set_telemetry(&self, snapshot: TelemetrySnapshot) {
        self.telemetry.set(snapshot);
    }

    /// Non-reactive configuration revision observed by [`crate::app::WorkbenchObserver`].
    #[must_use]
    pub fn config_revision(&self) -> u64 {
        self.config_revision.get()
    }

    /// Non-reactive telemetry reset nonce observed by [`crate::app::WorkbenchObserver`].
    #[must_use]
    pub fn reset_nonce(&self) -> u64 {
        self.reset_nonce.get()
    }

    /// Requests a telemetry statistics reset handled immediately by the frame observer.
    pub fn request_telemetry_reset(&self) {
        let next = self.reset_nonce.get().wrapping_add(1);
        self.reset_nonce.set(next);
        self.bump_config_revision();
        apex::log::info!(
            target: "apex.workbench.state",
            reset_nonce = next,
            "User requested telemetry reset"
        );
    }

    /// Returns the number of animated cards currently displayed in the Stress Lab.
    #[must_use]
    pub fn stress_node_count(&self) -> usize {
        self.stress_node_count.get()
    }

    /// Sets the stress-lab card count clamped to [`MIN_STRESS_NODES`]..=[`MAX_STRESS_NODES`].
    pub fn set_stress_node_count(&self, count: usize) {
        let clamped = count.clamp(MIN_STRESS_NODES, MAX_STRESS_NODES);
        if self.stress_node_count.get() == clamped {
            return;
        }
        self.stress_node_count.set(clamped);
        apex::log::info!(
            target: "apex.workbench.state",
            nodes = clamped,
            "Updated stress lab active node count"
        );
    }

    /// Adjusts the stress-lab card count by signed `delta` within allowed bounds.
    pub fn adjust_stress_node_count(&self, delta: isize) {
        let current = self.stress_node_count.get() as isize;
        let next = (current + delta).clamp(MIN_STRESS_NODES as isize, MAX_STRESS_NODES as isize);
        self.set_stress_node_count(next as usize);
    }

    /// Returns whether stress-lab animation is currently running.
    #[must_use]
    pub fn is_animation_running(&self) -> bool {
        self.animation_running.get()
    }

    /// Pauses or resumes the stress-lab wave animation.
    pub fn toggle_animation_running(&self) {
        let next = !self.animation_running.get();
        self.animation_running.set(next);
        apex::log::info!(
            target: "apex.workbench.state",
            running = next,
            "User toggled stress lab animation"
        );
    }

    /// Returns the current continuous wave phase in radians (`0.0..TAU`).
    #[must_use]
    pub fn animation_phase(&self) -> f32 {
        self.animation_phase.get()
    }

    /// Advances the wave phase by `delta_seconds` (time-based so visual speed is refresh-rate agnostic).
    pub fn advance_animation_phase(&self, delta_seconds: f32) {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return;
        }
        let tau = std::f32::consts::TAU;
        let speed_rad_per_sec = 2.4;
        self.animation_phase
            .set((self.animation_phase.get() + delta_seconds * speed_rad_per_sec) % tau);
    }

    /// Component Lab: returns the auto-sync switch state.
    #[must_use]
    pub fn auto_sync(&self) -> bool {
        self.auto_sync.get()
    }

    /// Component Lab: toggles the auto-sync switch.
    pub fn toggle_auto_sync(&self) {
        self.auto_sync.update(|value| *value = !*value);
    }

    /// Component Lab: returns the verbose hints checkbox state.
    #[must_use]
    pub fn verbose_hints(&self) -> bool {
        self.verbose_hints.get()
    }

    /// Component Lab: toggles the verbose hints checkbox.
    pub fn toggle_verbose_hints(&self) {
        self.verbose_hints.update(|value| *value = !*value);
    }

    /// Component Lab: returns the shared slider / number-input value (`0.0..=100.0`).
    #[must_use]
    pub fn slider_value(&self) -> f64 {
        self.slider_value.get()
    }

    /// Component Lab: adjusts the slider / number-input value by `delta` clamped to `0.0..=100.0`.
    pub fn adjust_slider_value(&self, delta: f64) {
        if !delta.is_finite() {
            return;
        }
        self.slider_value
            .update(|value| *value = (*value + delta).clamp(0.0, 100.0));
    }

    /// Component Lab: returns the controlled contact email text.
    #[must_use]
    pub fn email_input(&self) -> String {
        self.email_input.get()
    }

    /// Component Lab: updates the controlled contact email text.
    pub fn set_email_input(&self, next: String) {
        self.email_input.set(next);
    }

    /// Component Lab: returns `(is_valid, feedback_message)` from the last submission.
    #[must_use]
    pub fn email_feedback(&self) -> (bool, String) {
        self.email_feedback.get()
    }

    /// Component Lab: validates the current email value and updates feedback + logs outcome.
    pub fn submit_email(&self) {
        let value = self.email_input.get();
        match validate_contact_email(&value) {
            Ok(()) => {
                let message = format!("校验通过：已登记通知邮箱 {value}");
                self.email_feedback.set((true, message));
                apex::log::info!(
                    target: "apex.workbench.state",
                    valid = true,
                    "Component lab email validation succeeded"
                );
            }
            Err(err) => {
                self.email_feedback.set((false, err.clone()));
                apex::log::warn!(
                    target: "apex.workbench.state",
                    valid = false,
                    reason = %err,
                    "Component lab email validation failed"
                );
            }
        }
    }

    /// Component Lab: returns the currently expanded accordion item index.
    #[must_use]
    pub fn accordion_open(&self) -> usize {
        self.accordion_open.get()
    }

    /// Component Lab: toggles or switches the expanded accordion section index.
    pub fn set_accordion_open(&self, idx: usize) {
        self.accordion_open.set(idx);
    }

    /// Virtual Table: returns whether the leading ID column is widened.
    #[must_use]
    pub fn is_wide_id_column(&self) -> bool {
        self.wide_id_column.get()
    }

    /// Virtual Table: toggles the leading ID column width.
    pub fn toggle_wide_id_column(&self) {
        let next = !self.wide_id_column.get();
        self.wide_id_column.set(next);
        apex::log::info!(
            target: "apex.workbench.state",
            wide_id_column = next,
            "Toggled virtual table ID column width"
        );
    }

    pub(crate) fn table_descending(&self) -> bool {
        self.table_descending.get()
    }

    pub(crate) fn toggle_table_sort(&self) {
        self.table_descending.set(!self.table_descending());
    }

    pub(crate) fn table_running_only(&self) -> bool {
        self.table_running_only.get()
    }

    pub(crate) fn toggle_table_filter(&self) {
        self.table_running_only.set(!self.table_running_only());
    }

    pub(crate) fn table_rows(&self) -> Result<Rc<Vec<usize>>, apex::reactive::ReactiveError> {
        self.table_rows.get()
    }

    fn bump_config_revision(&self) {
        self.config_revision
            .set(self.config_revision.get().wrapping_add(1));
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use apex::reactive::Reactive;

    use super::{
        MAX_STRESS_NODES, MIN_STRESS_NODES, VIRTUAL_ROW_COUNT, WorkbenchState, WorkbenchTab,
        validate_contact_email,
    };
    use crate::telemetry::{SamplingMode, TargetRefreshRate};

    #[test]
    fn table_query_only_changes_when_sort_or_filter_changes()
    -> Result<(), Box<dyn std::error::Error>> {
        let graph = Reactive::default();
        let state = WorkbenchState::new(
            &graph,
            SamplingMode::Continuous,
            TargetRefreshRate::Hz60,
            true,
        );
        let all = state.table_rows()?;
        assert_eq!(all.len(), VIRTUAL_ROW_COUNT);
        assert_eq!(all.first(), Some(&0));
        state.toggle_wide_id_column();
        assert!(Rc::ptr_eq(&all, &state.table_rows()?));
        state.toggle_table_filter();
        state.toggle_table_sort();
        let running = state.table_rows()?;
        assert_eq!(running.len(), VIRTUAL_ROW_COUNT.div_ceil(3));
        assert_eq!(running.first(), Some(&99_999));
        assert_eq!(running.last(), Some(&0));
        assert!(running.iter().all(|row| row.is_multiple_of(3)));
        assert!(Rc::ptr_eq(&running, &state.table_rows()?));
        Ok(())
    }

    #[test]
    fn validate_contact_email_rejects_empty_and_malformed_addresses() {
        assert!(validate_contact_email("").is_err());
        assert!(validate_contact_email("   ").is_err());
        assert!(validate_contact_email("missing-at-sign.org").is_err());
        assert!(validate_contact_email("user@nodot").is_err());
        assert!(validate_contact_email("@example.com").is_err());
        assert!(validate_contact_email("dev@apex.local").is_ok());
    }

    #[test]
    fn workbench_state_clamps_stress_nodes_and_tracks_revisions() {
        let graph = Reactive::default();
        let state = WorkbenchState::new(
            &graph,
            SamplingMode::Continuous,
            TargetRefreshRate::Hz120,
            true,
        );

        state.set_stress_node_count(999);
        assert_eq!(state.stress_node_count(), MAX_STRESS_NODES);
        state.set_stress_node_count(1);
        assert_eq!(state.stress_node_count(), MIN_STRESS_NODES);

        let rev0 = state.config_revision();
        state.toggle_sampling_mode();
        assert_eq!(state.sampling_mode(), SamplingMode::OnDemandIdle);
        assert!(state.config_revision() > rev0);

        let rev1 = state.config_revision();
        state.set_target_rate(TargetRefreshRate::Hz180);
        assert_eq!(state.target_rate(), TargetRefreshRate::Hz180);
        assert!(state.config_revision() > rev1);

        let nonce0 = state.reset_nonce();
        state.request_telemetry_reset();
        assert_eq!(state.reset_nonce(), nonce0 + 1);

        state.set_active_tab(WorkbenchTab::VirtualTable);
        assert_eq!(state.active_tab(), WorkbenchTab::VirtualTable);

        assert!(state.is_fps_expanded());
        state.toggle_fps_expanded();
        assert!(!state.is_fps_expanded());
    }

    #[test]
    fn submit_email_updates_feedback_status_and_message() {
        let graph = Reactive::default();
        let state = WorkbenchState::new(
            &graph,
            SamplingMode::Continuous,
            TargetRefreshRate::Hz120,
            true,
        );

        state.set_email_input(String::from("bad-email"));
        state.submit_email();
        assert!(!state.email_feedback().0);

        state.set_email_input(String::from("ops@apex.dev"));
        state.submit_email();
        assert!(state.email_feedback().0);
    }
}
