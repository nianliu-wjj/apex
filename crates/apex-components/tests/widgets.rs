//! End-to-end tests covering all 40+ Base + Recipe widgets, keyboard navigation, and headless mounting.

use apex_components::widgets::{
    AccordionItem, AccordionModel, BaseState, CalendarDate, CalendarModel, CheckboxModel,
    ColorPickerModel, ComboboxModel, DatePickerModel, NumberInputModel, RadioGroupModel,
    RangeSliderModel, ResizableModel, SelectModel, SelectOption, SliderModel, SwitchModel, TabItem,
    TabsModel, TextareaModel, ToggleModel, Variant, WidgetSize, accordion_view, alert,
    alert_dialog_view, available_width, avatar, badge, button_view, calendar_view, card,
    checkbox_view, collapsible_view, color_picker_view, combobox_view, container,
    context_menu_view, custom_view, date_picker_view, dialog_view, drawer_view, dropdown_menu_view,
    empty_state, flow, grid, icon, image_box, kbd, list_view, menu_bar_view, number_input_view,
    popover_view, progress, radio_group_view, range_slider_view, resizable_view, select_view,
    separator, sheet_view, skeleton, slider_view, spacer, spinner, switch_view, tabs_view,
    text_view, textarea_view, toast_view, toggle_view, tooltip_view,
};
use apex_components::{
    ConfigOverrides, Density, Direction, Element, OverlayKind, OverlayRequest, OverlayRoot, Theme,
    Ui, UiConfig,
};
use apex_core::{Color, PhysicalSize, Rect};
use apex_scene::Scene;
use apex_text::TextSystem;

#[test]
fn all_widget_models_enforce_invariants_and_keyboard_navigation() {
    let mut toggle = ToggleModel::new(false);
    assert!(toggle.toggle());
    let mut disabled_toggle = ToggleModel::new(false).disabled(true);
    assert!(!disabled_toggle.toggle());

    let mut check = CheckboxModel::new(false).indeterminate(true);
    assert!(check.is_indeterminate());
    assert!(check.toggle());
    assert!(!check.is_indeterminate());

    let mut sw = SwitchModel::new(false);
    assert!(sw.toggle());

    let mut radio = RadioGroupModel::new(vec!["A".into(), "B".into(), "C".into()], 0);
    radio.select_prev();
    assert_eq!(radio.selected(), 2);
    radio.select_next();
    assert_eq!(radio.selected(), 0);
    assert_eq!(radio.selected_label(), Some("A"));

    let mut slider = SliderModel::new(0.0, 100.0, 5.0, 42.3);
    assert_eq!(slider.value(), 40.0);
    slider.step_up();
    assert_eq!(slider.value(), 45.0);
    slider.step_down();
    assert_eq!(slider.value(), 40.0);

    let mut range = RangeSliderModel::new(0.0, 100.0, 20.0, 80.0);
    range.set_start(95.0);
    assert_eq!(range.range(), (80.0, 80.0));
    range.set_end(10.0);
    assert_eq!(range.range(), (80.0, 80.0));

    let mut num = NumberInputModel::new(1.0, 10.0, 1.0, 5.0);
    assert!(num.apply_text("99"));
    assert_eq!(num.value(), 10.0);
    assert!(!num.apply_text("not-a-number"));

    let mut cp = ColorPickerModel::new(Color::rgb(0, 0, 0), vec![Color::rgb(255, 0, 0)]);
    assert!(cp.set_hex("#1A2B3C"));
    assert_eq!(cp.to_hex(), "#1A2B3C");
    assert!(!cp.set_hex("#ZZZ"));

    let mut ta = TextareaModel::new("line 1");
    ta.insert("\nline 2");
    assert_eq!(ta.line_count(), 2);
    assert_eq!(ta.caret_line_col(), (1, 6));
    ta.backspace();
    assert_eq!(ta.text(), "line 1\nline ");

    let mut sel = SelectModel::new(
        vec![
            SelectOption::new("r", "Rust"),
            SelectOption::new("d", "Disabled").disabled(true),
            SelectOption::new("g", "Go"),
        ],
        Some(0),
    );
    assert!(!sel.select(1));
    sel.select_next();
    assert_eq!(sel.selected_option().map(SelectOption::value), Some("g"));

    let mut cb = ComboboxModel::new(vec![
        SelectOption::new("win", "Windows"),
        SelectOption::new("mac", "macOS"),
        SelectOption::new("lin", "Linux"),
    ]);
    cb.set_query("mac");
    assert_eq!(cb.filtered().len(), 1);
    assert!(cb.select_value("mac"));
    assert_eq!(cb.selected_value(), Some("mac"));

    assert!(CalendarDate::new(2024, 2, 29).is_some());
    assert!(CalendarDate::new(2025, 2, 29).is_none());
    let mut cal = CalendarModel::new(2024, 2, None);
    assert_eq!(cal.days().len(), 29);
    cal.next_month();
    assert_eq!(cal.view_ym(), (2024, 3));
    cal.prev_month();
    assert_eq!(
        cal.select_day(29).map(CalendarDate::to_iso).as_deref(),
        Some("2024-02-29")
    );

    let mut dp = DatePickerModel::new(2026, 12, None);
    dp.toggle_open();
    assert_eq!(
        dp.pick_day(4).map(CalendarDate::to_iso).as_deref(),
        Some("2026-12-04")
    );
    assert_eq!(dp.formatted().as_deref(), Some("2026-12-04"));

    let mut tabs = TabsModel::new(
        vec![
            TabItem::new("home", "Home"),
            TabItem::new("locked", "Locked").disabled(true),
            TabItem::new("settings", "Settings"),
        ],
        0,
    );
    tabs.activate_next();
    assert_eq!(tabs.active_id(), Some("settings"));

    let mut acc = AccordionModel::new(
        vec![
            AccordionItem::new("One", "First", true),
            AccordionItem::new("Two", "Second", false),
        ],
        false,
    );
    acc.toggle(1);
    assert!(!acc.items()[0].is_expanded());
    assert!(acc.items()[1].is_expanded());

    let mut split = ResizableModel::new(0.5, 0.2, 0.8);
    split.drag_by(500.0, 1000.0);
    assert!((split.ratio() - 0.8).abs() < 1e-4);
}

