use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use slotmap::{SlotMap, new_key_type};

use crate::reactive::EffectPriority;

new_key_type! { pub(crate) struct Id; }

#[derive(Default)]
pub(crate) struct Shared {
    graph: RefCell<Graph>,
    pub(crate) batching: Cell<bool>,
    pub(crate) flushing: Cell<bool>,
    /// `untrack` 嵌套深度。> 0 时 `track` 直接返回，读取不建立依赖边。
    pub(crate) untracking: Cell<u32>,
}

// shortcut: per-node edge sets until reactive workloads justify a packed, index-based edge arena.
#[derive(Default)]
struct Graph {
    nodes: SlotMap<Id, Node>,
    active: Vec<Id>,
    effects: BTreeMap<(EffectPriority, usize, u64), Id>,
    ticket: u64,
}

#[derive(Default)]
struct Node {
    dirty: bool,
    evaluating: bool,
    depth: usize,
    inputs: BTreeSet<Id>,
    readers: BTreeSet<Id>,
    effect: Option<(EffectPriority, Rc<dyn Fn()>)>,
    pending: Option<(EffectPriority, usize, u64)>,
}

impl Shared {
    pub(crate) fn insert(
        &self,
        dirty: bool,
        depth: usize,
        effect: Option<(EffectPriority, Rc<dyn Fn()>)>,
    ) -> Id {
        let mut graph = self.graph.borrow_mut();
        let id = graph.nodes.insert(Node {
            dirty,
            depth,
            effect,
            ..Node::default()
        });
        graph.enqueue(id);
        id
    }

    pub(crate) fn track(&self, input: Id) {
        // 处于 `untrack` 作用域内：读取不登记依赖，避免副作用回调意外订阅输入。
        if self.untracking.get() > 0 {
            return;
        }
        let mut graph = self.graph.borrow_mut();
        let Some(reader) = graph.active.last().copied() else {
            return;
        };
        if reader == input || !graph.nodes.contains_key(input) {
            return;
        }
        if let Some(node) = graph.nodes.get_mut(reader)
            && node.inputs.insert(input)
            && let Some(source) = graph.nodes.get_mut(input)
        {
            source.readers.insert(reader);
        }
    }

    pub(crate) fn invalidate(&self, input: Id) {
        let mut graph = self.graph.borrow_mut();
        let Some(source) = graph.nodes.get(input) else {
            return;
        };
        let mut stack: Vec<_> = source.readers.iter().rev().copied().collect();
        while let Some(id) = stack.pop() {
            let Some(node) = graph.nodes.get_mut(id) else {
                continue;
            };
            if std::mem::replace(&mut node.dirty, true) {
                continue;
            }
            stack.extend(node.readers.iter().rev().copied());
            graph.enqueue(id);
        }
    }

    pub(crate) fn remove(&self, id: Id) {
        let node = {
            let mut graph = self.graph.borrow_mut();
            let Some(node) = graph.nodes.remove(id) else {
                return;
            };
            graph.unlink_inputs(id, &node.inputs);
            for reader in &node.readers {
                if let Some(reader) = graph.nodes.get_mut(*reader) {
                    reader.inputs.remove(&id);
                }
            }
            if let Some(key) = node.pending {
                graph.effects.remove(&key);
            }
            node
        };
        // Captured values can remove other nodes when their final handles are dropped.
        drop(node);
    }

    pub(crate) fn status(&self, id: Id) -> Option<(bool, bool)> {
        self.graph
            .borrow()
            .nodes
            .get(id)
            .map(|node| (node.dirty, node.evaluating))
    }

    pub(crate) fn begin(&self, id: Id) -> Option<Evaluation<'_>> {
        let mut graph = self.graph.borrow_mut();
        let node = graph.nodes.get_mut(id)?;
        node.dirty = false;
        node.evaluating = true;
        let inputs = std::mem::take(&mut node.inputs);
        graph.unlink_inputs(id, &inputs);
        graph.active.push(id);
        Some(Evaluation {
            shared: self,
            id,
            finished: false,
        })
    }

    pub(crate) fn next(&self) -> Option<(Id, Rc<dyn Fn()>)> {
        let mut graph = self.graph.borrow_mut();
        let (_, id) = graph.effects.pop_first()?;
        let node = graph.nodes.get_mut(id)?;
        node.pending = None;
        let (_, callback) = node.effect.as_ref()?;
        Some((id, Rc::clone(callback)))
    }

    pub(crate) fn pending(&self) -> bool {
        !self.graph.borrow().effects.is_empty()
    }
}

impl Graph {
    fn enqueue(&mut self, id: Id) {
        if let Some(node) = self.nodes.get_mut(id)
            && let Some((priority, _)) = node.effect.as_ref()
            && node.pending.is_none()
        {
            let key = (*priority, node.depth, self.ticket);
            self.ticket = self.ticket.wrapping_add(1);
            node.pending = Some(key);
            self.effects.insert(key, id);
        }
    }

    fn unlink_inputs(&mut self, id: Id, inputs: &BTreeSet<Id>) {
        for input in inputs {
            if let Some(source) = self.nodes.get_mut(*input) {
                source.readers.remove(&id);
            }
        }
    }
}

pub(crate) struct Evaluation<'a> {
    shared: &'a Shared,
    id: Id,
    finished: bool,
}

impl Evaluation<'_> {
    pub(crate) fn finish(mut self) {
        self.finished = true;
    }
}

impl Drop for Evaluation<'_> {
    fn drop(&mut self) {
        let mut graph = self.shared.graph.borrow_mut();
        graph.active.pop();
        if let Some(node) = graph.nodes.get_mut(self.id) {
            node.evaluating = false;
            node.dirty |= !self.finished && node.effect.is_none();
        }
    }
}
