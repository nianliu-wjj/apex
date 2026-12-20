//! Stale asynchronous completions must not overwrite current diagnostics.

use super::*;

#[test]
fn stale_async_generation_does_not_publish_outdated_diagnostics() {
    let graph = Reactive::default();
    let mut field = FieldState::new(&graph, "name", "old");
    field.errors.set(vec![String::from("current error")]);
    let generation = Arc::clone(&field.generation);
    field.add_async_rule(AsyncFieldRule::new(ValidationTrigger::Submit, move |_| {
        generation.fetch_add(1, Ordering::AcqRel);
        Err(ValidationIssue::error("stale error"))
    }));
    assert!(!field.validate_all_concurrent());
    assert_eq!(field.errors(), ["current error"]);
    assert!(!field.is_validating());
}

#[test]
#[allow(
    clippy::panic,
    reason = "verify that failed validation workers block submission"
)]
fn panicking_async_validator_blocks_submission_and_preserves_other_diagnostics() {
    let graph = Reactive::default();
    let mut field = FieldState::new(&graph, "name", "value");
    field.add_rule(FieldRule::new(ValidationTrigger::Submit, |_| {
        Err(ValidationIssue::warning("advisory"))
    }));
    field.add_async_rule(AsyncFieldRule::new(ValidationTrigger::Submit, |_| {
        std::panic::panic_any("validator failed")
    }));
    assert!(!field.validate_all_concurrent());
    assert_eq!(field.errors(), ["异步验证未能完成"]);
    assert_eq!(field.warnings(), ["advisory"]);
    assert!(!field.is_validating());
}
