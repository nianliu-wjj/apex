//! Form state registry, sync/async field validation, IME composition gating, and FormItem builder.

use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;

use apex::reactive::{Reactive, Signal};

use crate::components::{ColorToken, Element};

/// Lifecycle moment when a [`FieldRule`] executes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationTrigger {
    /// Run whenever the committed field value changes (paused while IME composing).
    Change,
    /// Run when the field loses focus.
    Blur,
    /// Run only when the enclosing [`FormModel`] submits or validates all fields.
    Submit,
}

/// Severity distinguishing blocking errors from non-blocking warnings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationSeverity {
    /// Prevents form submission.
    Error,
    /// Advisory feedback that does not block submission.
    Warning,
}

/// Single diagnostic produced for a form field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    severity: ValidationSeverity,
    message: String,
}

impl ValidationIssue {
    /// Creates an error-level validation issue.
    #[must_use]
    pub fn error(message: impl Into<String>) -> Self {
        Self {
            severity: ValidationSeverity::Error,
            message: message.into(),
        }
    }

    /// Creates a warning-level validation issue.
    #[must_use]
    pub fn warning(message: impl Into<String>) -> Self {
        Self {
            severity: ValidationSeverity::Warning,
            message: message.into(),
        }
    }

    /// Returns the issue severity.
    #[must_use]
    pub const fn severity(&self) -> ValidationSeverity {
        self.severity
    }

    /// Returns the human-readable diagnostic message.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

type SyncValidator = dyn Fn(&str) -> Result<(), ValidationIssue>;
type AsyncValidator = dyn Fn(String) -> Result<(), ValidationIssue> + Send + Sync;

/// Synchronous validation rule attached to a form field.
pub struct FieldRule {
    trigger: ValidationTrigger,
    validate: Rc<SyncValidator>,
}

impl FieldRule {
    /// Creates a synchronous validation rule evaluated on `trigger`.
    pub fn new(
        trigger: ValidationTrigger,
        validate: impl Fn(&str) -> Result<(), ValidationIssue> + 'static,
    ) -> Self {
        Self {
            trigger,
            validate: Rc::new(validate),
        }
    }

    /// Returns the rule trigger.
    #[must_use]
    pub const fn trigger(&self) -> ValidationTrigger {
        self.trigger
    }
}

/// Thread-safe asynchronous validator executed concurrently off the UI thread.
pub struct AsyncFieldRule {
    trigger: ValidationTrigger,
    validate: Arc<AsyncValidator>,
}

impl AsyncFieldRule {
    /// Creates an async-capable validation rule that can run concurrently on worker threads.
    pub fn new(
        trigger: ValidationTrigger,
        validate: impl Fn(String) -> Result<(), ValidationIssue> + Send + Sync + 'static,
    ) -> Self {
        Self {
            trigger,
            validate: Arc::new(validate),
        }
    }

    /// Returns the rule trigger.
    #[must_use]
    pub const fn trigger(&self) -> ValidationTrigger {
        self.trigger
    }
}

/// Reactive state and rules for one field registered in a [`FormModel`].
pub struct FieldState {
    name: String,
    value: Signal<String>,
    errors: Signal<Vec<String>>,
    warnings: Signal<Vec<String>>,
    validating: Signal<bool>,
    composing: Signal<bool>,
    touched: Signal<bool>,
    rules: Vec<FieldRule>,
    async_rules: Vec<AsyncFieldRule>,
    generation: Arc<AtomicU64>,
}

impl FieldState {
    /// Creates a field bound to `reactive` with an initial value.
    #[must_use]
    pub fn new(reactive: &Reactive, name: impl Into<String>, initial: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: reactive.signal(initial.into()),
            errors: reactive.signal(Vec::new()),
            warnings: reactive.signal(Vec::new()),
            validating: reactive.signal(false),
            composing: reactive.signal(false),
            touched: reactive.signal(false),
            rules: Vec::new(),
            async_rules: Vec::new(),
            generation: Arc::new(AtomicU64::new(0)),
        }
    }