#[test]
fn full_40_plus_widget_catalog_mounts_and_layouts_cleanly() -> anyhow::Result<()> {
    let config = UiConfig::merge(
        &UiConfig::new(),
        &ConfigOverrides::new()
            .theme(Theme::DARK)
            .density(Density::Compact)
            .direction(Direction::Ltr),
    );
    let viewport =
        Rect::from_xywh(0.0, 0.0, 800.0, 600.0).ok_or_else(|| anyhow::anyhow!("viewport"))?;
    let mut overlays = OverlayRoot::default();
    let pop_id = overlays.push(
        OverlayRequest::new(OverlayKind::Popover, "Pop", (120.0, 60.0)),
        viewport,
    );
    let dlg_id = overlays.push(
        OverlayRequest::new(OverlayKind::Dialog, "Dlg", (180.0, 90.0)),
        viewport,
    );
    let sheet_id = overlays.push(
        OverlayRequest::new(OverlayKind::Sheet, "Sheet", (200.0, 80.0)),
        viewport,
    );
    let drawer_id = overlays.push(
        OverlayRequest::new(OverlayKind::Drawer, "Drawer", (160.0, 200.0)),
        viewport,
    );
    let alert_id = overlays.push(
        OverlayRequest::new(OverlayKind::AlertDialog, "Alert", (180.0, 90.0)),
        viewport,
    );
    let dd_id = overlays.push(
        OverlayRequest::new(OverlayKind::DropdownMenu, "Dropdown", (140.0, 90.0)),
        viewport,
    );
    let ctx_id = overlays.push(
        OverlayRequest::new(OverlayKind::ContextMenu, "Context", (140.0, 90.0)),
        viewport,
    );
    let toast_id = overlays.push(
        OverlayRequest::new(OverlayKind::Toast, "Saved", (160.0, 40.0)),
        viewport,
    );
    let tip_id = overlays.push(
        OverlayRequest::new(OverlayKind::Tooltip, "Hint", (120.0, 32.0)),
        viewport,
    );

    let radio = RadioGroupModel::new(vec!["A".into(), "B".into()], 0);
    let cp = ColorPickerModel::new(Color::rgb(64, 128, 255), vec![Color::rgb(255, 64, 64)]);
    let ta = TextareaModel::new("Hello\nApex");
    let sel = SelectModel::new(vec![SelectOption::new("1", "One")], Some(0));
    let cb = ComboboxModel::new(vec![SelectOption::new("a", "Alpha")]);
    let cal = CalendarModel::new(2026, 12, CalendarDate::new(2026, 12, 4));
    let dp = DatePickerModel::new(2026, 12, CalendarDate::new(2026, 12, 4));
    let tabs = TabsModel::new(vec![TabItem::new("t1", "General")], 0);
    let acc = AccordionModel::new(vec![AccordionItem::new("FAQ", "Answer", true)], false);

    let catalog = Element::scroll([
        menu_bar_view(&["File", "Edit", "View"], Some(0), &config, |_| {}),
        flow(
            [
                text_view("Catalog", WidgetSize::Lg, &config),
                icon("*", 20.0, &config),
                image_box("Hero", 48.0, 32.0, &config),
                avatar("Ada Lovelace", 32.0, &config),
                badge("Beta", Variant::Success, &config),
                kbd("Ctrl+K", &config),
                skeleton(60.0, 14.0, &config),
                spinner("Loading", 1, &config),
                progress(0.65, 100.0, 8.0, &config),
            ],
            6.0,
        ),
        alert(
            "Heads up",
            "All widgets use Base + Recipe",
            Variant::Primary,
            &config,
        ),
        empty_state(
            "No items",
            "Create one to begin",
            Some(button_view(
                "New",
                Variant::Primary,
                WidgetSize::Sm,
                BaseState::new(),
                &config,
                || {},
            )),
            &config,
        ),
        grid(
            2,
            [
                toggle_view("Bold", ToggleModel::new(true), &config, || {}),
                checkbox_view("Agree", CheckboxModel::new(true), &config, || {}),
                switch_view("Sync", SwitchModel::new(true), &config, || {}),
                radio_group_view(&radio, &config, |_| {}),
                slider_view(
                    "Vol",
                    SliderModel::new(0.0, 100.0, 5.0, 50.0),
                    &config,
                    || {},
                    || {},
                ),
                range_slider_view(
                    "Band",
                    RangeSliderModel::new(0.0, 100.0, 20.0, 75.0),
                    &config,
                ),
                number_input_view(
                    "Qty",
                    NumberInputModel::new(1.0, 10.0, 1.0, 3.0),
                    &config,
                    || {},
                    || {},
                ),
                color_picker_view(&cp, &config, |_| {}),
            ],
            8.0,
        ),
        textarea_view("Notes", &ta, &config),
        select_view("Pick", &sel, &config, || {}, |_| {}),
        combobox_view("Search", &cb, &config, |_| {}, |_| {}),
        calendar_view(&cal, &config, |_| {}),
        date_picker_view(&dp, &config, || {}, |_| {}),
        tabs_view(&tabs, Element::text("Tab body"), &config, |_| {}),
        collapsible_view("Details", true, Element::text("Inner"), &config, || {}),
        accordion_view(&acc, &config, |_| {}),
        card(
            "Split",
            resizable_view(
                ResizableModel::new(0.4, 0.2, 0.8),
                320.0,
                available_width(Element::text("Left")),
                Element::row([Element::text("Right"), spacer(8.0)]),
                &config,
            ),
            Some(separator(true, 200.0, &config)),
            &config,
        ),
        container(
            400.0,
            list_view([custom_view("c1", Element::text("Custom"))], &config),
            &config,
        ),
        popover_view(
            overlays.get(pop_id).ok_or_else(|| anyhow::anyhow!("pop"))?,
            Element::text("P"),
            || {},
        ),
        dialog_view(
            overlays.get(dlg_id).ok_or_else(|| anyhow::anyhow!("dlg"))?,
            Element::text("D"),
            || {},
        ),
        sheet_view(
            overlays
                .get(sheet_id)
                .ok_or_else(|| anyhow::anyhow!("sheet"))?,
            Element::text("S"),
            || {},
        ),
        drawer_view(
            overlays
                .get(drawer_id)
                .ok_or_else(|| anyhow::anyhow!("drawer"))?,
            Element::text("Dr"),
            || {},
        ),
        alert_dialog_view(
            overlays
                .get(alert_id)
                .ok_or_else(|| anyhow::anyhow!("alert"))?,
            "Sure?",
            &config,
            || {},
            || {},
        ),
        dropdown_menu_view(
            overlays.get(dd_id).ok_or_else(|| anyhow::anyhow!("dd"))?,
            &[("Copy", false)],
            &config,
            |_| {},
        ),
        context_menu_view(
            overlays.get(ctx_id).ok_or_else(|| anyhow::anyhow!("ctx"))?,
            &[("Paste", false)],
            &config,
            |_| {},
        ),
        toast_view(
            overlays
                .get(toast_id)
                .ok_or_else(|| anyhow::anyhow!("toast"))?,
            "Saved!",
            Variant::Success,
            &config,
        ),
        tooltip_view(
            overlays.get(tip_id).ok_or_else(|| anyhow::anyhow!("tip"))?,
            "Keyboard tip",
        ),
    ])
    .height(600.0);

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(&mut scene, catalog)?;
    ui.sync(
        &mut scene,
        PhysicalSize {
            width: 800,
            height: 600,
        },
        1.0,
    )?;
    assert!(ui.stats().layouts >= 1);
    assert!(ui.stats().painted > 0);
    Ok(())
}
