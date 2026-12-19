//! Semantic updates and actions share the retained, clipped UI.

use std::cell::Cell;
use std::rc::Rc;

use anyhow::Context as _;
use apex::runtime::accesskit::{
    Action, ActionData, ActionRequest, NodeId, Role, TreeId, TreeUpdate,
};
use apex::runtime::{Accessibility, Element, PhysicalSize, Scene, TextCommand, Ui};
use apex::text::TextSystem;

const SIZE: PhysicalSize = PhysicalSize::new(300, 240);

#[test]
fn semantic_deltas_match_visible_geometry_focus_and_committed_values() -> anyhow::Result<()> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let clicks = Rc::new(Cell::new(0));
    ui.set_view(
        &mut scene,
        Element::column([
            Element::text("Public label"),
            Element::button("Go", {
                let clicks = clicks.clone();
                move || clicks.set(clicks.get() + 1)
            }),
            Element::button("Disabled", || {}).disabled(true),
            Element::text_input("Name", "你", |_| {}),
        ]),
    )?;
    ui.sync(&mut scene, SIZE, 1.5)?;
    let mut bridge = Accessibility::default();
    let initial = bridge.update(&ui, "Apex", 1.5).context("initial tree")?;
    assert!(initial.tree.is_some());
    assert!(
        initial
            .nodes
            .iter()
            .any(|(_, node)| node.role() == Role::Label && node.value() == Some("Public label"))
    );
    let (button, field, disabled) = (
        id(&initial, "Go")?,
        id(&initial, "Name")?,
        id(&initial, "Disabled")?,
    );
    let field_bounds = initial
        .nodes
        .iter()
        .find(|(id, _)| *id == field)
        .and_then(|(_, node)| node.bounds())
        .context("field bounds")?;
    let field_ui = ui
        .view()
        .and_then(|group| ui.children(group))
        .and_then(|children| children.last())
        .copied()
        .context("field UI id")?;
    let edges = ui
        .visible_bounds(field_ui)
        .context("clipped field")?
        .edges();
    assert_eq!(field_bounds.x1, f64::from(edges[2]) * 1.5);
    assert!(!bridge.perform(&mut ui, request(Action::Click, disabled, None)));
    assert!(bridge.perform(&mut ui, request(Action::Click, button, None)));
    assert_eq!(clicks.get(), 1);
    assert!(bridge.update(&ui, "Apex", 1.5).is_none());

    assert!(bridge.perform(&mut ui, request(Action::Focus, field, None)));
    let focus = bridge.update(&ui, "Apex", 1.5).context("focus delta")?;
    assert!(focus.nodes.is_empty());
    assert!(focus.tree.is_none());
    assert_eq!(focus.focus, field);
    assert!(ui.edit_text(TextCommand::Preedit {
        text: "uncommitted",
        cursor: None
    }));
    assert!(!bridge.perform(&mut ui, value(field, "ignored")));
    assert!(bridge.update(&ui, "Apex", 1.5).is_none());
    assert!(ui.edit_text(TextCommand::CancelComposition));
    assert!(!bridge.perform(&mut ui, value(field, "invalid\ntext")));
    assert!(bridge.perform(&mut ui, value(field, "")));
    let change = bridge.update(&ui, "Apex", 1.5).context("value delta")?;
    assert_eq!(change.nodes.len(), 2);
    assert!(
        change
            .nodes
            .iter()
            .any(|(id, node)| *id == field && node.value() == Some(""))
    );
    let (run, node) = change
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::TextRun)
        .context("text run delta")?;
    assert_eq!(node.value(), Some(""));
    assert!(node.character_lengths().is_empty());
    assert!(!bridge.perform(&mut ui, value(*run, "forged target")));
    let complex = format!("e\u{301}👩🏽‍💻 a{}", "\u{301}".repeat(130));
    assert!(bridge.perform(&mut ui, value(field, &complex)));
    let change = bridge.update(&ui, "Apex", 1.5).context("grapheme delta")?;
    let (_, node) = change
        .nodes
        .iter()
        .find(|(id, _)| id == run)
        .context("stable text run")?;
    assert_eq!(node.value(), Some(complex.as_str()));
    assert_eq!(&node.character_lengths()[..4], &[3, 15, 1, 1]);
    assert_eq!(
        node.character_lengths()
            .iter()
            .map(|&byte| usize::from(byte))
            .sum::<usize>(),
        complex.len()
    );
    assert!(ui.edit_text(TextCommand::Undo));
    assert!(ui.edit_text(TextCommand::Undo));
    assert_eq!(ui.input_value(field_ui), Some("你"));
    Ok(())
}

#[test]
fn modal_and_clipping_exclude_controls_and_reactivation_sends_a_full_tree() -> anyhow::Result<()> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(
        &mut scene,
        Element::column([
            Element::button("Opener", || {}),
            Element::column([Element::button("Dialog OK", || {})]),
            Element::scroll([
                Element::text("First").height(24.0),
                Element::button("Hidden", || {}),
            ])
            .height(18.0),
        ]),
    )?;
    ui.sync(&mut scene, SIZE, 1.5)?;
    let mut bridge = Accessibility::default();
    let initial = bridge.update(&ui, "Apex", 1.5).context("initial tree")?;
    let mut sides = ui
        .view()
        .and_then(|group| ui.children(group))
        .context("root content")?
        .iter()
        .copied();
    let opener = sides.next().context("opener")?;
    let dialog = sides.next().context("modal content")?;
    let opener_access = id(&initial, "Opener")?;
    let confirm = id(&initial, "Dialog OK")?;
    assert!(id(&initial, "Hidden").is_err());
    assert!(ui.focus(Some(opener)));
    assert!(ui.push_focus_trap(dialog));
    assert!(!bridge.perform(&mut ui, request(Action::Click, opener_access, None)));
    let modal = bridge
        .update(&ui, "Apex", 1.5)
        .context("open modal delta")?;
    assert_eq!(modal.focus, confirm);
    assert!(modal.nodes.iter().any(|(_, node)| node.is_modal()));
    assert!(id(&modal, "Opener").is_err());
    assert!(ui.pop_focus_trap());
    let restored = bridge
        .update(&ui, "Apex", 1.5)
        .context("close modal delta")?;
    assert_eq!(restored.focus, opener_access);
    assert_eq!(id(&restored, "Opener")?, opener_access);
    bridge.reset();
    let reactivated = bridge.update(&ui, "Apex", 1.5).context("new client tree")?;
    assert!(reactivated.tree.is_some());
    assert_eq!(id(&reactivated, "Dialog OK")?, confirm);
    assert_eq!(reactivated.focus, opener_access);
    Ok(())
}

#[test]
fn assistive_text_selection_changes_the_editor_and_rejects_stale_positions() -> anyhow::Result<()> {
    use apex::runtime::accesskit::{TextPosition, TextSelection};

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let model = Rc::new(std::cell::RefCell::new(String::new()));
    let changed = Rc::clone(&model);
    ui.set_view(
        &mut scene,
        Element::text_input("Editor", "A\u{1f44d}\u{1f3fd}Z", move |value| {
            *changed.borrow_mut() = value;
        }),
    )?;
    ui.sync(&mut scene, SIZE, 1.0)?;
    let mut bridge = Accessibility::default();
    let initial = bridge.update(&ui, "Apex", 1.0).context("tree")?;
    let field = id(&initial, "Editor")?;
    let run = initial
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::TextRun)
        .map(|(id, _)| *id)
        .context("run")?;
    let select = |anchor, focus, run_id| {
        request(
            Action::SetTextSelection,
            field,
            Some(ActionData::SetTextSelection(TextSelection {
                anchor: TextPosition {
                    node: run,
                    character_index: anchor,
                },
                focus: TextPosition {
                    node: run_id,
                    character_index: focus,
                },
            })),
        )
    };
    assert!(bridge.perform(&mut ui, request(Action::Focus, field, None)));
    assert!(!bridge.perform(&mut ui, select(1, 2, field)));
    assert!(!bridge.perform(&mut ui, select(1, 4, run)));
    assert!(ui.edit_text(TextCommand::Preedit {
        text: "IME",
        cursor: None
    }));
    assert!(!bridge.perform(&mut ui, select(2, 1, run)));
    assert!(ui.edit_text(TextCommand::CancelComposition));
    assert!(bridge.perform(&mut ui, select(2, 1, run)));
    assert_eq!(ui.selected_text(), Some("\u{1f44d}\u{1f3fd}"));
    let delta = bridge.update(&ui, "Apex", 1.0).context("selection delta")?;
    let selection = delta
        .nodes
        .iter()
        .find(|(id, _)| *id == field)
        .and_then(|(_, node)| node.text_selection())
        .context("semantics selection")?;
    assert_eq!(
        (
            selection.anchor.character_index,
            selection.focus.character_index
        ),
        (2, 1)
    );
    assert!(ui.edit_text(TextCommand::Insert("replacement")));
    assert_eq!(&*model.borrow(), "AreplacementZ");
    assert!(!bridge.perform(&mut ui, select(1, 2, run)));
    Ok(())
}

