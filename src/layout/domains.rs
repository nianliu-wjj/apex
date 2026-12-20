//! Isolated layout domains (GAP-ANALYSIS-V2 §6 & §14.2): scroll viewports, overlays, and
//! data grids act as independent layout roots governed by `DirtyBoundary` so local mutations
//! relayout only the affected domain instead of the full application tree.

use std::collections::{BTreeSet, HashMap};

use apex::core::NodeId;

use crate::layout::Style;

/// Semantic kind of an isolated layout domain root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayoutDomainKind {
    /// Application root viewport.
    Root,
    /// Scrollable container / virtual list viewport with definite bounds.
    ScrollViewport,
    /// Floating dialog / popover / drawer overlay surface.
    Overlay,
    /// High-density DataGrid / VirtualTable container.
    DataGrid,
}

/// Metadata tracked for one registered layout domain root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutDomain {
    root: NodeId,
    kind: LayoutDomainKind,
    relayout_boundary: bool,
    repaint_boundary: bool,
    dirty: bool,
    last_pass_nodes: usize,
}

impl LayoutDomain {
    /// Root node identity of this domain.
    #[must_use]
    pub const fn root(self) -> NodeId {
        self.root
    }

    /// Semantic domain kind.
    #[must_use]
    pub const fn kind(self) -> LayoutDomainKind {
        self.kind
    }

    /// Whether layout invalidations stop at this domain root.
    #[must_use]
    pub const fn is_relayout_boundary(self) -> bool {
        self.relayout_boundary
    }

    /// Whether paint invalidations isolate inside this domain root.
    #[must_use]
    pub const fn is_repaint_boundary(self) -> bool {
        self.repaint_boundary
    }

    /// Whether this domain currently requires relayout.
    #[must_use]
    pub const fn is_dirty(self) -> bool {
        self.dirty
    }

    /// Node count processed during this domain's last relayout pass.
    #[must_use]
    pub const fn last_pass_nodes(self) -> usize {
        self.last_pass_nodes
    }
}

/// Returns `true` when `style` declares definite non-auto sizes on both width and height,
/// guaranteeing child mutations cannot change the outer box dimensions of a relayout boundary.
#[must_use]
pub fn has_definite_box(style: &Style) -> bool {
    !style.size.width.is_auto() && !style.size.height.is_auto()
}

/// Tracks independent layout domains (`ScrollViewport`, `Overlay`, `DataGrid`, `Root`) and
/// routes node invalidations to the nearest enclosing dirty domain without waking sibling domains.
#[derive(Debug, Default)]
pub struct LayoutDomainManager {
    domains: HashMap<NodeId, LayoutDomain>,
    dirty_roots: BTreeSet<NodeId>,
}

impl LayoutDomainManager {
    /// Creates an empty layout domain registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers `root` as an isolated layout domain.
    pub fn register_domain(
        &mut self,
        root: NodeId,
        kind: LayoutDomainKind,
        relayout_boundary: bool,
        repaint_boundary: bool,
    ) {
        self.domains.insert(
            root,
            LayoutDomain {
                root,
                kind,
                relayout_boundary,
                repaint_boundary,
                dirty: true,
                last_pass_nodes: 0,
            },
        );
        self.dirty_roots.insert(root);
    }

    /// Unregisters a removed layout domain root.
    pub fn unregister_domain(&mut self, root: NodeId) {
        self.domains.remove(&root);
        self.dirty_roots.remove(&root);
    }

    /// Marks the nearest enclosing relayout domain of `node` as dirty by walking ancestors via
    /// `parent_of`. Returns the dirty domain root if found.
    pub fn mark_node_dirty(
        &mut self,
        node: NodeId,
        mut parent_of: impl FnMut(NodeId) -> Option<NodeId>,
    ) -> Option<NodeId> {
        let mut cursor = parent_of(node);
        while let Some(ancestor) = cursor {
            if let Some(domain) = self.domains.get_mut(&ancestor)
                && domain.relayout_boundary
            {
                domain.dirty = true;
                self.dirty_roots.insert(ancestor);
                return Some(ancestor);
            }
            cursor = parent_of(ancestor);
        }
        if let Some(domain) = self.domains.get_mut(&node) {
            domain.dirty = true;
            self.dirty_roots.insert(node);
            return Some(node);
        }
        None
    }

    /// Marks a specific domain clean after its layout pass completes, recording visited node count.
    pub fn mark_domain_clean(&mut self, root: NodeId, pass_nodes: usize) {
        if let Some(domain) = self.domains.get_mut(&root) {
            domain.dirty = false;
            domain.last_pass_nodes = pass_nodes;
        }
        self.dirty_roots.remove(&root);
    }

    /// Clears dirty flags across all domains (e.g., after a full-tree relayout).
    pub fn clear_all_dirty(&mut self) {
        for domain in self.domains.values_mut() {
            domain.dirty = false;
        }
        self.dirty_roots.clear();
    }

    /// Currently dirty domain root identities.
    #[must_use]
    pub fn dirty_domains(&self) -> Vec<NodeId> {
        self.dirty_roots.iter().copied().collect()
    }

    /// Looks up metadata for a registered domain root.
    #[must_use]
    pub fn domain(&self, root: NodeId) -> Option<LayoutDomain> {
        self.domains.get(&root).copied()
    }

    /// Total number of registered domains.
    #[must_use]
    pub fn len(&self) -> usize {
        self.domains.len()
    }

    /// Returns whether no domains are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.domains.is_empty()
    }
}
