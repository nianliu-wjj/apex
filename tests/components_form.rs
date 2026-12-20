//! Field triggers, reset, registry replacement, and asynchronous diagnostics.

use apex::components::{
    AsyncFieldRule, Element, FieldRule, FieldState, FormModel, ValidationIssue, ValidationSeverity,
    ValidationTrigger, form_item,
};
use apex::reactive::Reactive;

#[test]
fn triggers_filter_rules_and_submit_collects_all_severities() {
    let graph = Reactive::default();
    let mut field = FieldState::new(&graph, "name", "initial");
    let change = FieldRule::new(ValidationTrigger::Change, |_| {
        Err(ValidationIssue::error("change"))
    });
    assert_eq!(change.trigger(), ValidationTrigger::Change);
    field.add_rule(change);
    field.add_rule(FieldRule::new(ValidationTrigger::Blur, |_| {
        Err(ValidationIssue::warning("blur"))
    }));
    field.add_rule(FieldRule::new(ValidationTrigger::Submit, |_| {
        Err(ValidationIssue::error("submit"))
    }));
    assert_eq!(field.name(), "name");
    assert_eq!(field.value_signal().get(), "initial");
    assert!(!field.is_composing() && !field.is_validating());
    field.set_value("changed");
    assert_eq!(field.errors(), ["change"]);
    assert!(field.warnings().is_empty());
    assert!(field.on_blur());
    assert!(field.errors().is_empty());
    assert_eq!(field.warnings(), ["blur"]);
    assert!(!field.validate_sync(ValidationTrigger::Submit));
    assert_eq!(field.errors(), ["change", "submit"]);
    assert_eq!(field.warnings(), ["blur"]);
    field.set_composing(true);
    assert!(field.on_blur());
    assert!(field.is_composing());
    field.reset("reset");
    assert_eq!(field.value(), "reset");
    assert!(!field.is_composing());
    assert!(field.errors().is_empty() && field.warnings().is_empty());
    let issue = ValidationIssue::warning("advisory");
    assert_eq!(issue.severity(), ValidationSeverity::Warning);
    assert_eq!(issue.message(), "advisory");
}

#[test]
fn concurrent_rules_and_registry_aggregate_errors_and_warnings() {
    let graph = Reactive::default();
    let mut form = FormModel::default();
    assert!(form.validate_all().is_valid());
    assert!(form.field("missing").is_none());
    let mut field = FieldState::new(&graph, "name", "Ada");
    let rule = AsyncFieldRule::new(ValidationTrigger::Blur, |value| {
        assert_eq!(value, "Ada");
        Err(ValidationIssue::warning("async warning"))
    });
    assert_eq!(rule.trigger(), ValidationTrigger::Blur);
    field.add_async_rule(rule);
    field.add_async_rule(AsyncFieldRule::new(ValidationTrigger::Submit, |_| {
        Err(ValidationIssue::error("async error"))
    }));
    field.add_async_rule(AsyncFieldRule::new(ValidationTrigger::Change, |_| Ok(())));
    field.add_rule(FieldRule::new(ValidationTrigger::Change, |_| {
        Err(ValidationIssue::warning("sync warning"))
    }));
    let registered = form.register(field);
    let report = form.validate_all();
    assert!(!report.is_valid());
    assert_eq!(
        report.errors().get("name").map(Vec::as_slice),
        Some([String::from("async error")].as_slice())
    );
    assert_eq!(
        report.warnings().get("name").map(Vec::as_slice),
        Some([String::from("sync warning"), String::from("async warning")].as_slice())
    );
    assert!(!registered.is_validating());
    let _view = form_item("Name", &registered, Element::text("Ada"));
    let replacement = form.register(FieldState::new(&graph, "name", "Grace"));
    assert!(
        form.field("name")
            .is_some_and(|field| std::rc::Rc::ptr_eq(field, &replacement))
    );
    assert!(form.validate_all().is_valid());
    assert_eq!(registered.value(), "Ada");
}