fn id(update: &TreeUpdate, label: &str) -> anyhow::Result<NodeId> {
    update
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some(label))
        .map(|(id, _)| *id)
        .with_context(|| format!("node '{label}'"))
}

fn value(target: NodeId, value: &str) -> ActionRequest {
    request(
        Action::SetValue,
        target,
        Some(ActionData::Value(value.into())),
    )
}

fn request(action: Action, target_node: NodeId, data: Option<ActionData>) -> ActionRequest {
    ActionRequest {
        action,
        target_node,
        target_tree: TreeId::ROOT,
        data,
    }
}

#[test]
fn accessibility_scrolls_the_shared_viewport_and_respects_modal_boundaries() -> anyhow::Result<()> {
    use apex::runtime::accesskit::{Point, ScrollUnit};

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(
        &mut scene,
        Element::column([
            Element::scroll(
                (0..12).map(|row| Element::button(format!("Row {row}"), || {}).height(20.0)),
            )
            .height(60.0),
            Element::button("Modal", || {}),
        ]),
    )?;
    ui.sync(&mut scene, SIZE, 1.5)?;
    let mut bridge = Accessibility::default();
    let initial = bridge.update(&ui, "Apex", 1.5).context("initial tree")?;
    let (scroll, semantics) = initial
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::ScrollView)
        .context("scroll node")?;
    assert_eq!(semantics.scroll_y(), Some(0.0));
    assert_eq!(semantics.scroll_y_max(), Some(270.0));
    let scroll = *scroll;
    let &[viewport, modal] = ui
        .children(ui.view().context("view")?)
        .context("children")?
    else {
        anyhow::bail!("Expected a viewport and a modal target")
    };
    assert!(!bridge.perform(&mut ui, request(Action::ScrollUp, scroll, None)));
    assert!(bridge.perform(
        &mut ui,
        request(
            Action::ScrollDown,
            scroll,
            Some(ActionData::ScrollUnit(ScrollUnit::Page))
        )
    ));
    assert_eq!(ui.scroll_position(viewport), Some((60.0, 180.0)));
    let layouts = *ui.stats().layouts();
    ui.sync(&mut scene, SIZE, 1.5)?;
    assert_eq!(*ui.stats().layouts(), layouts);
    let delta = bridge.update(&ui, "Apex", 1.5).context("scroll delta")?;
    assert_eq!(
        delta
            .nodes
            .iter()
            .find(|(id, _)| *id == scroll)
            .and_then(|(_, node)| node.scroll_y()),
        Some(90.0)
    );
    assert!(id(&delta, "Row 4").is_ok());
    assert!(bridge.perform(
        &mut ui,
        request(
            Action::SetScrollOffset,
            scroll,
            Some(ActionData::SetScrollOffset(Point::new(0.0, 18.0)))
        )
    ));
    assert_eq!(ui.scroll_position(viewport), Some((12.0, 180.0)));
    assert!(!bridge.perform(
        &mut ui,
        request(
            Action::SetScrollOffset,
            scroll,
            Some(ActionData::SetScrollOffset(Point::new(0.0, f64::NAN)))
        )
    ));
    assert!(ui.push_focus_trap(modal));
    assert!(!bridge.perform(&mut ui, request(Action::ScrollDown, scroll, None)));
    assert_eq!(ui.scroll_position(viewport), Some((12.0, 180.0)));
    Ok(())
}

#[test]
fn password_role_caps_hint_and_toggle_never_publish_the_value() -> anyhow::Result<()> {
    use apex::runtime::accesskit::Toggled;
    use apex::runtime::{
        UiConfig,
        widgets::{PasswordBoxModel, password_box_view},
    };

    let mut model = PasswordBoxModel::default();
    assert!(model.set_value("private"));
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    for revealed in [false, true] {
        model.set_revealed(revealed);
        ui.set_view(
            &mut scene,
            password_box_view(
                &model,
                "Password",
                &UiConfig::default(),
                |_| {},
                |_| {},
                |_| {},
            ),
        )?;
        ui.sync(&mut scene, PhysicalSize::new(420, 100), 1.0)?;
        let field = ui
            .view()
            .and_then(|root| ui.children(root))
            .context("password field")?[0];
        ui.focus(Some(field));
        assert_eq!(ui.input_hint(field), revealed.then_some("Caps Lock is on"));
        assert_eq!(ui.set_caps_lock(Some(true)), !revealed);
        assert!(ui.edit_text(TextCommand::Preedit {
            text: "pending",
            cursor: Some((7, 7))
        }));
        let mut bridge = Accessibility::default();
        let tree = bridge.update(&ui, "Apex", 1.0).context("semantic tree")?;
        let field_node = tree
            .nodes
            .iter()
            .find(|(_, node)| node.role() == Role::PasswordInput)
            .context("password role")?
            .1
            .clone();
        assert_eq!(field_node.label(), Some("Password"));
        assert_eq!(field_node.description(), Some("Caps Lock is on"));
        assert!(field_node.value().is_none());
        assert!(field_node.children().is_empty());
        assert!(field_node.text_selection().is_none());
        assert!(!field_node.supports_action(Action::SetTextSelection));
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.role() == Role::TextRun)
        );
        assert!(tree.nodes.iter().any(|(_, node)| node.toggled()
            == Some(if revealed {
                Toggled::True
            } else {
                Toggled::False
            })));
        assert!(ui.edit_text(TextCommand::CancelComposition));
    }
    let field = ui.focused().context("password focus")?;
    assert!(ui.window_focus(false));
    assert!(ui.window_focus(true));
    assert_eq!(ui.input_hint(field), None);
    assert!(ui.set_caps_lock(Some(true)));
    assert!(ui.set_caps_lock(Some(false)));
    assert_eq!(ui.input_hint(field), None);
    Ok(())
}

#[test]
fn search_box_accessibility_names_cursor_and_result_state() -> anyhow::Result<()> {
    use apex::components::UiConfig;
    use apex::components::widgets::{SearchBoxModel, search_box_view};
    use apex::reactive::Reactive;
    use apex::runtime::accesskit::Live;

    let graph = Reactive::default();
    let state = graph.signal(SearchBoxModel::default());
    state.update(|model| {
        assert!(model.set_query("fi"));
        assert!(model.set_suggestions(model.revision(), ["file.rs", "filter.rs"]));
    });
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let size = PhysicalSize::new(480, 320);
    let build = || {
        search_box_view(
            &state,
            "Find source",
            "Type a file name",
            &UiConfig::default(),
            |_| {},
        )
    };
    ui.set_view(&mut scene, build())?;
    ui.sync(&mut scene, size, 1.0)?;
    let mut bridge = Accessibility::default();
    let initial = bridge
        .update(&ui, "Apex", 1.0)
        .context("initial search tree")?;
    let field = id(&initial, "Find source")?;
    let node = &initial
        .nodes
        .iter()
        .find(|(id, _)| *id == field)
        .context("search")?
        .1;
    assert_eq!(node.role(), Role::SearchInput);
    assert_eq!(node.value(), Some("fi"));
    assert_eq!(node.placeholder(), Some("Type a file name"));
    assert!(node.supports_action(Action::SetValue));
    let status = id(&initial, "Suggestions available: 2")?;
    assert!(
        initial
            .nodes
            .iter()
            .any(|(id, node)| *id == status && node.live() == Some(Live::Polite))
    );

    assert!(bridge.perform(&mut ui, request(Action::Focus, field, None)));
    assert!(ui.edit_text(TextCommand::SearchStep { backward: false }));
    ui.set_view(&mut scene, build())?;
    ui.sync(&mut scene, size, 1.0)?;
    let delta = bridge.update(&ui, "Apex", 1.0).context("selected delta")?;
    assert_eq!(delta.focus, field);
    assert!(
        delta
            .nodes
            .iter()
            .any(|(id, node)| *id == status && node.label() == Some("Suggestion: file.rs"))
    );
    assert!(
        delta
            .nodes
            .iter()
            .any(|(_, node)| node.label() == Some("file.rs") && node.is_selected() == Some(true))
    );
    Ok(())
}

