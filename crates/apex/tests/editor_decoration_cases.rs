//! Decoration sorting, intersection, and removal after deleting annotated text.
use apex::editor::{Change, ChangeSet, Decoration, DecorationKind, DecorationSet, EditorError};

#[test]
fn decoration_ranges_sort_query_and_map() -> Result<(), EditorError> {
    let reversed = Decoration::new(8, 5, DecorationKind::Annotation, "note");
    assert_eq!(
        (
            reversed.start(),
            reversed.end(),
            reversed.kind(),
            reversed.tag()
        ),
        (5, 8, DecorationKind::Annotation, "note")
    );
    let set = DecorationSet::from_items(vec![
        reversed,
        Decoration::new(1, 3, DecorationKind::SearchMatch, "hit"),
    ]);
    assert_eq!(set.items()[0].start(), 1);
    assert_eq!(set.query_range(3, 5).len(), 0);
    assert_eq!(set.query_range(2, 6).len(), 2);
    let mapped = set.map(&ChangeSet::new(10, vec![Change::new(1, 3, "")?])?);
    assert_eq!(mapped.items().len(), 1);
    assert_eq!((mapped.items()[0].start(), mapped.items()[0].end()), (3, 6));
    assert!(DecorationSet::default().items().is_empty());
    Ok(())
}
