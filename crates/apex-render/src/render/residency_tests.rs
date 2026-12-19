use super::*;
use apex_base::core::PhysicalSize;
use apex_base::scene::BitmapFormat;

#[test]
fn completed_matching_eviction_respects_completion_predicate_limit_and_lru_order()
-> Result<(), Box<dyn std::error::Error>> {
    let mut cache = ResidencyCache::new(100);
    let bitmaps = (0..4)
        .map(|seed| {
            Bitmap::new(
                PhysicalSize::new(1, 1),
                BitmapFormat::Rgba8Srgb,
                vec![seed; 4],
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    for (index, bitmap) in bitmaps.iter().enumerate() {
        cache.ensure(bitmap, index as u64 + 1, || Ok(index))?;
    }
    cache.evict_completed_matching(4, 0, |_| true);
    assert_eq!(*cache.stats().resident_count(), 4);
    cache.evict_completed_matching(2, 10, |index| *index == 3);
    assert_eq!(*cache.stats().resident_count(), 4);
    cache.evict_completed_matching(4, 1, |_| true);
    assert!(cache.get(&bitmaps[0]).is_none());
    assert_eq!(*cache.stats().resident_bytes(), 12);
    assert_eq!(*cache.stats().evictions(), 1);
    assert_eq!(*cache.stats().deferred_count(), 0);
    cache.evict_completed_matching(3, 10, |index| index % 2 == 0);
    assert!(cache.get(&bitmaps[2]).is_none());
    assert!(cache.get(&bitmaps[1]).is_some());
    assert!(cache.get(&bitmaps[3]).is_some());
    Ok(())
}
