//! Input state machines: disabled, empty, invalid, Unicode and calendar boundaries.

use apex::components::UiConfig;
use apex::components::widgets::inputs::*;
use apex::core::Color;

#[test]
fn toggles_and_radio_groups_obey_disabled_and_empty_states() {
    let mut toggle = ToggleModel::default();
    assert!(toggle.toggle());
    assert!(toggle.is_pressed());
    assert!(toggle.disabled(true).toggle());
    let mut checkbox = CheckboxModel::new(false).indeterminate(true);
    assert!(checkbox.is_indeterminate());
    assert!(checkbox.toggle());
    assert!(!checkbox.is_indeterminate());
    assert!(checkbox.disabled(true).toggle());
    assert!(checkbox.is_checked());
    let mut switch = SwitchModel::default();
    assert!(switch.toggle());
    assert!(switch.is_on());
    assert!(switch.disabled(true).toggle());
    let mut radio = RadioGroupModel::new(vec!["a".into(), "b".into()], 100);
    assert_eq!(radio.selected(), 1);
    assert_eq!(radio.selected_label(), Some("b"));
    radio.select_next();
    assert_eq!(radio.selected(), 0);
    radio.select_prev();
    assert_eq!(radio.selected(), 1);
    radio.select(100);
    assert_eq!(radio.selected(), 1);
    radio.select(0);
    assert_eq!(radio.selected(), 0);
    let mut empty = RadioGroupModel::new(Vec::new(), 42);
    empty.select_next();
    empty.select_prev();
    empty.select(0);
    assert_eq!(empty.selected(), 0);
    assert_eq!(empty.selected_label(), None);
}

#[test]
fn numeric_models_snap_clamp_and_ignore_non_finite_updates() {
    let mut slider = SliderModel::new(0.0, 10.0, 2.0, 3.0);
    assert_eq!(slider.value(), 4.0);
    slider.step_up();
    assert_eq!(slider.value(), 6.0);
    slider.step_down();
    assert_eq!(slider.value(), 4.0);
    slider.set_value(100.0);
    assert_eq!(slider.ratio(), 1.0);
    slider.set_value(-100.0);
    assert_eq!(slider.ratio(), 0.0);
    slider.set_value(f64::NAN);
    assert_eq!(slider.value(), 0.0);
    assert_eq!(SliderModel::new(f64::NAN, -1.0, 0.0, f64::NAN).value(), 0.0);
    assert_eq!(SliderModel::new(2.0, 2.0, 1.0, 2.0).ratio(), 0.0);
    let mut range = RangeSliderModel::new(0.0, 10.0, 2.0, 8.0);
    range.set_start(9.0);
    assert_eq!(range.range(), (8.0, 8.0));
    range.set_end(-2.0);
    assert_eq!(range.range(), (8.0, 8.0));
    range.set_start(f64::NAN);
    range.set_end(f64::INFINITY);
    assert_eq!(range.range(), (8.0, 8.0));
    assert_eq!(
        RangeSliderModel::new(f64::NAN, -1.0, -10.0, 10.0).range(),
        (0.0, 1.0)
    );
    let mut number = NumberInputModel::new(0.0, 10.0, 1.0, 2.0);
    assert!(number.apply_text(" 4.2 "));
    assert_eq!(number.value(), 4.0);
    for input in ["bad", "NaN", "inf", "", "1e999"] {
        assert!(!number.apply_text(input));
    }
    number.increment();
    assert_eq!(number.value(), 5.0);
    number.decrement();
    assert_eq!(number.value(), 4.0);
}

#[test]
fn color_hex_rejects_every_malformed_component_and_utf8_without_mutation() {
    let initial = Color::rgb(1, 2, 3);
    let mut picker = ColorPickerModel::new(initial, Vec::new());
    for value in [
        "", "#123", "GG0000", "00GG00", "0000GG", "中abc", "a中bc", "ab中c", "abc中",
    ] {
        assert!(!picker.set_hex(value), "{value}");
        assert_eq!(picker.color(), initial);
    }
    assert!(picker.set_hex(" #abcdef "));
    assert_eq!(picker.color(), Color::rgb(0xab, 0xcd, 0xef));
    assert_eq!(picker.to_hex(), "#ABCDEF");
    picker.set_color(initial);
    assert_eq!(picker.to_hex(), "#010203");
}

#[test]
fn textarea_edits_utf8_and_tracks_newline_columns() {
    let mut area = TextareaModel::default();
    area.backspace();
    assert_eq!(area.line_count(), 1);
    area.insert("中\n文🙂");
    assert_eq!(area.caret_line_col(), (1, 2));
    area.backspace();
    assert_eq!(area.text(), "中\n文");
    area.backspace();
    area.backspace();
    assert_eq!(area.caret_line_col(), (0, 1));
    assert_eq!(area.line_count(), 1);
    assert_eq!(TextareaModel::new("a\n").caret_line_col(), (1, 0));
}

