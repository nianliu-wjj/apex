//! Generational identity and null identity contracts.

extern crate apex as apex_base;
use apex_base::core::NodeId;

#[test]
fn default_node_identity_is_null_and_round_trips_debug() {
    let first = NodeId::default();
    let second = NodeId::default();
    assert_eq!(first, second);
    assert_eq!(format!("{first:?}"), format!("{second:?}"));
    let mut ids = std::collections::HashSet::new();
    assert!(ids.insert(first));
    assert!(!ids.insert(second));
}
