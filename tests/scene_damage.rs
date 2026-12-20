//! Damage region isolation, merging and frame reset.

extern crate apex as apex_base;
use apex_base::core::Rect;
use apex_base::scene::DamageTracker;

#[test]
fn damage_merges_overlapping_tiles_but_not_adjacent_tiles() -> Result<(), Box<dyn std::error::Error>>
{
    let first = Rect::from_xywh(2.0, 3.0, 3.0, 4.0).ok_or("first quad")?;
    let wide = Rect::from_xywh(3.0, 3.0, 26.0, 4.0).ok_or("wider quad")?;
    let neighbor = Rect::from_xywh(34.0, 2.0, 2.0, 2.0).ok_or("neighboring quad")?;
    let mut damage = DamageTracker::default();
    damage.record_change(None, None, 15.0);
    assert!(damage.rects().is_empty());
    damage.record_change(None, Some(first), f32::NAN);
    damage.record_change(Some(wide), None, -1.0);
    damage.record_change(None, Some(neighbor), 0.0);
    assert_eq!(
        damage
            .rects()
            .iter()
            .map(|rect| rect.edges())
            .collect::<Vec<_>>(),
        [[0.0, 0.0, 32.0, 16.0], [32.0, 0.0, 48.0, 16.0]]
    );
    damage.mark_full();
    damage.record_change(None, Some(first), 0.0);
    assert!(damage.is_full_redraw() && damage.rects().is_empty());
    damage.clear();
    assert!(!damage.is_full_redraw());
    damage.record_change(None, Some(first), 2.0);
    assert_eq!(
        damage.rects().first().map(|rect| rect.edges()),
        Some([-16.0, -16.0, 16.0, 16.0])
    );
    Ok(())
}
