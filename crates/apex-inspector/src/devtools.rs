//! Schema-versioned CI JSON inspector report, 9-tab DevTools workspace, message-replay
//! TimeTravelMachine, and full-tree accessibility focus-stop auditor.

use std::collections::BTreeMap;
use std::fmt::Write as _;

/// Single node inside a schema-versioned [`InspectorReport`].
#[derive(Debug, Clone, PartialEq)]
pub struct InspectorTreeNode {
    id: u64,
    role: String,
    label: String,
    bounds: [f32; 4],
}

impl InspectorTreeNode {
    /// Creates an inspector tree node descriptor.
    #[must_use]
    pub fn new(
        id: u64,
        role: impl Into<String>,
        label: impl Into<String>,
        bounds: [f32; 4],
    ) -> Self {
        Self {
            id,
            role: role.into(),
            label: label.into(),
            bounds,
        }
    }
}

/// CI-assertable JSON widget tree report carrying an explicit `schemaVersion`.
#[derive(Debug, Clone)]
pub struct InspectorReport {
    schema_version: String,
    nodes: Vec<InspectorTreeNode>,
}

impl InspectorReport {
    /// Creates a schema-tagged inspector report from `nodes`.
    #[must_use]
    pub fn new(schema_version: impl Into<String>, nodes: Vec<InspectorTreeNode>) -> Self {
        Self {
            schema_version: schema_version.into(),
            nodes,
        }
    }

    /// Serializes the widget tree into deterministic JSON suitable for CI assertions.
    #[must_use]
    pub fn to_schema_json(&self) -> String {
        let mut out = format!(
            "{{\"schemaVersion\":\"{}\",\"nodes\":[",
            escape_json(&self.schema_version)
        );
        for (i, n) in self.nodes.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"id\":{},\"role\":\"{}\",\"label\":\"{}\",\"bounds\":[{:.1},{:.1},{:.1},{:.1}]}}",
                n.id,
                escape_json(&n.role),
                escape_json(&n.label),
                n.bounds[0],
                n.bounds[1],
                n.bounds[2],
                n.bounds[3]
            );
        }
        out.push_str("]}");
        out
    }
}

/// Nine built-in DevTools workspace pages.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DevToolsTab {
    /// Visual & logical widget tree inspector.
    #[default]
    Inspector,
    /// Box-model and layout constraint inspector.
    Layout,
    /// Pointer, keyboard, and bus event log.
    Events,
    /// Reactive signal and binding graph.
    Bindings,
    /// Theme tokens, fonts, and texture residency.
    Resources,
    /// Frame timeline and GPU/CPU profiler.
    Performance,
    /// Accessibility tree and focus-stop auditor.
    Automation,
    /// Developer diagnostics and export tools.
    Tools,
    /// Live expression/command REPL console.
    Repl,
}

impl DevToolsTab {
    /// All nine DevTools tabs in workspace order.
    pub const ALL: [Self; 9] = [
        Self::Inspector,
        Self::Layout,
        Self::Events,
        Self::Bindings,
        Self::Resources,
        Self::Performance,
        Self::Automation,
        Self::Tools,
        Self::Repl,
    ];
}

/// Multi-page DevTools workspace state tracking active tab and resolved property cascade sources.
#[derive(Debug, Default, Clone)]
pub struct DevToolsWorkspace {
    active_tab: DevToolsTab,
    property_sources: BTreeMap<(String, String), String>,
}

impl DevToolsWorkspace {
    /// Creates a DevTools workspace initialized on [`DevToolsTab::Inspector`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Switches active DevTools page.
    pub fn select_tab(&mut self, tab: DevToolsTab) {
        self.active_tab = tab;
    }

    /// Active DevTools page.
    #[must_use]
    pub const fn active_tab(&self) -> DevToolsTab {
        self.active_tab
    }