#[test]
fn date_time_picker_accesskit_projects_name_timezone_value_and_step() -> anyhow::Result<()> {
    use apex::components::UiConfig;
    use apex::components::widgets::{
        CalendarDate, DateTimeFormat, DateTimePickerModel, DateTimeValue, date_time_picker_view,
    };
    use apex::reactive::Reactive;

    let date = CalendarDate::new(2025, 1, 1).context("date")?;
    let value = DateTimeValue::new(date, 0, 0, 0).context("time")?;
    let graph = Reactive::default();
    let state = graph
        .signal(DateTimePickerModel::new(value, DateTimeFormat::Hour12, 345, 5).context("config")?);
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let build = || date_time_picker_view(&state, "Appointment", &UiConfig::default(), |_| {});
    let size = PhysicalSize::new(640, 380);
    ui.set_view(&mut scene, build())?;
    ui.sync(&mut scene, size, 1.0)?;
    let mut bridge = Accessibility::default();
    let tree = bridge.update(&ui, "Apex", 1.0).context("initial tree")?;
    let field = id(&tree, "Appointment")?;
    let node = &tree
        .nodes
        .iter()
        .find(|(id, _)| *id == field)
        .context("spin button")?
        .1;
    assert_eq!(node.role(), Role::SpinButton);
    assert_eq!(
        node.description(),
        Some("YYYY-MM-DD HH:MM:SS AM/PM (UTC+05:45)")
    );
    assert_eq!(node.value(), Some("2025-01-01 12:00:00 AM"));
    for action in [
        Action::Focus,
        Action::Increment,
        Action::Decrement,
        Action::SetValue,
    ] {
        assert!(node.supports_action(action));
    }
    assert!(bridge.perform(&mut ui, request(Action::Decrement, field, None)));
    ui.set_view(&mut scene, build())?;
    ui.sync(&mut scene, size, 1.0)?;
    let delta = bridge.update(&ui, "Apex", 1.0).context("step delta")?;
    assert!(
        delta
            .nodes
            .iter()
            .any(|(id, node)| *id == field && node.value() == Some("2024-12-31 11:55:00 PM"))
    );
    assert_eq!(ui.focused(), None);
    assert_eq!(state.get().value(), value);
    Ok(())
}

#[test]
fn section_list_accesskit_exposes_group_expansion_and_leaf_selection() -> anyhow::Result<()> {
    use apex::runtime::{ListSection, Reactive, SectionList};

    let graph = Reactive::default();
    let model = SectionList::new(
        &graph,
        vec![
            ListSection::new("a", "Group A", 1),
            ListSection::new("b", "Empty", 0),
        ],
    )?;
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let build = || {
        Ok::<_, apex::runtime::UiError>(
            model
                .view(24.0, true, |_, _| "Record", |_| {})?
                .height(96.0),
        )
    };
    let size = PhysicalSize::new(200, 120);
    ui.set_view(&mut scene, build()?)?;
    ui.sync(&mut scene, size, 1.0)?;
    let mut bridge = Accessibility::default();
    let initial = bridge.update(&ui, "Apex", 1.0).context("initial tree")?;
    let group = id(&initial, "Group A")?;
    let record = id(&initial, "Record")?;
    assert!(
        initial
            .nodes
            .iter()
            .any(|(_, node)| node.role() == Role::List)
    );
    assert!(initial.nodes.iter().any(|(id, node)| *id == group
        && node.role() == Role::Group
        && node.is_expanded() == Some(true)
        && node.supports_action(Action::Collapse)
        && node.level().is_none()));
    assert!(
        initial
            .nodes
            .iter()
            .any(|(_, node)| node.label() == Some("Empty")
                && node.role() == Role::Group
                && node.is_expanded().is_none()
                && !node.supports_action(Action::Expand))
    );
    assert!(bridge.perform(&mut ui, request(Action::Click, record, None)));
    assert!(bridge.perform(&mut ui, request(Action::Collapse, group, None)));
    ui.set_view(&mut scene, build()?)?;
    ui.sync(&mut scene, size, 1.0)?;
    let folded = bridge.update(&ui, "Apex", 1.0).context("folded tree")?;
    assert!(folded.nodes.iter().any(|(id, node)| *id == group
        && node.is_expanded() == Some(false)
        && node.supports_action(Action::Expand)));
    assert!(!bridge.perform(&mut ui, request(Action::Click, record, None)));
    assert!(bridge.perform(&mut ui, request(Action::Expand, group, None)));
    ui.set_view(&mut scene, build()?)?;
    ui.sync(&mut scene, size, 1.0)?;
    let unfolded = bridge.update(&ui, "Apex", 1.0).context("unfolded tree")?;
    assert!(
        unfolded
            .nodes
            .iter()
            .any(|(_, node)| node.label() == Some("Record")
                && node.role() == Role::ListItem
                && node.is_selected() == Some(true))
    );
    Ok(())
}

#[test]
fn log_accesskit_scroll_and_live_errors_keep_a_stable_announcement_node() -> anyhow::Result<()> {
    use apex::runtime::accesskit::{Live, ScrollUnit};
    use apex::runtime::{Log, LogEntry, LogLevel, Reactive};

    let graph = Reactive::default();
    let log = Log::new(&graph, 100);
    log.extend((0..8).map(|i| LogEntry::new(LogLevel::Info, i.to_string())));
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let sync = |ui: &mut Ui, scene: &mut Scene| -> anyhow::Result<()> {
        ui.set_view(scene, log.view(20.0)?.height(100.0))?;
        ui.sync(scene, SIZE, 1.0)?;
        Ok(())
    };
    sync(&mut ui, &mut scene)?;
    let mut bridge = Accessibility::default();
    let initial = bridge.update(&ui, "Log", 1.0).context("initial tree")?;
    let (scroll, viewport) = initial
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::ScrollView)
        .context("log viewport")?;
    assert!(viewport.supports_action(Action::Focus));
    assert!(bridge.perform(
        &mut ui,
        request(
            Action::ScrollUp,
            *scroll,
            Some(ActionData::ScrollUnit(ScrollUnit::Page))
        )
    ));
    let (alert, blank) = initial
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::Alert)
        .context("stable region")?;
    assert_eq!(blank.live(), Some(Live::Assertive));
    assert!(blank.is_live_atomic());
    assert_eq!(blank.label(), Some(""));

    log.extend([
        LogEntry::new(LogLevel::Error, "earlier"),
        LogEntry::new(LogLevel::Error, "broken"),
    ]);
    sync(&mut ui, &mut scene)?;
    let update = bridge.update(&ui, "Log", 1.0).context("new error update")?;
    assert!(
        update
            .nodes
            .iter()
            .any(|(id, node)| id == alert && node.label() == Some("Error #10: broken"))
    );
    assert!(bridge.update(&ui, "Log", 1.0).is_none());
    log.append(LogLevel::Error, "broken");
    sync(&mut ui, &mut scene)?;
    let update = bridge
        .update(&ui, "Log", 1.0)
        .context("same message is a new error")?;
    assert!(
        update
            .nodes
            .iter()
            .any(|(id, node)| id == alert && node.label() == Some("Error #11: broken"))
    );
    log.set_min_level(LogLevel::Warn);
    sync(&mut ui, &mut scene)?;
    let update = bridge.update(&ui, "Log", 1.0).context("filtered scroll")?;
    assert!(update.nodes.iter().all(|(id, _)| id != alert));
    log.clear();
    sync(&mut ui, &mut scene)?;
    let update = bridge.update(&ui, "Log", 1.0).context("cleared error")?;
    assert!(
        update
            .nodes
            .iter()
            .any(|(id, node)| id == alert && node.label() == Some(""))
    );
    Ok(())
}

