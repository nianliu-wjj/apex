//! Generational identities shared across scene, layout and input.

slotmap::new_key_type! {
    /// A generational identity scoped to the scene that issued it.
    pub struct NodeId;
}
