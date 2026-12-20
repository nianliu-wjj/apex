//! Try clicking or dragging the routed button while observing the event phases.

use apex::runtime::{
    Backend, Color, PointerEvent, PointerInput, Reactive, ViewHost, WindowOptions, run_view, view,
};

fn main() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let locked = graph.signal(false);
    let count = graph.signal(0_u32);
    let host = ViewHost::new(graph, move || {
        let (lock, clicks, toggle) = (locked.clone(), count.clone(), locked.clone());
        view! {
            Column(gap: 8, padding: 14) {
                Text { { format!("Activations: {}", count.get()) } }
                Column(on_capture: move |event: &mut PointerEvent| {
                    trace("capture", event);
                    if lock.get() { event.prevent_default(); }
                }, on_bubble: |event| trace("bubble", event)) {
                    Button(on_click: move || clicks.set(clicks.get().saturating_add(1)), on_pointer: |event| trace("target", event)) { "Routed button" }
                }
                Button(on_click: move || toggle.set(!toggle.get())) {
                    { if locked.get() { "Allow pointer defaults" } else { "Prevent pointer defaults" } }
                }
            }
        }
    });
    let _ = apex::log::init(apex::log::Config::new().with_level(apex::log::Level::Info));
    run_view(
        WindowOptions::new("Apex · Pointer routing", 340, 180),
        Backend::Software,
        Color::rgb(235, 241, 248),
        host,
    )
    .map_err(|error| anyhow::anyhow!("{error:#}"))?;
    Ok(())
}

fn trace(phase: &str, event: &PointerEvent) {
    if event.input() != PointerInput::Move || event.position().is_none() {
        apex::log::info!(
            target: "apex.example.input_routing",
            phase = phase,
            input = ?event.input(),
            target = ?event.target(),
            current = ?event.current_target(),
            position = ?event.position(),
            "Routed pointer input"
        );
    }
}