#[test]
fn shimmer_visible_only_deadline_and_reduced_motion_preserve_accessibility_tree()
-> anyhow::Result<()> {
    use std::time::{Duration, Instant};

    use apex::runtime::widgets::Shimmer;
    use apex::runtime::{Role as UiRole, SystemPreferences, Theme, UiConfig};

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(
        &mut scene,
        Element::column([
            Shimmer::new(true, 0.0).view(96.0, 32.0, &UiConfig::new()),
            Element::button("Cancel loading", || {}),
        ]),
    )?;
    let start = Instant::now();
    ui.sync_at(&mut scene, SIZE, 1.0, start)?;
    let shimmer = ui
        .view()
        .and_then(|root| ui.children(root))
        .and_then(|children| children.first())
        .copied()
        .context("mounted shimmer")?;
    assert_eq!(ui.role(shimmer), Some(UiRole::Presentation));
    assert!(ui.visible_bounds(shimmer).is_some() && !ui.can_focus(shimmer));
    let mut bridge = Accessibility::default();
    let initial = bridge.update(&ui, "Loading", 1.0).context("initial tree")?;
    assert_eq!(initial.nodes.len(), 3); // Window, group and Cancel loading button.
    let button = id(&initial, "Cancel loading")?;
    assert!(bridge.perform(&mut ui, request(Action::Focus, button, None)));

    let tick = ui
        .animation_deadline()
        .context("first animation deadline")?;
    assert_eq!(tick - start, Duration::from_nanos(16_666_667));
    ui.sync_at(&mut scene, SIZE, 1.0, tick)?;
    let update = bridge.update(&ui, "Loading", 1.0).context("focus update")?;
    assert_eq!(update.focus, button);
    assert!(update.nodes.is_empty());

    assert!(ui.apply_system_preferences(SystemPreferences::new(Theme::LIGHT, true, false)));
    ui.sync_at(&mut scene, SIZE, 1.0, tick)?;
    assert_eq!(ui.animation_deadline(), None);
    assert!(bridge.update(&ui, "Loading", 1.0).is_none());
    assert!(ui.apply_system_preferences(SystemPreferences::new(Theme::LIGHT, false, false)));
    ui.sync_at(&mut scene, SIZE, 1.0, tick)?;
    assert!(ui.animation_deadline().is_some());

    assert!(ui.set_visual_translation(shimmer, [0.0, 500.0]));
    ui.sync_at(&mut scene, SIZE, 1.0, tick)?;
    assert!(ui.visible_bounds(shimmer).is_none());
    assert_eq!(ui.animation_deadline(), None);
    assert!(ui.set_visual_translation(shimmer, [0.0, 0.0]));
    ui.sync_at(&mut scene, SIZE, 1.0, tick)?;
    assert!(ui.animation_deadline().is_some());
    ui.set_view(&mut scene, Element::button("Done", || {}))?;
    ui.sync_at(&mut scene, SIZE, 1.0, tick)?;
    assert_eq!(ui.animation_deadline(), None);
    Ok(())
}

#[test]
fn code_editor_accesskit_selection_uses_committed_multiline_runs() -> anyhow::Result<()> {
    use apex::runtime::accesskit::{TextPosition, TextSelection};
    use apex::runtime::widgets::CodeEditor;

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let editor = CodeEditor::new("ab\n界末");
    ui.set_view(&mut scene, editor.view("Source", false).height(110.0))?;
    ui.sync(&mut scene, SIZE, 1.0)?;
    let mut bridge = Accessibility::default();
    let tree = bridge.update(&ui, "Apex", 1.0).context("tree")?;
    let field = id(&tree, "Source")?;
    let (_, input) = tree
        .nodes
        .iter()
        .find(|(id, _)| *id == field)
        .context("editor")?;
    assert_eq!(input.role(), Role::MultilineTextInput);
    let run = |value| {
        tree.nodes
            .iter()
            .find(|(_, node)| node.role() == Role::TextRun && node.value() == Some(value))
            .map(|(id, _)| *id)
            .context("line run")
    };
    let select = request(
        Action::SetTextSelection,
        field,
        Some(ActionData::SetTextSelection(TextSelection {
            anchor: TextPosition {
                node: run("ab\n")?,
                character_index: 1,
            },
            focus: TextPosition {
                node: run("界末")?,
                character_index: 1,
            },
        })),
    );
    assert!(bridge.perform(&mut ui, request(Action::Focus, field, None)));
    assert!(bridge.perform(&mut ui, select.clone()));
    assert_eq!(ui.clipboard_selection().as_deref(), Some("b\n界"));
    assert!(ui.edit_text(TextCommand::Preedit {
        text: "uncommitted",
        cursor: Some((0, 2))
    }));
    ui.sync(&mut scene, SIZE, 1.0)?;
    assert!(!bridge.perform(&mut ui, select));
    let delta = bridge.update(&ui, "Apex", 1.0).context("selection delta")?;
    let input = delta
        .nodes
        .iter()
        .find(|(id, _)| *id == field)
        .map(|(_, node)| node)
        .context("updated editor")?;
    assert_eq!(
        input.description(),
        Some("Line 2, column 2; selection bytes 1–6 (UTF-8)")
    );
    let selection = input.text_selection().context("selection")?;
    assert_eq!(selection.anchor.node, run("ab\n")?);
    assert_eq!(selection.focus.node, run("界末")?);
    assert!(!delta.nodes.iter().any(|(_, node)| {
        node.value()
            .is_some_and(|value| value.contains("uncommitted"))
    }));
    assert!(ui.ime_area().is_some());
    ui.set_view(&mut scene, editor.view("Source", true).height(110.0))?;
    ui.sync(&mut scene, SIZE, 1.0)?;
    let delta = bridge.update(&ui, "Apex", 1.0).context("readonly delta")?;
    let input = delta
        .nodes
        .iter()
        .find(|(id, _)| *id == field)
        .map(|(_, node)| node)
        .context("readonly editor")?;
    assert!(input.is_read_only());
    let write = request(
        Action::SetValue,
        field,
        Some(ActionData::Value("overwrite".into())),
    );
    assert!(!bridge.perform(&mut ui, write));
    assert_eq!(editor.text(), "ab\n界末");
    Ok(())
}

#[test]
fn agenda_accesskit_exposes_selected_days_and_add_actions() -> anyhow::Result<()> {
    use std::cell::RefCell;

    use apex::components::widgets::{AgendaEntry, AgendaEvent, AgendaView, CalendarDate};
    use apex::runtime::{Reactive, ViewHost};

    let graph = Reactive::default();
    let day = CalendarDate::new(2024, 12, 31).context("day")?;
    let next = CalendarDate::new(2025, 1, 1).context("next")?;
    let agenda = AgendaView::new(
        &graph,
        [
            AgendaEntry::new(day, "Review"),
            AgendaEntry::new(next, "Release"),
        ],
        None,
    );
    let events = Rc::new(RefCell::new(Vec::new()));
    let mut host = ViewHost::new(graph, {
        let events = Rc::clone(&events);
        move || {
            let (agenda, events) = (agenda.clone(), Rc::clone(&events));
            Element::component(move |_| {
                let events = Rc::clone(&events);
                agenda.view(move |event| events.borrow_mut().push(event))
            })
        }
    });
    let mut scene = Scene::default();
    host.sync(&mut scene, SIZE, 1.0)?;
    let mut bridge = Accessibility::default();
    let initial = bridge
        .update(host.ui().context("agenda ui")?, "Apex", 1.0)
        .context("agenda tree")?;
    let heading = id(&initial, "2025-01-01")?;
    let entry = id(&initial, "Release")?;
    let add = id(&initial, "Add event")?;
    let find = |id| {
        initial
            .nodes
            .iter()
            .find(|(child, _)| *child == id)
            .map(|(_, node)| node)
            .context("node")
    };
    assert!(
        initial
            .nodes
            .iter()
            .any(|(_, node)| node.role() == Role::List
                && node.children().contains(&heading)
                && node.children().contains(&entry))
    );
    assert_eq!(find(heading)?.role(), Role::Heading);
    assert_eq!(find(heading)?.level(), Some(1));
    assert_eq!(find(entry)?.role(), Role::ListItem);
    assert_eq!(find(heading)?.is_selected(), Some(false));
    assert!(find(add)?.is_disabled());
    assert!(!bridge.perform(
        host.ui_mut().context("agenda")?,
        request(Action::Click, add, None)
    ));
    assert!(bridge.perform(
        host.ui_mut().context("agenda")?,
        request(Action::Click, heading, None)
    ));
    host.sync(&mut scene, SIZE, 1.0)?;
    let delta = bridge
        .update(host.ui().context("agenda ui")?, "Apex", 1.0)
        .context("selection update")?;
    for expected in [heading, entry] {
        assert!(
            delta
                .nodes
                .iter()
                .any(|(id, node)| *id == expected && node.is_selected() == Some(true))
        );
    }
    assert!(bridge.perform(
        host.ui_mut().context("agenda")?,
        request(Action::Click, add, None)
    ));
    assert_eq!(
        *events.borrow(),
        [AgendaEvent::Select(next), AgendaEvent::Add(next)]
    );
    Ok(())
}

