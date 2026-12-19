use apex::runtime::Rect;
use apex::runtime::dnd::{Accept, Activation, DragPayload, DragRegistry, DragSource, DropTarget};
use std::sync::Arc;

#[test]
fn registry_replaces_and_removes_entities_and_filters_acceptance()
-> Result<(), Box<dyn std::error::Error>> {
    let rect = Rect::from_xywh(0.0, 0.0, 10.0, 10.0).ok_or("rect")?;
    let source = DragSource::new(1, rect, DragPayload::new("card", "payload"))
        .with_handle(rect)
        .with_activation(Activation::Immediate);
    assert_eq!(
        (
            source.id(),
            source.bounds(),
            source.handle_bounds(),
            source.activation(),
            source.is_disabled()
        ),
        (1, rect, Some(rect), Activation::Immediate, false)
    );
    assert_eq!(
        (source.payload().kind(), source.payload().value()),
        ("card", "payload")
    );
    assert!(Accept::Any.matches(&source));
    assert!(Accept::Types(vec!["card".into()]).matches(&source));
    assert!(!Accept::Types(vec![]).matches(&source));
    assert!(Accept::Predicate(Arc::new(|source| source.id() == 1)).matches(&source));
    let mut registry = DragRegistry::default();
    registry.register_source(source.clone());
    registry.register_source(source.clone().with_disabled(true));
    assert!(registry.source(1).ok_or("source")?.is_disabled());
    registry
        .register_target(DropTarget::new(3, rect).with_accept(Accept::Types(vec!["card".into()])));
    registry.register_target(DropTarget::new(2, rect).with_disabled(true));
    assert_eq!(
        registry
            .targets_accepting(&source)
            .map(DropTarget::id)
            .collect::<Vec<_>>(),
        [3]
    );
    assert!(registry.target(2).ok_or("target")?.is_disabled());
    assert!(registry.unregister_target(3).is_some());
    assert!(registry.unregister_target(3).is_none());
    assert!(registry.unregister_source(1).is_some());
    assert!(registry.unregister_source(1).is_none());
    assert!(registry.source(1).is_none());
    assert!(registry.target(3).is_none());
    Ok(())
}