    /// Attaches a synchronous [`FieldRule`].
    pub fn add_rule(&mut self, rule: FieldRule) {
        self.rules.push(rule);
    }

    /// Attaches an asynchronous [`AsyncFieldRule`].
    pub fn add_async_rule(&mut self, rule: AsyncFieldRule) {
        self.async_rules.push(rule);
    }

    /// Returns the field registration name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the reactive value signal.
    #[must_use]
    pub fn value_signal(&self) -> Signal<String> {
        self.value.clone()
    }

    /// Returns the current field value.
    #[must_use]
    pub fn value(&self) -> String {
        self.value.get()
    }

    /// Returns the current error messages.
    #[must_use]
    pub fn errors(&self) -> Vec<String> {
        self.errors.get()
    }

    /// Returns the current warning messages.
    #[must_use]
    pub fn warnings(&self) -> Vec<String> {
        self.warnings.get()
    }

    /// Returns whether asynchronous validation is currently running for this field.
    #[must_use]
    pub fn is_validating(&self) -> bool {
        self.validating.get()
    }

    /// Returns whether IME composition is active (pausing `Change` validation triggers).
    #[must_use]
    pub fn is_composing(&self) -> bool {
        self.composing.get()
    }

    /// Updates IME composition state; ending composition triggers validation on the committed value.
    pub fn set_composing(&self, active: bool) {
        let was_composing = self.composing.get();
        self.composing.set(active);
        if was_composing && !active {
            let _ = self.validate_sync(ValidationTrigger::Change);
        }
    }

    /// Updates the field value and runs `Change`-triggered sync rules unless IME composition is active.
    pub fn set_value(&self, next: impl Into<String>) {
        self.value.set(next.into());
        self.touched.set(true);
        self.generation.fetch_add(1, Ordering::AcqRel);
        if !self.composing.get() {
            let _ = self.validate_sync(ValidationTrigger::Change);
        }
    }

    /// Marks the field as blurred and executes `Blur`-triggered rules.
    pub fn on_blur(&self) -> bool {
        self.touched.set(true);
        if self.composing.get() {
            return true;
        }
        self.validate_sync(ValidationTrigger::Blur)
    }

    /// Runs synchronous validation rules matching `trigger` (or all rules on `Submit`).
    /// Returns `true` when zero errors occurred (warnings are allowed).
    pub fn validate_sync(&self, trigger: ValidationTrigger) -> bool {
        let current = self.value.get();
        let mut errs = Vec::new();
        let mut warns = Vec::new();
        for rule in &self.rules {
            let should_run = trigger == ValidationTrigger::Submit || rule.trigger == trigger;
            if !should_run {
                continue;
            }
            if let Err(issue) = (rule.validate)(&current) {
                match issue.severity {
                    ValidationSeverity::Error => errs.push(issue.message),
                    ValidationSeverity::Warning => warns.push(issue.message),
                }
            }
        }
        let valid = errs.is_empty();
        self.errors.set(errs);
        self.warnings.set(warns);
        valid
    }

    /// Executes both synchronous and concurrent asynchronous rules, discarding stale generations.
    /// Returns `true` when zero errors were produced across all validators.
    pub fn validate_all_concurrent(&self) -> bool {
        let epoch = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
        let current = self.value.get();
        let mut errs = Vec::new();
        let mut warns = Vec::new();

        for rule in &self.rules {
            if let Err(issue) = (rule.validate)(&current) {
                match issue.severity {
                    ValidationSeverity::Error => errs.push(issue.message),
                    ValidationSeverity::Warning => warns.push(issue.message),
                }
            }
        }

        if !self.async_rules.is_empty() {
            self.validating.set(true);
            let handles: Vec<_> = self
                .async_rules
                .iter()
                .map(|rule| {
                    let validator = Arc::clone(&rule.validate);
                    let snapshot = current.clone();
                    thread::spawn(move || (validator)(snapshot))
                })
                .collect();

            for handle in handles {
                match handle.join() {
                    Ok(Err(issue)) => match issue.severity {
                        ValidationSeverity::Error => errs.push(issue.message),
                        ValidationSeverity::Warning => warns.push(issue.message),
                    },
                    Ok(Ok(())) => {}
                    Err(_) => errs.push(String::from("异步验证未能完成")),
                }
            }
            self.validating.set(false);
        }

        // Ignore stale writes if the user mutated the field while async validators ran.
        if self.generation.load(Ordering::Acquire) != epoch {
            return false;
        }
        let valid = errs.is_empty();
        self.errors.set(errs);
        self.warnings.set(warns);
        valid
    }