#[test]
fn splash_projects_named_modal_and_progress_without_background_actions() -> anyhow::Result<()> {
    use apex::components::UiConfig;
    use apex::components::widgets::SplashScreen;
    use apex::reactive::Reactive;

    let graph = Reactive::default();
    let splash = SplashScreen::new(&graph, "Apex launch", "Loading workspace", false, |_| {});
    let mut host = apex::runtime::ViewHost::new(graph, {
        let splash = splash.clone();
        move || {
            splash.view(
                Element::button("Open document", || {}),
                &UiConfig::default(),
            )
        }
    });
    splash.set_progress(0.375);
    let mut scene = Scene::default();
    let now = std::time::Instant::now();
    host.sync_at(&mut scene, SIZE, 1.0, now)?;
    let mut bridge = Accessibility::default();
    let mounted = bridge
        .update(host.ui().context("modal UI")?, "Apex", 1.0)
        .context("initial semantics")?;
    let (dialog_id, dialog) = mounted
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::Dialog)
        .context("dialog")?;
    assert!(dialog.is_modal());
    assert_eq!(dialog.label(), Some("Apex launch"));
    assert_eq!(mounted.focus, *dialog_id);
    assert!(id(&mounted, "Open document").is_err());
    let (_, progress) = mounted
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::ProgressIndicator)
        .context("progress")?;
    assert_eq!(progress.label(), Some("Loading 37%"));
    assert_eq!(progress.numeric_value(), Some(0.375));
    assert_eq!(progress.min_numeric_value(), Some(0.0));
    assert_eq!(progress.max_numeric_value(), Some(1.0));
    assert!(progress.is_read_only());
    splash.set_progress(1.0);
    host.sync_at(&mut scene, SIZE, 1.0, now)?;
    let revealed = bridge
        .update(host.ui().context("revealed UI")?, "Apex", 1.0)
        .context("reveal semantics")?;
    assert!(id(&revealed, "Open document").is_ok());
    assert!(id(&revealed, "Apex launch").is_err());
    Ok(())
}

#[test]
fn shared_element_projects_one_focused_target_then_snaps_under_reduced_motion() -> anyhow::Result<()>
{
    use std::time::{Duration, Instant};

    use apex::runtime::{
        Clock, CubicBezier, ManualClock, Rect, SharedElement, SystemPreferences, Theme,
    };

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let from = Rect::from_xywh(12.0, 24.0, 72.0, 32.0).context("from rect")?;
    let to = Rect::from_xywh(112.0, 44.0, 96.0, 40.0).context("to rect")?;
    let mut clock = ManualClock::new(Instant::now());
    let half = Duration::from_millis(50);
    let build = |destination| {
        Element::column([SharedElement::new("open", from, destination)
            .with_timing(2 * half, CubicBezier::new(0.0, 0.0, 1.0, 1.0))
            .view(Element::button("Open", || {}))])
    };
    ui.set_view(&mut scene, build(to))?;
    ui.sync_at(&mut scene, SIZE, 1.0, clock.now())?;
    assert!(
        ui.animation_deadline()
            .is_some_and(|at| at > clock.now() && at < clock.now() + half)
    );
    let mut bridge = Accessibility::default();
    let initial = bridge
        .update(&ui, "Apex", 1.0)
        .context("initial projection")?;
    let open = id(&initial, "Open")?;
    assert!(bridge.perform(&mut ui, request(Action::Focus, open, None)));

    clock.advance(half)?;
    ui.sync_at(&mut scene, SIZE, 1.0, clock.now())?;
    bridge.reset();
    let projection = bridge
        .update(&ui, "Apex", 1.0)
        .context("mid-transition projection")?;
    let buttons: Vec<_> = projection
        .nodes
        .iter()
        .filter(|(_, node)| node.role() == Role::Button)
        .collect();
    assert_eq!(buttons.len(), 1);
    assert_eq!(buttons[0].0, open);
    assert_eq!(buttons[0].1.label(), Some("Open"));
    assert_eq!(
        buttons[0].1.bounds(),
        Some(apex::runtime::accesskit::Rect {
            x0: 62.0,
            y0: 34.0,
            x1: 146.0,
            y1: 70.0
        })
    );
    assert_eq!(projection.focus, open);

    assert!(ui.apply_system_preferences(SystemPreferences::new(Theme::default(), true, false)));
    ui.sync_at(&mut scene, SIZE, 1.0, clock.now())?;
    let open_ui = ui.find_by_key("open").context("mounted control")?;
    assert_eq!(ui.bounds(open_ui), Some(to));
    assert_eq!(ui.animation_deadline(), None);
    let projection = bridge
        .update(&ui, "Apex", 1.0)
        .context("snapped projection")?;
    assert_eq!(id(&projection, "Open")?, open);
    assert_eq!(projection.focus, open);
    ui.set_view(&mut scene, build(from))?;
    ui.sync_at(&mut scene, SIZE, 1.0, clock.now())?;
    assert_eq!(ui.bounds(open_ui), Some(from));
    assert_eq!(ui.animation_deadline(), None);

    assert!(ui.apply_system_preferences(SystemPreferences::new(Theme::default(), false, false)));
    ui.set_view(&mut scene, build(to))?;
    ui.sync_at(&mut scene, SIZE, 1.0, clock.now())?;
    assert!(ui.animation_deadline().is_some());
    ui.set_view(&mut scene, Element::column([]))?;
    ui.sync_at(&mut scene, SIZE, 1.0, clock.now())?;
    assert_eq!(ui.animation_deadline(), None);
    assert_eq!(ui.bounds(open_ui), None);
    Ok(())
}

#[test]
fn icon_button_requires_a_name_and_projects_controlled_loading() -> anyhow::Result<()> {
    use apex::runtime::UiConfig;
    use apex::runtime::accesskit::Toggled;
    use apex::runtime::widgets::{BaseState, IconButtonShape, WidgetSize, icon_button_view};

    let config = UiConfig::default();
    let activations = Rc::new(Cell::new(0));
    let button = |label: &str, state| {
        let activations = activations.clone();
        icon_button_view(
            "X",
            label,
            WidgetSize::Md,
            IconButtonShape::Square,
            state,
            &config,
            move || activations.set(activations.get() + 1),
        )
    };
    let base = BaseState::new();
    assert!(button(" \t\u{3000}", base).is_err());
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let mut bridge = Accessibility::default();
    let mut stable = None;
    for (state, disabled, busy, selected) in [
        (base, false, false, false),
        (base.with_loading(true), true, true, false),
        (base.with_disabled(true), true, false, false),
        (base.with_selected(true), false, false, true),
    ] {
        ui.set_view(&mut scene, button("  Open file  ", state)?)?;
        ui.sync(&mut scene, SIZE, 1.0)?;
        let update = bridge
            .update(&ui, "Apex", 1.0)
            .context("icon state update")?;
        let button = id(&update, "Open file")?;
        assert_eq!(*stable.get_or_insert(button), button);
        let (_, node) = update
            .nodes
            .iter()
            .find(|(id, _)| *id == button)
            .context("icon node")?;
        assert_eq!(node.role(), Role::Button);
        assert!(node.children().is_empty());
        assert!(node.value().is_none());
        assert_eq!(node.is_disabled(), disabled);
        assert_eq!(node.is_busy(), busy);
        assert_eq!(node.toggled(), selected.then_some(Toggled::True));
        assert_eq!(node.supports_action(Action::Click), !disabled);
        assert_eq!(
            bridge.perform(&mut ui, request(Action::Click, button, None)),
            !disabled
        );
    }
    assert_eq!(activations.get(), 2);
    Ok(())
}