    /// Records the winning origin (e.g. `"Theme::DARK"`, `"Local"`) of `(element, property)`.
    pub fn record_property_source(
        &mut self,
        element: impl Into<String>,
        property: impl Into<String>,
        source: impl Into<String>,
    ) {
        self.property_sources
            .insert((element.into(), property.into()), source.into());
    }

    /// Queries the winning origin of `(element, property)`.
    #[must_use]
    pub fn property_source(&self, element: &str, property: &str) -> Option<&str> {
        self.property_sources
            .get(&(element.to_string(), property.to_string()))
            .map(String::as_str)
    }
}

/// Message-recording time-travel debugger capable of replaying application state to any message N.
pub struct TimeTravelMachine<S, M, R> {
    initial_state: S,
    messages: Vec<M>,
    reducer: R,
}

impl<S, M, R> TimeTravelMachine<S, M, R>
where
    S: Clone,
    R: Fn(&mut S, &M),
{
    /// Creates a time-travel machine from `initial_state` and pure `reducer`.
    #[must_use]
    pub const fn new(initial_state: S, reducer: R) -> Self {
        Self {
            initial_state,
            messages: Vec::new(),
            reducer,
        }
    }

    /// Appends `message` to the recorded history.
    pub fn dispatch(&mut self, message: M) {
        self.messages.push(message);
    }

    /// Replays messages `0..step` from `initial_state` and returns the exact historical snapshot.
    #[must_use]
    pub fn replay_at(&self, step: usize) -> S {
        let mut state = self.initial_state.clone();
        for msg in self.messages.iter().take(step.min(self.messages.len())) {
            (self.reducer)(&mut state, msg);
        }
        state
    }

    /// Total recorded message count.
    #[must_use]
    pub fn len(&self) -> usize {
        self.messages.len()
    }

    /// Whether zero messages have been recorded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.messages.is_empty()
    }
}

/// Input entry representing one focusable stop evaluated by [`audit_accessibility_stops`].
#[derive(Debug, Clone)]
pub struct A11yStopAuditInput {
    id: String,
    role: String,
    name: String,
    focus_ring_contrast: f64,
}

impl A11yStopAuditInput {
    /// Creates a focus-stop audit record.
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        role: impl Into<String>,
        name: impl Into<String>,
        focus_ring_contrast: f64,
    ) -> Self {
        Self {
            id: id.into(),
            role: role.into(),
            name: name.into(),
            focus_ring_contrast,
        }
    }
}

/// Result of auditing all focusable stops in a gallery or application view.
#[derive(Debug, Clone)]
pub struct A11yAuditReport {
    total_stops: usize,
    failures: Vec<String>,
}

impl A11yAuditReport {
    /// Total inspected focus stops.
    #[must_use]
    pub const fn total_stops(&self) -> usize {
        self.total_stops
    }

    /// Total failing contract assertions (must be `0` to pass CI gate).
    #[must_use]
    pub fn failure_count(&self) -> usize {
        self.failures.len()
    }

    /// Diagnostic messages for each violation.
    #[must_use]
    pub fn failures(&self) -> &[String] {
        &self.failures
    }
}

/// Audits every focusable stop for non-empty `role`, non-empty `name`, and focus-ring contrast
/// `>= 3.0:1` (WCAG non-text UI contrast).
#[must_use]
pub fn audit_accessibility_stops(stops: &[A11yStopAuditInput]) -> A11yAuditReport {
    let mut failures = Vec::new();
    for stop in stops {
        if stop.role.trim().is_empty() {
            failures.push(format!("{}: missing accessibility role", stop.id));
        }
        if stop.name.trim().is_empty() {
            failures.push(format!("{}: missing accessibility name", stop.id));
        }
        if !stop.focus_ring_contrast.is_finite() || stop.focus_ring_contrast < 3.0 {
            failures.push(format!(
                "{}: focus ring contrast {:.2} < 3.0",
                stop.id, stop.focus_ring_contrast
            ));
        }
    }
    A11yAuditReport {
        total_stops: stops.len(),
        failures,
    }
}

fn escape_json(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}
