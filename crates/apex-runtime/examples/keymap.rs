//! Registers window commands and demonstrates a two-key sequence and its replay.

use apex_runtime::{
    ActionId, ActionInfo, Backend, Color, Element, Key, KeyChord, KeyContext, Keymap,
    ModifiersState, Reactive, ViewHost, WindowOptions, run_view,
};

fn main() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let draft = graph.signal(String::new());
    let report = graph.signal(0_u32);
    let id = ActionId("demo.count");
    let mut keymap = Keymap::default();
    keymap.register(
        ActionInfo {
            id,
            title: "Count",
            description: "Count completed shortcuts",
            category: "Demo",
        },
        {
            let report = report.clone();
            move |_| report.set(report.get().saturating_add(1))
        },
    )?;
    let chords =
        ["j", "k"].map(|key| KeyChord::new(Key::Character(key.into()), ModifiersState::empty()));
    keymap.bind(KeyContext::TextInput, chords, id)?;
    let host = ViewHost::new(graph, move || {
        let value = draft.get();
        let draft = draft.clone();
        Element::column([
            Element::text("In the field: type J then K quickly, or wait after J."),
            Element::text_input("Draft", value, move |value| draft.set(value)),
            Element::text(format!("Action count: {}", report.get())),
        ])
        .padding(16.0)
        .gap(10.0)
    })
    .with_keymap(keymap);
    run_view(
        WindowOptions::new("Apex keymap", 440, 180),
        Backend::Software,
        Color::rgb(235, 241, 248),
        host,
    )
    .map_err(|error| anyhow::anyhow!("{error:#}"))?;
    Ok(())
}