#[test]
fn select_and_combobox_skip_disabled_options_and_handle_missing_matches() {
    let options = vec![
        SelectOption::new("a", "Alpha"),
        SelectOption::new("b", "Beta").disabled(true),
        SelectOption::new("c", "Gamma"),
    ];
    assert_eq!(options[1].value(), "b");
    assert_eq!(options[1].label(), "Beta");
    assert!(options[1].is_disabled());
    let mut select = SelectModel::new(options.clone(), Some(1));
    assert!(select.selected_option().is_none());
    select.toggle_open();
    assert!(select.is_open());
    assert!(!select.select(1) && !select.select(100));
    assert!(select.is_open());
    select.select_next();
    assert_eq!(select.selected_option().map(SelectOption::value), Some("a"));
    select.select_next();
    assert_eq!(select.selected_option().map(SelectOption::value), Some("c"));
    select.select_next();
    assert_eq!(select.selected_option().map(SelectOption::value), Some("a"));
    assert!(select.select(2));
    assert!(!select.is_open());
    let mut empty = SelectModel::new(Vec::new(), Some(0));
    empty.select_next();
    assert!(empty.selected_option().is_none());
    let mut disabled = SelectModel::new(vec![SelectOption::new("b", "b").disabled(true)], None);
    disabled.select_next();
    assert!(disabled.selected_option().is_none());
    let mut combo = ComboboxModel::new(options);
    assert_eq!(combo.filtered().len(), 3);
    combo.set_query(" ALP ");
    assert_eq!(combo.filtered().len(), 1);
    combo.set_query("c");
    assert_eq!(combo.filtered()[0].value(), "c");
    assert!(!combo.select_value("b") && !combo.select_value("missing"));
    assert_eq!(combo.selected_value(), None);
    assert!(combo.select_value("a"));
    assert_eq!(combo.selected_value(), Some("a"));
}

#[test]
fn calendar_validates_leap_centuries_and_preserves_selection_on_invalid_day() {
    for (year, days) in [(2000, 29), (1900, 28), (2024, 29), (2025, 28)] {
        assert_eq!(days_in_month(year, 2), days);
        assert!(CalendarDate::new(year, 2, days).is_some());
        assert!(CalendarDate::new(year, 2, days + 1).is_none());
    }
    for (year, month, day) in [
        (0, 1, 1),
        (10000, 1, 1),
        (2024, 0, 1),
        (2024, 13, 1),
        (2024, 1, 0),
        (2024, 4, 31),
    ] {
        assert!(CalendarDate::new(year, month, day).is_none());
    }
    assert_eq!(days_in_month(2024, 13), 0);
    let mut calendar = CalendarModel::new(2024, 12, None);
    calendar.next_month();
    assert_eq!(calendar.view_ym(), (2025, 1));
    calendar.prev_month();
    assert_eq!(calendar.view_ym(), (2024, 12));
    calendar.prev_month();
    assert_eq!(calendar.view_ym(), (2024, 11));
    calendar.next_month();
    let picked = calendar.select_day(31);
    assert_eq!(picked.map(CalendarDate::ymd), Some((2024, 12, 31)));
    assert_eq!(
        picked.map(CalendarDate::to_iso).as_deref(),
        Some("2024-12-31")
    );
    assert_eq!(calendar.select_day(32), None);
    assert_eq!(calendar.selected(), picked);
    assert_eq!(calendar.days().len(), 31);
    assert_eq!(CalendarModel::new(-1, 20, None).view_ym(), (1, 12));
    let mut date = DatePickerModel::new(2024, 2, None);
    assert_eq!(date.formatted(), None);
    date.toggle_open();
    assert_eq!(date.pick_day(30), None);
    assert_eq!(
        date.pick_day(29).map(CalendarDate::ymd),
        Some((2024, 2, 29))
    );
    assert_eq!(date.formatted().as_deref(), Some("2024-02-29"));
    assert_eq!(date.calendar().view_ym(), (2024, 2));
}

#[test]
fn tabs_and_accordion_enforce_enabled_and_exclusive_selection() {
    let mut tabs = TabsModel::new(
        vec![
            TabItem::new("a", "A"),
            TabItem::new("b", "B").disabled(true),
            TabItem::new("c", "C"),
        ],
        1,
    );
    assert_eq!(tabs.active_id(), Some("a"));
    assert!(!tabs.activate(1) && !tabs.activate(100));
    tabs.activate_next();
    assert_eq!(tabs.active_id(), Some("c"));
    tabs.activate_next();
    assert_eq!(tabs.active(), 0);
    assert!(tabs.activate(2));
    let mut empty = TabsModel::new(Vec::new(), 0);
    empty.activate_next();
    assert_eq!(empty.active_id(), None);
    let mut disabled = TabsModel::new(vec![TabItem::new("a", "A").disabled(true)], 0);
    disabled.activate_next();
    assert!(!disabled.activate(0));
    for multiple in [false, true] {
        let mut accordion = AccordionModel::new(
            vec![
                AccordionItem::new("a", "A", true),
                AccordionItem::new("b", "B", false),
            ],
            multiple,
        );
        accordion.toggle(100);
        assert!(accordion.items()[0].is_expanded());
        accordion.toggle(1);
        assert_eq!(accordion.items()[0].is_expanded(), multiple);
        assert!(accordion.items()[1].is_expanded());
        accordion.toggle(1);
        assert!(!accordion.items()[1].is_expanded());
    }
}

#[test]
fn input_recipes_handle_open_empty_disabled_and_zero_span_states() {
    let config = UiConfig::default();
    let mut select = SelectModel::new(vec![SelectOption::new("a", "A")], None);
    let _closed = select_view("Choose", &select, &config, || {}, |_| {});
    select.toggle_open();
    let _open = select_view("Choose", &select, &config, || {}, |_| {});
    let _radio = radio_group_view(&RadioGroupModel::new(Vec::new(), 0), &config, |_| {});
    let _range = range_slider_view("Range", RangeSliderModel::new(1.0, 1.0, 1.0, 1.0), &config);
    let _textarea = textarea_view("Text", &TextareaModel::new("\na\n"), &config);
    let mut date = DatePickerModel::new(2024, 2, None);
    let _closed = date_picker_view(&date, &config, || {}, |_| {});
    date.toggle_open();
    let _open = date_picker_view(&date, &config, || {}, |_| {});
}
