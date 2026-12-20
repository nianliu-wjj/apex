//! View construction, deferred work, failure recovery and unmounted ownership.

use apex::runtime::{Element, Keymap, PhysicalSize, Reactive, Scene, UiError, ViewHost};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

const SIZE: PhysicalSize = PhysicalSize::new(160, 80);

#[test]
fn unmount_before_mount_cancels_queued_and_built_views() -> anyhow::Result<()> {
    for flush_first in [false, true] {
        let graph = Reactive::default();
        let value = graph.signal(0);
        let builds = Rc::new(Cell::new(0));
        let host = ViewHost::new(graph.clone(), {
            let value = value.clone();
            let builds = Rc::clone(&builds);
            move || {
                builds.set(builds.get() + 1);
                Element::text(value.get().to_string())
            }
        })
        .with_keymap(Keymap::default());
        assert!(host.has_pending_work());
        assert!(host.ui().is_none());
        if flush_first {
            assert_eq!(*graph.flush(1).ran(), 1);
            assert!(host.has_pending_work());
        }
        let mut scene = Scene::default();
        let revision = scene.revision();
        host.unmount(&mut scene)?;
        assert_eq!(scene.revision(), revision);
        assert!(!graph.has_pending());
        value.set(1);
        assert!(!graph.has_pending());
        assert_eq!(builds.get(), usize::from(flush_first));
    }
    Ok(())
}

#[test]
fn callback_limit_returns_error_after_partial_commit_and_next_turn_finishes() -> anyhow::Result<()>
{
    let graph = Reactive::default();
    let owner = apex::reactive::Owner::default();
    let runs = Rc::new(Cell::new(0));
    for _ in 0..4097 {
        let runs = Rc::clone(&runs);
        graph.effect_at(&owner, apex::reactive::EffectPriority::Idle, move || {
            runs.set(runs.get() + 1);
        });
    }
    let mut host = ViewHost::new(graph, || Element::text("mounted"));
    let mut scene = Scene::default();
    assert!(matches!(
        host.sync(&mut scene, SIZE, 1.0),
        Err(UiError::EffectBudget)
    ));
    assert!(host.has_pending_work());
    assert!(host.ui().and_then(|ui| ui.view()).is_some());
    assert_eq!(runs.get(), 4095);
    host.sync(&mut scene, SIZE, 1.0)?;
    assert_eq!(runs.get(), 4097);
    assert!(!host.has_pending_work());
    host.unmount(&mut scene)?;
    Ok(())
}

#[test]
fn invalid_authored_view_and_scale_propagate_errors_and_later_sync_recovers() -> anyhow::Result<()>
{
    let graph = Reactive::default();
    let invalid = graph.signal(true);
    let mut host = ViewHost::new(graph, {
        let invalid = invalid.clone();
        move || {
            Element::text_input(
                "Field",
                if invalid.get() { "bad\nvalue" } else { "valid" },
                |_| {},
            )
            .key("field")
        }
    });
    let mut scene = Scene::default();
    assert!(matches!(
        host.sync(&mut scene, SIZE, 1.0),
        Err(UiError::TextInputValue)
    ));
    assert!(host.ui().is_some());
    assert!(host.ui().and_then(|ui| ui.view()).is_none());
    invalid.set(false);
    host.sync(&mut scene, SIZE, 1.0)?;
    let id = host
        .ui()
        .and_then(|ui| ui.find_by_key("field"))
        .ok_or_else(|| anyhow::anyhow!("field"))?;
    for scale in [0.0, -1.0, f64::INFINITY, f64::NAN] {
        assert!(matches!(
            host.sync_budgeted(&mut scene, SIZE, scale, 64, Duration::MAX),
            Err(UiError::Scale(_))
        ));
        assert_eq!(host.ui().and_then(|ui| ui.input_value(id)), Some("valid"));
    }
    host.sync(&mut scene, SIZE, 2.0)?;
    assert!(!host.has_pending_work());
    host.unmount(&mut scene)?;
    Ok(())
}
