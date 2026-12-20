//! Stable-key measurement reuse and empty source transitions.

use apex::r#virtual::{KeyedAnchor, SizeTable};

#[test]
fn remapping_reuses_only_known_measurements() -> Result<(), Box<dyn std::error::Error>> {
    let mut old = SizeTable::new(2, 10.0)?;
    old.measure(1, 15.0)?;
    let anchor = KeyedAnchor::capture(&old, &["a", "b"], 12.0).ok_or("anchor")?;
    assert_eq!(anchor.key(), &"b");
    assert_eq!(anchor.within(), 2.0);
    let remapped =
        KeyedAnchor::remap_sizes(&old, &["a", "b"], &["b", "new", "a"], 7.0).ok_or("remapping")?;
    assert_eq!(remapped.offset_of(1), Some(15.0));
    assert_eq!(remapped.offset_of(2), Some(22.0));
    assert_eq!(
        anchor.resolve_offset(&remapped, &["b", "new", "a"]),
        Some(2.0)
    );
    assert_eq!(
        anchor.resolve_offset(&SizeTable::new(0, 1.0)?, &["b"]),
        Some(0.0)
    );
    assert!(KeyedAnchor::<&str>::capture(&old, &[], 0.0).is_none());
    assert!(
        KeyedAnchor::<&str>::remap_sizes(&old, &[], &[], 1.0)
            .ok_or("empty")?
            .is_empty()
    );
    Ok(())
}
