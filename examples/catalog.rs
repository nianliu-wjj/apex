//! Interactive widget catalog demonstrating Apex M4 Base+Recipe controls, overlays, and forms.

use apex::runtime::widgets::{
    AccordionItem, AccordionModel, BaseState, CalendarDate, CheckboxModel, DatePickerModel,
    NumberInputModel, SliderModel, SwitchModel, TabItem, TabsModel, Variant, WidgetSize,
    accordion_view, alert, avatar, badge, button_view, card, checkbox_view, date_picker_view, flow,
    kbd, menu_bar_view, number_input_view, progress, slider_view, switch_view, tabs_view,
};
use apex::runtime::{
    Backend, Color, ConfigOverrides, Density, Element, HeadlessWindow, PhysicalSize, Reactive,
    Theme, UiConfig, ViewHost, WindowOptions, run_view,
};

fn build_catalog(graph: &Reactive) -> Element {
    let dark = graph.signal(false);
    let checked = graph.signal(true);
    let enabled = graph.signal(true);
    let count = graph.signal(3.0_f64);
    let tab = graph.signal(0usize);

    let dark_r = dark.clone();
    let checked_r = checked.clone();
    let enabled_r = enabled.clone();
    let count_r = count.clone();
    let tab_r = tab.clone();

    Element::component(move |_| {
        let is_dark = dark_r.get();
        let config = UiConfig::merge(
            &UiConfig::new(),
            &ConfigOverrides::new()
                .theme(if is_dark { Theme::DARK } else { Theme::LIGHT })
                .density(Density::Comfortable),
        );
        let tabs = TabsModel::new(
            vec![
                TabItem::new("controls", "Controls"),
                TabItem::new("schedule", "Schedule"),
            ],
            tab_r.get(),
        );
        let acc = AccordionModel::new(
            vec![
                AccordionItem::new(
                    "Base + Recipe",
                    "Interaction logic is decoupled from visuals.",
                    true,
                ),
                AccordionItem::new(
                    "Accessibility",
                    "All controls expose AccessKit semantics.",
                    false,
                ),
            ],
            false,
        );
        let dp = DatePickerModel::new(2026, 12, CalendarDate::new(2026, 12, 4));
        let num = NumberInputModel::new(0.0, 20.0, 1.0, count_r.get());
        let slider = SliderModel::new(0.0, 20.0, 1.0, count_r.get());

        let dark_btn = dark_r.clone();
        let checked_btn = checked_r.clone();
        let enabled_btn = enabled_r.clone();
        let dec_btn = count_r.clone();
        let inc_btn = count_r.clone();
        let dec_sl = count_r.clone();
        let inc_sl = count_r.clone();
        let tab_btn = tab_r.clone();

        let panel = if tab_r.get() == 0 {
            Element::column([
                flow(
                    [
                        checkbox_view(
                            "Accept policy",
                            CheckboxModel::new(checked_r.get()),
                            &config,
                            move || {
                                checked_btn.update(|v| *v = !*v);
                            },
                        ),
                        switch_view(
                            "Auto save",
                            SwitchModel::new(enabled_r.get()),
                            &config,
                            move || {
                                enabled_btn.update(|v| *v = !*v);
                            },
                        ),
                        number_input_view(
                            "Items",
                            num,
                            &config,
                            move || dec_btn.update(|v| *v = (*v - 1.0).max(0.0)),
                            move || inc_btn.update(|v| *v = (*v + 1.0).min(20.0)),
                        ),
                    ],
                    8.0,
                ),
                slider_view(
                    "Progress",
                    slider,
                    &config,
                    move || dec_sl.update(|v| *v = (*v - 1.0).max(0.0)),
                    move || inc_sl.update(|v| *v = (*v + 1.0).min(20.0)),
                ),
                progress((count_r.get() / 20.0) as f32, 260.0, 10.0, &config),
                accordion_view(&acc, &config, |_| {}),
            ])
            .gap(10.0)
        } else {
            date_picker_view(&dp, &config, || {}, |_| {})
        };

        Element::column([
            menu_bar_view(&["File", "Components", "Theme"], Some(1), &config, |_| {}),
            flow(
                [
                    avatar("Apex UI", 32.0, &config),
                    badge("M4 Catalog", Variant::Success, &config),
                    kbd("Tab", &config),
                    button_view(
                        if is_dark { "Light Theme" } else { "Dark Theme" },
                        Variant::Primary,
                        WidgetSize::Sm,
                        BaseState::new(),
                        &config,
                        move || dark_btn.update(|v| *v = !*v),
                    ),
                ],
                8.0,
            ),
            alert(
                "Apex Component Library",
                "40+ Base + Recipe controls ready.",
                Variant::Primary,
                &config,
            ),
            card(
                "Interactive Showcase",
                tabs_view(&tabs, panel, &config, move |idx| tab_btn.set(idx)),
                None,
                &config,
            ),
        ])
        .padding(16.0)
        .gap(12.0)
        .theme(config.theme())
    })
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let headless = args.iter().any(|arg| arg == "--headless");
    let backend = if args.iter().any(|arg| arg == "--software") {
        Backend::Software
    } else if args.iter().any(|arg| arg == "--gpu") {
        Backend::Gpu
    } else {
        Backend::Auto
    };

    let graph = Reactive::default();
    let build = {
        let graph = graph.clone();
        move || build_catalog(&graph)
    };

    let host = ViewHost::new(graph, build);
    if headless {
        let size = PhysicalSize::new(800, 600);
        let mut host = host;
        let mut window = HeadlessWindow::new(size, Color::rgb(240, 244, 248));
        window.update_scene(|scene| host.sync(scene, size, 1.0))?;
        let rendered = window.render()?;
        assert!(rendered);
        return Ok(());
    }

    let options = WindowOptions::new("Apex Widget Catalog", 860, 640);
    run_view(options, backend, Color::rgb(240, 244, 248), host)
        .map_err(|error| anyhow::anyhow!("{error:#}"))?;
    Ok(())
}