#[test]
fn tree_view_accesskit_exposes_multi_selection_loading_and_actions() -> anyhow::Result<()> {
    use apex::runtime::{Reactive, TreeEntry, TreeView, TreeViewEvent};

    let graph = Reactive::default();
    let model = TreeView::new(
        &graph,
        vec![TreeEntry::new("root", "Remote", 0).with_lazy_children()],
        true,
    )?;
    assert!(model.set_selected("root", true));
    let events = Rc::new(std::cell::RefCell::new(Vec::new()));
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let build = || {
        let events = Rc::clone(&events);
        Ok::<_, apex::runtime::UiError>(
            model
                .view("Documents", 24.0, move |event| {
                    events.borrow_mut().push(event)
                })?
                .height(96.0),
        )
    };
    ui.set_view(&mut scene, build()?)?;
    ui.sync(&mut scene, SIZE, 1.0)?;
    let mut bridge = Accessibility::default();
    let initial = bridge.update(&ui, "Apex", 1.0).context("tree")?;
    let tree = id(&initial, "Documents")?;
    let branch = id(&initial, "Remote")?;
    assert!(
        initial.nodes.iter().any(|(id, node)| *id == tree
            && node.role() == Role::Tree
            && node.is_multiselectable())
    );
    assert!(initial.nodes.iter().any(|(id, node)| *id == branch
        && node.role() == Role::TreeItem
        && node.level() == Some(0)
        && node.is_selected() == Some(true)
        && node.is_expanded() == Some(false)
        && !node.is_busy()
        && node.supports_action(Action::Expand)));
    assert!(bridge.perform(&mut ui, request(Action::Expand, branch, None)));
    ui.set_view(&mut scene, build()?)?;
    ui.sync(&mut scene, SIZE, 1.0)?;
    let loading = bridge.update(&ui, "Apex", 1.0).context("loading")?;
    assert!(loading.nodes.iter().any(|(id, node)| *id == branch
        && node.is_busy()
        && node.is_selected() == Some(true)
        && node.is_expanded() == Some(true)
        && node.supports_action(Action::Collapse)));
    let Some(TreeViewEvent::Load { request: load, .. }) = events.borrow_mut().pop() else {
        anyhow::bail!("expected deferred children event");
    };
    assert!(model.complete_load(
        "root",
        load,
        Some(vec![TreeEntry::new("doc", "Document", 0)])
    )?);
    ui.set_view(&mut scene, build()?)?;
    ui.sync(&mut scene, SIZE, 1.0)?;
    let loaded = bridge.update(&ui, "Apex", 1.0).context("loaded")?;
    let child = id(&loaded, "Document")?;
    assert!(
        loaded
            .nodes
            .iter()
            .any(|(id, node)| *id == branch && !node.is_busy())
    );
    assert!(loaded.nodes.iter().any(|(id, node)| *id == child
        && node.role() == Role::TreeItem
        && node.level() == Some(1)
        && node.is_selected() == Some(false)
        && node.is_expanded().is_none()));
    assert!(bridge.perform(&mut ui, request(Action::Focus, child, None)));
    assert!(bridge.perform(&mut ui, request(Action::Click, child, None)));
    assert_eq!(
        events.borrow().as_slice(),
        &[TreeViewEvent::Activate("doc".into())]
    );
    Ok(())
}

#[test]
fn panel_accesskit_reports_named_disclosure_and_removes_collapsed_content() -> anyhow::Result<()> {
    use apex::components::{
        Event, UiConfig,
        widgets::{PanelModel, panel_view},
    };

    let expanded = Rc::new(Cell::new(false));
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let build = || {
        let expanded = Rc::clone(&expanded);
        panel_view(
            "Settings",
            Element::button("Apply", || {}),
            PanelModel::Collapsible {
                expanded: expanded.get(),
                on_toggle: Event::new(move |next| expanded.set(next)),
            },
            &UiConfig::default(),
        )
    };
    let mut bridge = Accessibility::default();
    let mut header = None;
    let mut apply = None;
    for open in [false, true, false] {
        ui.set_view(&mut scene, build())?;
        ui.sync(&mut scene, SIZE, 1.0)?;
        let update = bridge.update(&ui, "Apex", 1.0).context("panel update")?;
        let button = id(&update, "Settings")?;
        assert_eq!(*header.get_or_insert(button), button);
        assert!(update.nodes.iter().any(|(id, node)| *id == button
            && node.role() == Role::Button
            && node.is_expanded() == Some(open)
            && node.supports_action(Action::Click)));
        if open {
            apply = Some(id(&update, "Apply")?);
        } else {
            assert!(id(&update, "Apply").is_err());
            if let Some(apply) = apply {
                assert!(!bridge.perform(&mut ui, request(Action::Click, apply, None)));
            }
        }
        assert!(bridge.perform(&mut ui, request(Action::Click, button, None)));
        assert_eq!(expanded.get(), !open);
    }
    Ok(())
}

#[test]
fn thing_accesskit_keeps_reading_order_and_only_nested_controls_in_tab_order() -> anyhow::Result<()>
{
    use apex::components::{
        UiConfig,
        widgets::{Thing, key_value},
    };

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let config = UiConfig::default();
    ui.set_view(
        &mut scene,
        Element::column([
            Thing::new("Empty details")
                .with_description(" ")
                .view(&config),
            Thing::new("Network")
                .with_description("Connected")
                .with_leading(
                    Element::text("Decorative star").with_role(apex::runtime::Role::Presentation),
                )
                .with_content(
                    Element::column([
                        key_value("Mode", "Wired", &config),
                        Element::button("Inspect", || {}),
                    ]),
                    false,
                )
                .view(&config),
            Element::button("Next", || {}),
        ]),
    )?;
    ui.sync(&mut scene, SIZE, 1.0)?;
    let mut bridge = Accessibility::default();
    let update = bridge.update(&ui, "Apex", 1.0).context("thing tree")?;
    let empty = id(&update, "Empty details")?;
    let heading = id(&update, "Network")?;
    let inspect = id(&update, "Inspect")?;
    let next = id(&update, "Next")?;
    let nodes: std::collections::BTreeMap<_, _> =
        update.nodes.iter().map(|(id, node)| (*id, node)).collect();
    let mut pending = vec![update.tree.as_ref().context("tree root")?.root];
    let mut order = Vec::new();
    while let Some(id) = pending.pop() {
        let node = nodes.get(&id).context("child in tree")?;
        if id == empty || id == heading {
            assert_eq!(node.role(), Role::Heading);
            assert!(!node.supports_action(Action::Focus));
        }
        order.extend(node.label().or_else(|| node.value()));
        pending.extend(node.children().iter().rev().copied());
    }
    assert_eq!(
        order,
        [
            "Apex",
            "Empty details",
            "Network",
            "Connected",
            "Mode",
            "Wired",
            "Inspect",
            "Next"
        ]
    );
    assert!(ui.focus_next(false));
    assert_eq!(
        bridge
            .update(&ui, "Apex", 1.0)
            .context("inspect focus")?
            .focus,
        inspect
    );
    assert!(ui.focus_next(false));
    assert_eq!(
        bridge.update(&ui, "Apex", 1.0).context("next focus")?.focus,
        next
    );
    Ok(())
}

#[test]
fn number_animation_accesskit_reduces_motion_without_live_intermediate_values() -> anyhow::Result<()>
{
    use std::time::{Duration, Instant};

    use apex::components::{Event, SystemPreferences, Theme, UiConfig, widgets::NumberAnimation};

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let finished = Rc::new(Cell::new(None));
    ui.set_view(
        &mut scene,
        NumberAnimation::new(f64::NAN, 80.0, Duration::from_millis(200))
            .with_formatter(|value| format!("{value:.1} dB"))
            .on_finish(Event::new({
                let finished = finished.clone();
                move |value| finished.set(Some(value))
            }))
            .view(&UiConfig::default()),
    )?;
    let mut bridge = Accessibility::default();
    let now = Instant::now();
    ui.sync_at(&mut scene, SIZE, 1.0, now)?;
    let initial = bridge.update(&ui, "Apex", 1.0).context("initial readout")?;
    let value_id = |update: &TreeUpdate, value: &str| {
        update
            .nodes
            .iter()
            .find(|(_, node)| node.role() == Role::Label && node.value() == Some(value))
            .map(|(id, _)| *id)
            .with_context(|| format!("readout '{value}'"))
    };
    let target = value_id(&initial, "0.0 dB")?;
    assert!(ui.animation_deadline().is_some());
    let half = now + Duration::from_millis(100);
    ui.sync_at(&mut scene, SIZE, 1.0, half)?;
    assert_eq!(finished.get(), None);
    let middle = bridge.update(&ui, "Apex", 1.0).context("middle readout")?;
    assert_eq!(value_id(&middle, "40.0 dB")?, target);
    assert!(ui.apply_system_preferences(SystemPreferences::new(Theme::LIGHT, true, false)));
    ui.sync_at(&mut scene, SIZE, 1.0, half)?;
    let end = bridge.update(&ui, "Apex", 1.0).context("snapped readout")?;
    let end_node = end
        .nodes
        .iter()
        .find(|(id, _)| *id == target)
        .context("retained label")?;
    assert_eq!(end_node.1.value(), Some("80.0 dB"));
    assert_eq!(end_node.1.role(), Role::Label);
    assert_eq!(end_node.1.live(), None);
    assert!(!end_node.1.supports_action(Action::Focus));
    assert_eq!(finished.get(), Some(80.0));
    assert!(ui.animation_deadline().is_none());
    ui.sync_at(&mut scene, SIZE, 1.0, half + Duration::from_secs(1))?;
    assert!(bridge.update(&ui, "Apex", 1.0).is_none());
    Ok(())
}