    /// Clears diagnostics and resets the field value to `initial`.
    pub fn reset(&self, initial: impl Into<String>) {
        self.generation.fetch_add(1, Ordering::AcqRel);
        self.value.set(initial.into());
        self.errors.set(Vec::new());
        self.warnings.set(Vec::new());
        self.validating.set(false);
        self.composing.set(false);
        self.touched.set(false);
    }
}

/// Aggregated form validation summary returned by [`FormModel::validate_all`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormValidationReport {
    errors: BTreeMap<String, Vec<String>>,
    warnings: BTreeMap<String, Vec<String>>,
}

impl FormValidationReport {
    /// Returns true if no field recorded an error.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.errors.is_empty()
    }

    /// Returns per-field error messages.
    #[must_use]
    pub const fn errors(&self) -> &BTreeMap<String, Vec<String>> {
        &self.errors
    }

    /// Returns per-field warning messages.
    #[must_use]
    pub const fn warnings(&self) -> &BTreeMap<String, Vec<String>> {
        &self.warnings
    }
}

/// Central form field registry coordinating validation and submission across multiple fields.
#[derive(Default)]
pub struct FormModel {
    fields: BTreeMap<String, Rc<FieldState>>,
}

impl FormModel {
    /// Creates an empty form registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a [`FieldState`] under its name and returns a shared handle.
    pub fn register(&mut self, field: FieldState) -> Rc<FieldState> {
        let name = field.name().to_owned();
        let rc = Rc::new(field);
        self.fields.insert(name, Rc::clone(&rc));
        rc
    }

    /// Looks up a registered field by name.
    #[must_use]
    pub fn field(&self, name: &str) -> Option<&Rc<FieldState>> {
        self.fields.get(name)
    }

    /// Validates all registered fields (including concurrent async rules) and aggregates diagnostics.
    #[must_use]
    pub fn validate_all(&self) -> FormValidationReport {
        #[cfg(feature = "logging")]
        apex::log::debug!(
            target: "apex.components.form",
            field_count = self.fields.len(),
            "validating all form fields"
        );
        let mut errors = BTreeMap::new();
        let mut warnings = BTreeMap::new();
        for (name, field) in &self.fields {
            let _ = field.validate_all_concurrent();
            let field_errs = field.errors();
            if !field_errs.is_empty() {
                errors.insert(name.clone(), field_errs);
            }
            let field_warns = field.warnings();
            if !field_warns.is_empty() {
                warnings.insert(name.clone(), field_warns);
            }
        }
        FormValidationReport { errors, warnings }
    }
}

/// Renders a labeled `FormItem` wrapping an input control with live error/warning message elements.
pub fn form_item(label: &str, field: &Rc<FieldState>, control: Element) -> Element {
    let mut children = vec![
        Element::text(label.to_owned()).foreground_token(ColorToken::Text),
        control,
    ];
    for err in field.errors() {
        children.push(
            Element::text(format!("Error: {err}"))
                .foreground_token(ColorToken::Danger)
                .with_role(crate::components::Role::Alert)
                .accessibility_label(format!("{label}: {err}")),
        );
    }
    for warn in field.warnings() {
        children.push(
            Element::text(format!("Warning: {warn}"))
                .foreground_token(ColorToken::Warning)
                .accessibility_label(format!("{label}: {warn}")),
        );
    }
    Element::column(children)
        .key(format!("form-item-{}", field.name()))
        .gap(4.0)
}

#[cfg(test)]
#[path = "form_tests.rs"]
mod tests;
