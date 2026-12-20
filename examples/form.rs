//! A controlled form with Unicode editing and native IME composition.

use apex::runtime::{
    Backend, Color, ColorToken, Cx, Element, Reactive, Theme, UiError, ViewHost, WindowOptions,
    component, run_view, view,
};

#[component]
fn ContactForm(mut cx: Cx<'_>) -> Result<Element, UiError> {
    let name = cx.use_signal(String::new())?;
    let saved = cx.use_signal(None::<String>)?;
    let dark = cx.use_signal(false)?;
    let theme = if dark.get() {
        Theme::DARK
    } else {
        Theme::LIGHT
    };
    let draft = name.get();
    let invalid = draft.trim().is_empty();
    let feedback = saved.get().map_or_else(
        || String::from("No name saved"),
        |name| format!("Saved: {name}"),
    );
    Ok(view! {
        Column(padding: 16, gap: 10, theme: theme, background_token: ColorToken::Canvas) {
            Text { "Display name" }
            TextInput(value: draft.clone(), on_change: move |value| name.set(value)) { "Display name" }
            Button(disabled: invalid, on_click: move || saved.set(Some(draft.trim().to_owned()))) { "Save" }
            Text { { feedback } }
            Button(on_click: move || dark.set(!dark.get())) { "Switch theme" }
        }
    })
}

fn main() -> anyhow::Result<()> {
    let backend = if std::env::args().any(|argument| argument == "--software") {
        Backend::Software
    } else if std::env::args().any(|argument| argument == "--gpu") {
        Backend::Gpu
    } else {
        Backend::Auto
    };
    run_view(
        WindowOptions::new("Apex contact form", 320, 220),
        backend,
        Color::rgb(235, 241, 248),
        ViewHost::new(Reactive::default(), ContactForm),
    )
    .map_err(|error| anyhow::anyhow!("{error:#}"))?;
    Ok(())
}
