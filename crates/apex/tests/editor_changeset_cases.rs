//! Edit validation, position affinity, composition, and inverse contracts.
use apex::editor::{Change, ChangeSet, EditorError, MapAssoc, Rope};

#[test]
fn invalid_edits_and_document_mismatches_are_rejected() -> Result<(), EditorError> {
    assert!(Change::new(2, 1, "").is_err());
    assert!(ChangeSet::new(3, vec![Change::new(2, 4, "")?]).is_err());
    assert!(ChangeSet::new(3, vec![Change::new(1, 3, "")?, Change::new(2, 2, "")?]).is_err());
    let edits = ChangeSet::new(3, vec![Change::new(1, 2, "xy")?])?;
    assert_eq!((edits.old_len(), edits.new_len()), (3, 4));
    let change = &edits.changes()[0];
    assert_eq!(
        (
            change.start(),
            change.end(),
            change.deleted_len(),
            change.insert()
        ),
        (1, 2, 1, "xy")
    );
    assert!(edits.apply(&Rope::default()).is_err());
    assert!(edits.invert(&Rope::default()).is_err());
    assert!(
        edits
            .compose(&ChangeSet::empty(99), &Rope::from_str("abc"))
            .is_err()
    );
    let bad_utf8 = ChangeSet::new(3, vec![Change::new(1, 2, "x")?])?;
    assert!(bad_utf8.apply(&Rope::from_str("中")).is_err());
    assert!(bad_utf8.invert(&Rope::from_str("中")).is_err());
    Ok(())
}

#[test]
fn affinities_and_composition_restore_exact_text() -> Result<(), EditorError> {
    let doc = Rope::from_str("abcdef");
    let insertion = ChangeSet::new(6, vec![Change::new(2, 2, "XY")?])?;
    assert_eq!(insertion.map_pos(1, MapAssoc::After), 1);
    assert_eq!(insertion.map_pos(2, MapAssoc::Before), 2);
    assert_eq!(insertion.map_pos(2, MapAssoc::After), 4);
    assert_eq!(insertion.map_pos(6, MapAssoc::After), 8);
    let second = ChangeSet::new(8, vec![Change::new(4, 6, "Z")?])?;
    assert_eq!(second.map_pos(5, MapAssoc::Before), 4);
    assert_eq!(second.map_pos(5, MapAssoc::After), 5);
    let composed = insertion.compose(&second, &doc)?;
    let final_doc = second.apply(&insertion.apply(&doc)?)?;
    assert_eq!(composed.apply(&doc)?, final_doc);
    assert_eq!(composed.invert(&doc)?.apply(&final_doc)?, doc);
    assert_eq!(ChangeSet::empty(6).compose(&insertion, &doc)?, insertion);
    assert_eq!(insertion.compose(&ChangeSet::empty(8), &doc)?, insertion);
    Ok(())
}
