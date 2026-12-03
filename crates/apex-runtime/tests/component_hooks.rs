//! Retained component hooks, scoped values, lifecycle and typed slots/events.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use anyhow::{Context, ensure};
use apex_runtime::{
    Color, Cx, Element, Emit, HeadlessWindow, NodeId, PhysicalSize, Props, Reactive, Signal, Slot,
    Ui, UiError, ViewHost, component, view,
};

const SIZE: PhysicalSize = PhysicalSize {
    width: 260,
    height: 110,
};

type LifecycleLog = Rc<RefCell<Vec<(&'static str, &'static str)>>>;

#[derive(Clone, Props)]
struct CounterProps {
    name: &'static str,
    emit: Emit<u32>,
    footer: Slot<&'static str>,
    log: LifecycleLog,
}

#[component]
fn Counter(props: CounterProps, mut cx: Cx<'_>) -> Result<Element, UiError> {
    let count = cx.use_signal(0_u32)?;
    let doubled = cx.use_computed({
        let count = count.clone();
        move || count.get() * 2
    })?;
    let CounterProps {
        name,
        emit,
        footer,
        log,
    } = props;
    let log_mount = Rc::clone(&log);
    cx.on_mount(move || log_mount.borrow_mut().push(("mount", name)));
    let log_update = Rc::clone(&log);
    cx.on_update(move || log_update.borrow_mut().push(("update", name)));
    cx.on_unmount(move || log.borrow_mut().push(("unmount", name)));
    let prefix = cx.inject::<&'static str>().map_or("?", |value| *value);
    let label = format!("{prefix} {name}: {}", doubled.get()?);
    Ok(view! {
        Row {
            Button(on_click: move || {
                count.update(|n| *n += 1);
                emit.emit(count.get());
            }) { { label } }
            { footer.render(name) }
        }
    })
}

#[derive(Clone, Props)]
struct ListProps {
    counter: CounterProps,
    order: Signal<Vec<&'static str>>,
    builds: Rc<Cell<usize>>,
}

#[component]
fn List(props: ListProps, mut cx: Cx<'_>) -> Element {
    props.builds.set(props.builds.get() + 1);
    cx.provide("row");
    view! {
        Column {
            for name in props.order.get() {
                { Counter(CounterProps { name, ..props.counter.clone() }).key(name) }
            }
        }
    }
}

#[test]
fn keyed_hooks_survive_reorder_and_rerender_only_their_component() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let order = graph.signal(vec!["alpha", "beta"]);
    let builds = Rc::new(Cell::new(0));
    let value = Rc::new(Cell::new(0));
    let log = Rc::new(RefCell::new(Vec::new()));
    let props = ListProps {
        order: order.clone(),
        builds: Rc::clone(&builds),
        counter: CounterProps {
            name: "",
            emit: Emit::new({
                let value = Rc::clone(&value);
                move |count| value.set(count)
            }),
            footer: Slot::new(|name| Element::text(format!("details: {name}"))),
            log: Rc::clone(&log),
        },
    };
    let mut host = ViewHost::new(graph.clone(), move || List(props.clone()));
    let mut window = HeadlessWindow::new(SIZE, Color::rgb(240, 243, 247));
    let sync = |host: &mut ViewHost, window: &mut HeadlessWindow| {
        window.update_scene(|scene| host.sync(scene, SIZE, 1.0))
    };
    sync(&mut host, &mut window)?;
    ensure!(window.render()?);
    let ui = host.ui().context("UI did not mount")?;
    let root = first(ui, ui.view().context("no list wrapper")?)?;
    let &[alpha, beta] = ui.children(root).context("no list children")? else {
        anyhow::bail!("expected two keyed counters");
    };
    let row = first(ui, alpha)?;
    let &[button, footer] = ui.children(row).context("no counter row")? else {
        anyhow::bail!("expected a button and its slot");
    };
    assert_eq!(ui.label(button), Some("row alpha: 0"));
    assert_eq!(ui.label(footer), Some("details: alpha"));
    assert!(ui.activate(button));
    sync(&mut host, &mut window)?;
    assert_eq!(
        host.ui().and_then(|ui| ui.label(button)),
        Some("row alpha: 2")
    );
    assert_eq!(value.get(), 1);
    assert_eq!(builds.get(), 1);
    assert_eq!(
        &*log.borrow(),
        &[("mount", "alpha"), ("mount", "beta"), ("update", "alpha")]
    );
    ensure!(window.render()?);
    sync(&mut host, &mut window)?;
    assert!(!window.render()?);
    order.set(vec!["beta", "alpha"]);
    sync(&mut host, &mut window)?;
    let ui = host.ui().context("UI disappeared")?;
    assert_eq!(ui.children(root), Some([beta, alpha].as_slice()));
    assert_eq!(first(ui, first(ui, alpha)?)?, button);
    assert_eq!(ui.label(button), Some("row alpha: 2"));
    order.set(vec!["beta"]);
    sync(&mut host, &mut window)?;
    assert_eq!(
        log.borrow()
            .iter()
            .filter(|entry| **entry == ("unmount", "alpha"))
            .count(),
        1
    );
    window.update_scene(|scene| host.unmount(scene))?;
    assert_eq!(log.borrow().last(), Some(&("unmount", "beta")));
    order.set(vec!["alpha"]);
    assert_eq!(graph.flush(16).ran, 0);
    Ok(())
}

#[test]
fn hooks_cannot_be_removed_conditionally() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let condition = graph.signal(true);
    let mut host = ViewHost::new(graph, {
        let condition = condition.clone();
        move || {
            Element::component({
                let condition = condition.clone();
                move |mut cx| {
                    if condition.get() {
                        cx.use_signal(0_u32)?;
                    }
                    Ok(Element::text("Apex"))
                }
            })
        }
    });
    let mut window = HeadlessWindow::new(SIZE, Color::rgb(0, 0, 0));
    window.update_scene(|scene| host.sync(scene, SIZE, 1.0))?;
    condition.set(false);
    assert!(matches!(
        window.update_scene(|scene| host.sync(scene, SIZE, 1.0)),
        Err(UiError::HookOrder(0))
    ));
    Ok(())
}

fn first(ui: &Ui, node: NodeId) -> anyhow::Result<NodeId> {
    ui.children(node)
        .and_then(|children| children.first().copied())
        .context("missing expected child")
}
