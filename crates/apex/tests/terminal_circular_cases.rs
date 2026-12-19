//! Ring capacity, eviction ordering, wraparound, and reuse after clearing.
use apex::terminal::CircularList;

#[test]
fn ring_eviction_clear_and_disabled_retention() {
    let mut disabled = CircularList::with_capacity(0);
    assert_eq!(disabled.push(7), Some(7));
    assert!(disabled.is_empty());
    assert_eq!(disabled.get(0), None);
    let mut ring = CircularList::with_capacity(2);
    assert_eq!(ring.capacity(), 2);
    assert_eq!(ring.push(1), None);
    assert_eq!(ring.push(2), None);
    assert_eq!(ring.push(3), Some(1));
    assert_eq!(ring.push(4), Some(2));
    assert_eq!(
        (ring.len(), ring.get(0), ring.get(1), ring.get(2)),
        (2, Some(&3), Some(&4), None)
    );
    ring.clear();
    assert!(ring.is_empty());
    assert_eq!(ring.push(5), None);
    assert_eq!(ring.get(0), Some(&5));
}