#[test]
fn spatial_scene_exposes_named_group_with_only_visible_cards() -> anyhow::Result<()> {
    use apex::components::{UiConfig, widgets::SpatialScene};
    use apex::core::Camera3D;

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(
        &mut scene,
        SpatialScene::new(
            "Projects",
            Camera3D::new([0.0, 0.0, 10.0], 60.0, 0.1, 100.0),
            [160.0, 100.0],
        )
        .with_item(
            "open",
            [3.6, 0.0, 6.0],
            [160.0, 160.0],
            Element::button("Open", || {}),
        )
        .with_item(
            "hidden",
            [0.0, 0.0, 12.0],
            [160.0, 160.0],
            Element::button("Hidden", || {}),
        )
        .view(&UiConfig::default()),
    )?;
    ui.sync(&mut scene, SIZE, 1.0)?;
    let update = Accessibility::default()
        .update(&ui, "Apex", 1.0)
        .context("tree update")?;
    let group = id(&update, "Projects")?;
    let open = id(&update, "Open")?;
    assert!(id(&update, "Hidden").is_err());
    let group = &update
        .nodes
        .iter()
        .find(|(id, _)| *id == group)
        .context("group")?
        .1;
    assert_eq!(group.role(), Role::Group);
    assert_eq!(group.children(), &[open]);
    let button = &update
        .nodes
        .iter()
        .find(|(id, _)| *id == open)
        .context("button")?
        .1;
    assert_eq!(button.role(), Role::Button);
    assert!(
        button
            .bounds()
            .is_some_and(|bounds| bounds.x0 < 160.0 && bounds.x1 == 160.0)
    );
    Ok(())
}

#[test]
fn surface_exposes_one_noninteractive_image_across_frame_updates() -> anyhow::Result<()> {
    use apex::components::widgets::Surface;
    use apex::scene::{Bitmap, BitmapFormat};

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let mut surface = Surface::default();
    let view = |surface: &Surface| surface.view("Weather radar", [120.0, 48.0]).key("radar");
    ui.set_view(&mut scene, view(&surface))?;
    ui.sync(&mut scene, SIZE, 1.5)?;
    let mut bridge = Accessibility::default();
    let initial = bridge.update(&ui, "Apex", 1.5).context("image tree")?;
    let (image, node) = initial
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::Image)
        .context("semantic image")?;
    assert_eq!(node.label(), Some("Weather radar"));
    assert!(node.value().is_none());
    assert!(node.children().is_empty());
    let bounds = node.bounds().context("physical image bounds")?;
    assert_eq!(
        [bounds.x0, bounds.y0, bounds.x1, bounds.y1],
        [0.0, 0.0, 180.0, 72.0]
    );
    assert!(!bridge.perform(&mut ui, request(Action::Focus, *image, None)));

    let frame = Bitmap::new(
        PhysicalSize::new(2, 1),
        BitmapFormat::Rgba8Srgb,
        vec![255; 8],
    )?;
    surface.set_frame(Some(frame));
    ui.set_view(&mut scene, view(&surface))?;
    ui.sync(&mut scene, SIZE, 1.5)?;
    assert!(bridge.update(&ui, "Apex", 1.5).is_none());

    // Collapsing an axis does not expose an image or paint a region with stale dimensions.
    ui.set_view(
        &mut scene,
        surface.view("Weather radar", [0.0, 48.0]).key("radar"),
    )?;
    ui.sync(&mut scene, SIZE, 1.5)?;
    let delta = bridge.update(&ui, "Apex", 1.5).context("image removed")?;
    assert!(
        delta
            .nodes
            .iter()
            .all(|(_, node)| node.role() != Role::Image)
    );
    assert!(scene.paint_items().is_empty());
    Ok(())
}

#[test]
fn animated_container_keeps_focus_and_snaps_without_reflow_for_reduced_motion() -> anyhow::Result<()>
{
    use std::time::{Duration, Instant};

    use apex::components::{
        CubicBezier, Event, SystemPreferences, Theme, widgets::AnimatedContainer,
    };
    use apex::core::Color;

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let mut bridge = Accessibility::default();
    let start = Instant::now();
    let half = start + Duration::from_millis(50);
    let finished = Rc::new(Cell::new(0));
    let view = |x, color, opacity| {
        let finished = finished.clone();
        AnimatedContainer::new([100.0, 80.0], color)
            .with_translation([x, 0.0])
            .with_opacity(opacity)
            .with_timing(
                Duration::from_millis(100),
                CubicBezier::new(0.0, 0.0, 1.0, 1.0),
            )
            .on_finish(Event::new(move |()| finished.set(finished.get() + 1)))
            .view([Element::button("Inside", || {}).width(60.0).height(36.0)])
            .key("pane")
            .accessibility_label("Pane")
    };
    let dark = Color::rgb(0, 0, 0);
    let light = Color::rgb(255, 255, 255);
    ui.set_view(&mut scene, view(0.0, dark, 1.0))?;
    ui.sync_at(&mut scene, SIZE, 1.0, start)?;
    let initial = bridge
        .update(&ui, "Apex", 1.0)
        .context("initial semantics")?;
    let button = id(&initial, "Inside")?;
    let group = id(&initial, "Pane")?;
    let entry = initial
        .nodes
        .iter()
        .find(|(id, _)| *id == group)
        .context("named group")?;
    assert_eq!(entry.1.role(), Role::Group);
    assert_eq!(entry.1.children(), &[button]);
    assert!(!entry.1.supports_action(Action::Focus));
    assert!(bridge.perform(&mut ui, request(Action::Focus, button, None)));
    let layouts = *ui.stats().layouts();

    ui.set_view(&mut scene, view(60.0, light, 0.3))?;
    ui.sync_at(&mut scene, SIZE, 1.0, start)?;
    assert!(ui.animation_deadline().is_some());
    ui.sync_at(&mut scene, SIZE, 1.0, half)?;
    let middle = bridge
        .update(&ui, "Apex", 1.0)
        .context("moving semantics")?;
    let x = |update: &TreeUpdate| {
        update
            .nodes
            .iter()
            .find(|(id, _)| *id == button)
            .and_then(|(_, node)| node.bounds())
            .map(|rect| rect.x0)
            .context("button bounds")
    };
    assert_eq!(x(&middle)? - x(&initial)?, 30.0);
    assert_eq!(middle.focus, button);
    assert_eq!(finished.get(), 0);
    assert!(ui.apply_system_preferences(SystemPreferences::new(Theme::LIGHT, true, false)));
    ui.sync_at(&mut scene, SIZE, 1.0, half)?;
    let snapped = bridge
        .update(&ui, "Apex", 1.0)
        .context("snapped semantics")?;
    assert_eq!(x(&snapped)? - x(&initial)?, 60.0);
    assert_eq!(snapped.focus, button);
    assert_eq!(*ui.stats().layouts(), layouts);
    assert_eq!(finished.get(), 1);
    assert!(ui.animation_deadline().is_none());
    ui.sync_at(&mut scene, SIZE, 1.0, half + Duration::from_secs(1))?;
    assert_eq!(finished.get(), 1);
    assert!(bridge.update(&ui, "Apex", 1.0).is_none());

    assert!(ui.apply_system_preferences(SystemPreferences::new(Theme::LIGHT, false, false)));
    let later = half + Duration::from_secs(2);
    ui.set_view(&mut scene, view(0.0, dark, 1.0))?;
    ui.sync_at(&mut scene, SIZE, 1.0, later)?;
    assert!(ui.animation_deadline().is_some());
    ui.sync_at(&mut scene, PhysicalSize::new(0, 0), 1.0, later)?;
    assert!(ui.animation_deadline().is_none());
    assert_eq!(finished.get(), 1);
    ui.set_view(&mut scene, Element::text("Gone"))?;
    ui.sync_at(&mut scene, SIZE, 1.0, later + Duration::from_secs(1))?;
    assert!(ui.animation_deadline().is_none());
    assert_eq!(finished.get(), 1);

    ui.set_view(
        &mut scene,
        AnimatedContainer::new([f32::NAN, -1.0], dark)
            .with_translation([f32::INFINITY, f32::NAN])
            .with_opacity(f32::NAN)
            .view([]),
    )?;
    ui.sync_at(&mut scene, SIZE, 1.0, later + Duration::from_secs(1))?;
    let collapsed = ui.view().context("collapsed group")?;
    assert!(ui.visible_bounds(collapsed).is_none());
    assert!(ui.animation_deadline().is_none());
    Ok(())
}

