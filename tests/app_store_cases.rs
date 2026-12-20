//! Store selectors, mutation hooks, registry misses, and typed lookup.
use apex::app::{Store, StorePlugin, StoreRegistry};
use apex::reactive::Reactive;
use std::{cell::RefCell, rc::Rc};

struct Hook(Rc<RefCell<Vec<String>>>);
impl StorePlugin for Hook {
    fn id(&self) -> &str {
        "hook"
    }
    fn on_mutation(&self, name: &str, action: &str) {
        self.0.borrow_mut().push(format!("{name}:{action}"));
    }
}

#[test]
fn selectors_and_plugins_share_the_original_reactive_graph()
-> Result<(), Box<dyn std::error::Error>> {
    let graph = Reactive::default();
    let events = Rc::new(RefCell::new(Vec::new()));
    let hook = Rc::new(Hook(events.clone()));
    assert_eq!(hook.id(), "hook");
    let mut store = Store::new(graph, "counter", 1u32);
    store.add_plugin(hook);
    let double = store.select(|value| value * 2);
    assert_eq!(double.get()?, 2);
    store.mutate("increment", |value| *value += 1);
    assert_eq!((store.get(), double.get()?), (2, 4));
    assert_eq!(&*events.borrow(), &vec!["counter:increment"]);
    let mut registry = StoreRegistry::new();
    assert!(registry.get::<u32>("counter").is_none());
    registry.register(Rc::new(store));
    assert_eq!(registry.get::<u32>("counter").ok_or("store")?.get(), 2);
    assert!(registry.get::<String>("counter").is_none());
    Ok(())
}