#[test]
fn animated_layout_reflows_once_and_preserves_the_focused_semantic_node() -> anyhow::Result<()> {
    use std::time::{Duration, Instant};

    use apex::components::{CubicBezier, SystemPreferences, Theme, widgets::AnimatedLayout};

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let mut bridge = Accessibility::default();
    let start = Instant::now();
    let half = start + Duration::from_millis(50);
    let view = |reverse, animated| {
        let target = Element::button("Retained", || {})
            .width(if reverse { 100.0 } else { 60.0 })
            .height(32.0)
            .key("focus");
        let other = Element::button("Sibling", || {})
            .width(40.0)
            .height(32.0)
            .key("sibling");
        let row = Element::row(if reverse {
            [other, target]
        } else {
            [target, other]
        })
        .key("row")
        .accessibility_label("Layout actions");
        if animated {
            AnimatedLayout::new()
                .with_timing(
                    Duration::from_millis(100),
                    CubicBezier::new(0.0, 0.0, 1.0, 1.0),
                )
                .view(row)
        } else {
            row
        }
    };
    ui.set_view(&mut scene, view(false, false))?;
    ui.sync_at(&mut scene, SIZE, 1.0, start)?;
    ui.set_view(&mut scene, view(false, true))?;
    ui.sync_at(&mut scene, SIZE, 1.0, start)?;
    assert!(ui.animation_deadline().is_none());
    let initial = bridge
        .update(&ui, "Apex", 1.0)
        .context("initial semantics")?;
    let target = id(&initial, "Retained")?;
    let group = id(&initial, "Layout actions")?;
    assert!(
        initial
            .nodes
            .iter()
            .any(|(id, n)| *id == group && n.role() == Role::Group)
    );
    assert!(bridge.perform(&mut ui, request(Action::Focus, target, None)));
    let layouts = *ui.stats().layouts();

    ui.set_view(&mut scene, view(true, true))?;
    ui.sync_at(&mut scene, SIZE, 1.0, start)?;
    assert!(ui.animation_deadline().is_some());
    assert_eq!(*ui.stats().layouts(), layouts + 1);
    ui.sync_at(&mut scene, SIZE, 1.0, half)?;
    assert_eq!(*ui.stats().layouts(), layouts + 1);
    assert_eq!(*ui.stats().last_geometry_nodes(), 2);
    let middle = bridge
        .update(&ui, "Apex", 1.0)
        .context("midpoint semantics")?;
    let horizontal = |update: &TreeUpdate| {
        let rect = update
            .nodes
            .iter()
            .find(|(id, _)| *id == target)
            .and_then(|(_, n)| n.bounds())
            .context("focused bounds")?;
        anyhow::Ok((rect.x0, rect.x1))
    };
    assert_eq!(horizontal(&middle)?, (20.0, 100.0));
    assert_eq!(middle.focus, target);

    assert!(ui.apply_system_preferences(SystemPreferences::new(Theme::LIGHT, true, false)));
    ui.sync_at(&mut scene, SIZE, 1.0, half)?;
    let snapped = bridge
        .update(&ui, "Apex", 1.0)
        .context("reduced motion semantics")?;
    assert_eq!(horizontal(&snapped)?, (40.0, 140.0));
    assert_eq!(snapped.focus, target);
    assert_eq!(*ui.stats().layouts(), layouts + 1);
    assert!(ui.animation_deadline().is_none());

    assert!(ui.apply_system_preferences(SystemPreferences::new(Theme::LIGHT, false, false)));
    ui.set_view(&mut scene, view(false, true))?;
    ui.sync_at(&mut scene, SIZE, 1.0, half)?;
    assert!(ui.animation_deadline().is_some());
    ui.set_view(&mut scene, view(false, false))?;
    ui.sync_at(&mut scene, SIZE, 1.0, half)?;
    assert!(ui.animation_deadline().is_none());
    let removed = bridge
        .update(&ui, "Apex", 1.0)
        .context("unwrapped semantics")?;
    assert_eq!(horizontal(&removed)?, (0.0, 60.0));
    assert_eq!(removed.focus, target);
    Ok(())
}

#[test]
fn particle_system_is_decorative_and_pauses_while_reduced_or_out_of_view() -> anyhow::Result<()> {
    use std::time::{Duration, Instant};

    use apex::components::{
        SystemPreferences, Theme,
        widgets::{ParticleEmitter, ParticleSystem},
    };

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let mut bridge = Accessibility::default();
    let start = Instant::now();
    let emitter = ParticleEmitter::new([20.0; 2], 20.0, 60.0, 0.0, 1.0);
    let spec = ParticleSystem::new(emitter, 4, 7).with_burst(1);
    let view = |particle: Option<ParticleSystem>, y| {
        let layer = match particle {
            Some(spec) => spec.view(100.0, 50.0),
            None => Element::column([])
                .width(100.0)
                .height(50.0)
                .with_role(apex::runtime::Role::Presentation),
        };
        Element::column([
            Element::column([]).height(y).flex_shrink(0.0),
            layer
                .flex_shrink(0.0)
                .key("effect")
                .accessibility_label("Decorative particles"),
        ])
    };
    ui.set_view(&mut scene, view(Some(spec), 0.0))?;
    ui.sync_at(&mut scene, SIZE, 1.0, start)?;
    let id = *ui
        .children(ui.view().context("view")?)
        .context("children")?
        .last()
        .context("layer")?;
    let first = scene.paint_items();
    assert_eq!(first.len(), 1);
    assert_eq!(*first[0].id(), id);
    let first_deadline = ui
        .animation_deadline()
        .context("active animation deadline")?;
    ui.sync_at(&mut scene, SIZE, 1.0, start + Duration::from_millis(100))?;
    let advanced = scene.paint_items();
    assert_eq!(advanced.len(), 3);
    assert_ne!(advanced[0], first[0]);
    assert_ne!(ui.animation_deadline(), Some(first_deadline));
    let semantics = bridge.update(&ui, "Apex", 1.0).context("semantics")?;
    assert!(
        semantics
            .nodes
            .iter()
            .all(|(_, node)| node.label() != Some("Decorative particles"))
    );

    assert!(ui.apply_system_preferences(SystemPreferences::new(Theme::LIGHT, true, false)));
    let paused = start + Duration::from_millis(110);
    ui.sync_at(&mut scene, SIZE, 1.0, paused)?;
    assert!(ui.animation_deadline().is_none());
    assert!(scene.paint_items().is_empty());
    let revision = scene.revision();
    let later = paused + Duration::from_secs(10);
    ui.sync_at(&mut scene, SIZE, 1.0, later)?;
    assert_eq!(scene.revision(), revision);
    assert!(ui.apply_system_preferences(SystemPreferences::new(Theme::LIGHT, false, false)));
    ui.sync_at(&mut scene, SIZE, 1.0, later)?;
    assert_eq!(scene.paint_items(), advanced);

    ui.set_view(&mut scene, view(Some(spec), 1000.0))?;
    ui.sync_at(&mut scene, SIZE, 1.0, later)?;
    assert!(ui.visible_bounds(id).is_none());
    assert!(ui.animation_deadline().is_none());
    assert!(scene.paint_items().is_empty());
    ui.set_view(&mut scene, view(Some(spec), 0.0))?;
    ui.sync_at(&mut scene, SIZE, 1.0, later + Duration::from_secs(10))?;
    assert_eq!(scene.paint_items(), advanced);

    ui.set_view(&mut scene, view(None, 0.0))?;
    ui.sync_at(&mut scene, SIZE, 1.0, later + Duration::from_secs(10))?;
    assert!(scene.get(id).is_some());
    assert!(ui.animation_deadline().is_none());
    assert!(scene.paint_items().is_empty());
    Ok(())
}
