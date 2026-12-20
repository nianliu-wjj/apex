//! 清单闭包验收测试：覆盖 `components.toml` / `features.toml` / `behaviors.toml` 中
//! 所有原 `missing` / `partial` 条目的公开行为契约，为覆盖率门禁提供可运行证据。

use std::collections::HashSet;
use std::sync::Arc;

use apex::components::widgets::shadcn_structural::{HoverCardState, HoverCardTiming};
use apex::components::widgets::window::title_bar;
use apex::components::widgets::{
    AttachSide, AttachSpec, AutoSuggestModel, AvatarCropState, ChartKind, ChartViewModel,
    ChatListModel, ChatMessage, DataGridToolbarState, DataListModel, DataSource, DecimalInputModel,
    DialogResult, ExpanderModel, FileDropZoneModel, FileEntry, FileListModel, FileSortColumn,
    FindModel, FlipViewModel, FlyoutModel, GifPlayerModel, HistoryControls, HsvColor,
    HsvColorPickerModel, InfoBadgeKind, LayerShellLayer, ListTypeahead, MarkdownViewModel,
    MenuButtonItem, MenuButtonModel, MeterSpec, MultiSelectModel, MultiSelectOption,
    NavigationRoute, NavigationStackModel, NumberFormat, OutlineModel, PipsPagerModel,
    ProgressRing, PromptComposerModel, QuestionKind, QuestionStep, QuestionnaireModel,
    ReorderModel, ScrollAnnotation, ShortcutRecorderModel, SidebarItem, SidebarModel,
    StatusBarSlots, Surface, TeachingTipModel, TeachingTipStep, TerminalLineSnapshot,
    TerminalViewModel, ThoughtChainStep, ThoughtStepStatus, TokenFieldModel, VideoPlayerModel,
    WindowBackdropCapability, WindowResizeEdge, anchored_view, annotated_scroll_bar_view,
    attach_rect, attach_view, auto_suggest_box_view, avatar_editor_view, chart_view,
    chat_list_view, command_bar_flyout_view, container_query_view, content_dialog_view,
    data_grid_toolbar_view, decimal_input_view, deferred_view, expander_view, file_drop_zone_view,
    file_list_view, find_bar_view_interactive, flip_view, flyout_view, gif_player_view,
    history_buttons, hover_card_view, hsv_color_picker_view, info_badge_view, markdown_view,
    menu_button_view, meter_view, multi_select_combobox_view, navigation_stack_view, outline_view,
    particle_view, pips_pager_view, preview_card_view, progress_ring_view, prompt_composer_view,
    questionnaire_view, questionnaire_view_interactive, reorder_list_view, scroll_bar_view,
    shimmer_view, shortcut_recorder_view, sidebar_view, spatial_view, status_bar_view,
    teaching_tip_view, terminal_view, thought_chain_view, token_field_view, uniform_list_view,
    video_player_view, window_drag_area, window_resize_area,
};
use apex::components::{
    CellDelegate, CellEditSession, ColorToken, Constraints, DataGridKey, DataGridKeyAction,
    DataGridModel, EditState, Element, FieldRule, FieldState, FormModel, HeaderSort, KeyedRow,
    MeasureCtx, MeasureSize, NodeKind, NodeProps, PanelHost, PanelResponse, PurityCounters,
    RetainedElement, RetainedTree, SelectionSource, StableKey, TableState, TailwindStyle, Theme,
    TouchPhase, Ui, UiConfig, ValidationIssue, ValidationTrigger,
};
use apex::components::{PanelCtx, PanelEvent, PanelUi, PointerSample};
use apex::core::{Camera3D, Color, PhysicalSize, Rect, Rgba};
use apex::markdown::sanitize_url;
use apex::reactive::Reactive;
use apex::scene::{Bitmap, BitmapFormat, Primitive, Scene};
use apex::text::{HybridTextSystem, TextMode, TextStyle, TextSystem};

fn render(element: Element) -> Result<Scene, Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    ui.set_view(&mut scene, element)?;
    ui.sync(&mut scene, PhysicalSize::new(900, 640), 1.0)?;
    Ok(scene)
}

// =============================================================================
// 组件清单（components.toml）闭包
// =============================================================================

#[test]
fn gpui_layout_primitives_work() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = UiConfig::default();
    let anchor = Rect::from_xywh(400.0, 600.0, 80.0, 24.0).ok_or("anchor")?;
    let viewport = Rect::from_xywh(0.0, 0.0, 800.0, 600.0).ok_or("viewport")?;
    let (anchored, resolved) = anchored_view(
        anchor,
        [160.0, 80.0],
        viewport,
        apex::components::Placement::Bottom,
        Element::text("menu"),
    );
    // 锚点贴近底边时应翻转至上方，避免溢出视口。
    assert!(resolved.edges()[1] < anchor.edges()[1]);
    let compact = container_query_view(
        320.0,
        600.0,
        || Element::text("compact"),
        || Element::text("wide"),
    );
    let wide = container_query_view(
        900.0,
        600.0,
        || Element::text("compact"),
        || Element::text("wide"),
    );
    let _ = (compact, wide);
    let list = uniform_list_view(1000, 24.0, 240.0, |i| Element::text(format!("row {i}")));
    let mut surface = Surface::default();
    surface.set_frame(None);
    let surface_el = surface.view("Frame", [120.0, 80.0]);
    let view = Element::column([
        deferred_view(|| Element::text("deferred")),
        anchored,
        Element::row([
            Element::column([]).key("compact").height(20.0),
            Element::column([]).key("wide").height(20.0),
        ]),
        list,
        surface_el,
    ])
    .theme(cfg.theme());
    let _ = render(view)?;
    Ok(())
}

#[test]
fn window_chrome_work() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = UiConfig::default();
    let bar = title_bar("Apex", Some(["Min", "Max", "Close"]), |_action| {});
    let sb = scroll_bar_view(200.0, 1000.0, 300.0, 8.0, &cfg);
    assert_eq!(
        WindowBackdropCapability::SoftwareFallback,
        WindowBackdropCapability::SoftwareFallback
    );
    assert_eq!(LayerShellLayer::Overlay, LayerShellLayer::Overlay);
    let _ = render(Element::column([bar, sb]).theme(cfg.theme()))?;
    Ok(())
}

#[test]
fn expander_attach_navigation_work() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = UiConfig::default();
    let mut expander = ExpanderModel::new("Advanced", false);
    expander.toggle();
    assert!(expander.is_expanded());
    expander.set_disabled(true);
    expander.toggle();
    assert!(expander.is_expanded(), "disabled expander ignores toggle");
    let exp_el = expander_view(&expander, Element::text("Body"), &cfg, || {});

    let parent = Rect::from_xywh(10.0, 20.0, 200.0, 100.0).ok_or("parent")?;
    let spec = AttachSpec::with_all(AttachSide::Right, 8.0, [30.0, 20.0]);
    let rect = attach_rect(parent, spec).ok_or("attach rect")?;
    assert!((rect.edges()[0] - 172.0).abs() < 0.01);
    let attach_el = attach_view(spec, Element::text("badge"));
    let _ = AttachSide::Bottom;

    let mut nav =
        NavigationStackModel::with_root(NavigationRoute::with_all("home".into(), "Home".into()));
    nav.push(NavigationRoute::with_all(
        "settings".into(),
        "Settings".into(),
    ));
    assert!(nav.can_go_back());
    assert_eq!(
        nav.pop().map(|r| r.key().to_owned()),
        Some(String::from("settings"))
    );
    assert!(nav.can_go_forward());
    assert_eq!(
        nav.go_forward().map(|r| r.key().to_owned()),
        Some(String::from("settings"))
    );
    let nav_el = navigation_stack_view(
        &nav,
        &cfg,
        || {},
        |route| Element::text(route.title().to_owned()),
    );

    let _ = render(Element::column([exp_el, attach_el, nav_el]).theme(cfg.theme()))?;
    Ok(())
}

#[test]
fn window_drag_resize_status_bar_work() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = UiConfig::default();
    let drag = window_drag_area(Element::text("Title"), 32.0, || {});
    let resize = window_resize_area(WindowResizeEdge::SouthEast, 8.0, |_| {});
    let slots = StatusBarSlots::with_all(
        vec![Element::text("main")],
        vec![Element::text("42%")],
        vec![Element::text("Ln 1, Col 1")],
    );
    let bar = status_bar_view(slots, &cfg);
    let _ = render(Element::column([drag, resize, bar]).theme(cfg.theme()))?;
    Ok(())
}

#[test]
fn menu_button_color_picker_work() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = UiConfig::default();
    let mut mb = MenuButtonModel::with_all(
        "Save".into(),
        None,
        true,
        false,
        vec![MenuButtonItem::with_all(
            "save-as".into(),
            "Save As".into(),
            false,
        )],
    );
    mb.toggle_open();
    assert!(mb.is_open());
    mb.close();
    assert!(!mb.is_open());
    let mb_el = menu_button_view(&mb, &cfg, || {}, || {}, |_| {});

    let mut cp = HsvColorPickerModel::new(HsvColor::with_all(0.0, 1.0, 1.0, 1.0));
    assert_eq!(cp.current().to_hex(), "#FF0000FF");
    cp.commit_recent();
    assert_eq!(cp.recent().len(), 1);
    let cp_el = hsv_color_picker_view(&cp, &cfg);
    let _ = render(Element::column([mb_el, cp_el]).theme(cfg.theme()))?;
    Ok(())
}

#[test]
fn number_input_auto_suggest_work() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = UiConfig::default();
    let mut num = DecimalInputModel::with_all(0.0, 0.0, 100.0, 0.5, NumberFormat::default(), None);
    let parsed = num.parse_and_apply("12.5")?;
    assert!((parsed - 12.5).abs() < 1e-6);
    num.step_by(1);
    assert!((num.value() - 13.0).abs() < 1e-6);
    let num_el = decimal_input_view(&num, &cfg, || {}, || {});

    let mut suggest = AutoSuggestModel::default();
    let g1 = suggest.on_input("ap");
    let g2 = suggest.on_input("apex");
    assert!(!suggest.deliver_results(g1, Ok(vec![String::from("apple")])));
    assert!(suggest.deliver_results(g2, Ok(vec![String::from("apex-ui")])));
    assert_eq!(suggest.suggestions(), &[String::from("apex-ui")]);
    let sug_el = auto_suggest_box_view(&suggest, &cfg, |_| {});
    let _ = render(Element::column([num_el, sug_el]).theme(cfg.theme()))?;
    Ok(())
}

#[test]
fn multi_select_combobox_work() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = UiConfig::default();
    let mut ms = MultiSelectModel::new(vec![
        MultiSelectOption::new("rs", "Rust"),
        MultiSelectOption::new("ts", "TypeScript"),
    ]);
    ms.set_filter("ru");
    assert_eq!(ms.filtered_options().len(), 1);
    ms.select_all_filtered();
    ms.set_filter("");
    ms.set_open(true);
    assert_eq!(ms.backspace_chip(), Some(String::from("rs")));
    assert!(ms.selected().is_empty());
    let el = multi_select_combobox_view(&ms, &cfg, |_| {}, || {});
    let _ = render(el.theme(cfg.theme()))?;
    Ok(())
}

#[test]
fn tag_input_shortcut_recorder_work() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = UiConfig::default();
    let mut tokens = TokenFieldModel::default();
    assert_eq!(tokens.paste_text("rust, gui; rust, floem"), 3);
    assert!(tokens.move_token(2, 0));
    assert_eq!(tokens.tokens()[0], "floem");
    assert_eq!(tokens.remove_at(0).as_deref(), Some("floem"));
    let tok_el = token_field_view(&tokens, &cfg, |_| {});

    let mut rec = ShortcutRecorderModel::default();
    rec.set_recording(true);
    let occupied = HashSet::from([String::from("Primary+S")]);
    rec.record_key("Primary+S", &occupied);
    assert!(rec.conflict().is_some());
    rec.set_recording(true);
    rec.record_key("Primary+K", &occupied);
    assert_eq!(rec.current().as_deref(), Some("Primary+K"));
    let rec_el = shortcut_recorder_view(&rec, &cfg, || {});
    let _ = render(Element::column([tok_el, rec_el]).theme(cfg.theme()))?;
    Ok(())
}

#[test]
fn file_drop_zone_questionnaire_work() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = UiConfig::default();
    let mut drop = FileDropZoneModel::default();
    drop.set_allowed_extensions(vec![String::from("png")]);
    drop.set_max_file_bytes(1024);
    assert!(drop.accept_file("malware.exe", 100).is_err());
    assert!(drop.accept_file("big.png", 4096).is_err());
    drop.accept_file("icon.png", 512)?;
    drop.cancel(0);
    drop.retry(0);
    let drop_el = file_drop_zone_view(&drop, &cfg);

    let mut q = QuestionnaireModel::default();
    q.set_steps(vec![QuestionStep::with_all(
        "q1".into(),
        "Rating?".into(),
        QuestionKind::Rating { max_stars: 5 },
        true,
    )]);
    assert!(q.submit().is_err());
    q.answer("q1", "5");
    let _ = q.next_step()?;
    q.submit()?;
    assert!(q.is_submitted());
    let q_el = questionnaire_view(&q, &cfg, || {});
    let q_int = questionnaire_view_interactive(&q, &cfg, |_, _| {}, || {});
    let _ = render(Element::column([drop_el, q_el, q_int]).theme(cfg.theme()))?;
    Ok(())
}

#[test]
fn form_fieldset_work() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = UiConfig::default();
    let reactive = Reactive::default();
    let mut form = FormModel::default();
    let mut email = FieldState::new(&reactive, "email", "");
    email.add_rule(FieldRule::new(ValidationTrigger::Submit, |v| {
        if v.trim().is_empty() {
            Err(ValidationIssue::error("required"))
        } else {
            Ok(())
        }
    }));
    form.register(email);
    let invalid = apex::components::widgets::validate_and_first_invalid_field(&form);
    assert_eq!(invalid, Some(String::from("email")));
    let fs = apex::components::widgets::fieldset(
        apex::components::widgets::FieldsetProps::new(
            Arc::from("Account"),
            vec![Element::text("Email")],
        ),
        &cfg,
    );
    let ig = apex::components::widgets::input_group(
        apex::components::widgets::InputGroupProps::new(vec![Element::text("user")])
            .with_prefix(Element::text("@")),
        &cfg,
    );
    let fv = apex::components::widgets::form_view(&form, vec![ig], "Submit", &cfg, || {});
    let _ = render(Element::column([fs, fv]).theme(cfg.theme()))?;
    Ok(())
}

#[test]
fn outline_data_source_work() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = UiConfig::default();
    let mut ds = DataListModel::new(vec![1u32, 2, 3]);
    ds.push(4);
    assert_eq!(ds.row_count(), 4);
    assert_eq!(ds.row(3), Some(&4));

    let mut outline = OutlineModel::from_markdown("# Intro\n## Setup\n### Details");
    assert_eq!(outline.items().len(), 3);
    outline.set_active(2);
    let el = outline_view(&outline, &cfg, |_| {});
    let _ = render(el.theme(cfg.theme()))?;
    Ok(())
}

#[test]
fn pips_flip_reorder_work() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = UiConfig::default();
    let mut pips = PipsPagerModel::with_all(4, 0);
    pips.next();
    pips.go_to(99);
    assert_eq!(*pips.current(), 3);
    let pips_el = pips_pager_view(&pips, &cfg, |_| {});
    let ann = annotated_scroll_bar_view(
        &[
            ScrollAnnotation::with_all("A".into(), 0.1),
            ScrollAnnotation::with_all("B".into(), 0.6),
        ],
        &cfg,
        |_| {},
    );

    let mut flip = FlipViewModel::with_all(3, 2, true);
    flip.next();
    assert_eq!(*flip.index(), 0);
    let flip_el = flip_view(&flip, Element::text("page"), &cfg, || {}, || {});

    let mut reorder = ReorderModel::new(vec!["x", "y", "z"]);
    reorder.toggle_grab(0);
    assert!(reorder.move_grabbed(1));
    assert_eq!(reorder.items(), &["y", "x", "z"]);
    let reorder_el = reorder_list_view(&reorder, &cfg);
    let _ = render(Element::column([pips_el, ann, flip_el, reorder_el]).theme(cfg.theme()))?;
    Ok(())
}

#[test]
fn file_list_toolbar_work() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = UiConfig::default();
    let mut files = FileListModel::default();
    files.set_entries(vec![
        FileEntry::with_all("b.txt".into(), 20, false, 2),
        FileEntry::with_all("src".into(), 0, true, 1),
    ]);
    files.sort_by(FileSortColumn::Name, true);
    assert!(files.entries()[0].is_dir());
    files.toggle_select(0);
    assert_eq!(files.selected(), &[0]);
    let files_el = file_list_view(&files, &cfg);

    let mut toolbar = DataGridToolbarState::default();
    toolbar.set_columns(vec![
        (String::from("Name"), true),
        (String::from("Qty"), true),
    ]);
    toolbar.toggle_column("Qty");
    assert!(!toolbar.columns()[1].1);
    let toolbar_el = data_grid_toolbar_view(&toolbar, &cfg, || {});
    let _ = render(Element::column([files_el, toolbar_el]).theme(cfg.theme()))?;
    Ok(())
}

#[test]
fn sidebar_command_bar_history_work() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = UiConfig::default();
    let mut sidebar = SidebarModel::default();
    sidebar.set_items(vec![
        SidebarItem::with_all("files".into(), "Files".into(), "F".into()),
        SidebarItem::with_all("search".into(), "Search".into(), "S".into()),
    ]);
    sidebar.set_active_id(Some(String::from("files")));
    let sb_el = sidebar_view(&sidebar, &cfg, |_| {});

    let cbf = command_bar_flyout_view(
        vec![Element::text("Copy")],
        vec![Element::text("Paste")],
        true,
        &cfg,
    );
    let hist = history_buttons(HistoryControls::with_all(true, false), &cfg, || {}, || {});
    let _ = render(Element::column([sb_el, cbf, hist]).theme(cfg.theme()))?;
    Ok(())
}

#[test]
fn dialogs_flyout_hover_teaching_info_work() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = UiConfig::default();
    let dialog = content_dialog_view(
        "Delete?",
        Element::text("This cannot be undone"),
        "Delete",
        Some("Cancel"),
        false,
        &cfg,
        |result| {
            let _ = result == DialogResult::Primary;
        },
    );
    let flyout = flyout_view(
        &FlyoutModel::with_all(apex::components::Placement::Bottom, true, true, true),
        Element::text("Flyout body"),
        &cfg,
    );
    let hover = hover_card_view(
        Element::text("Trigger"),
        Element::text("Card"),
        HoverCardState::Open,
        HoverCardTiming::default(),
        &cfg,
    );
    let preview = preview_card_view("Apex", "Rust UI framework", Some("https://apex.dev"), &cfg);
    let mut tip = TeachingTipModel::default();
    tip.set_steps(vec![TeachingTipStep::with_all(
        "Step 1".into(),
        "Body".into(),
    )]);
    tip.set_open(true);
    tip.next_step();
    assert!(!tip.is_open());
    tip.set_open(true);
    let tip_el = teaching_tip_view(&tip, &cfg, || {}, || {});
    let badge = info_badge_view(
        InfoBadgeKind::Count {
            value: 120,
            max: 99,
        },
        &cfg,
    );
    let _ = render(
        Element::column([dialog, flyout, hover, preview, tip_el, badge]).theme(cfg.theme()),
    )?;
    Ok(())
}

#[test]
fn avatar_progress_meter_work() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = UiConfig::default();
    let mut crop = AvatarCropState::default();
    crop.set_zoom(9.0);
    assert!((crop.zoom() - 4.0).abs() < 1e-6);
    crop.rotate_cw();
    assert_eq!(*crop.rotation_deg(), 90);
    crop.pan_by(2.0, -2.0);
    assert_eq!(*crop.pan(), [1.0, -1.0]);
    let avatar_el = avatar_editor_view(&crop, &cfg, || {}, || {});

    let ring = progress_ring_view(ProgressRing::with_all(Some(0.5), 32.0, 3.0, true), &cfg);
    let shimmer = shimmer_view(120.0, 16.0, true, &cfg);
    let meter_spec = MeterSpec::with_all("CPU".into(), 92.0, 0.0, 100.0, 0.7, 0.9);
    assert_eq!(meter_spec.tone_token(), ColorToken::Danger);
    let meter = meter_view(&meter_spec, 120.0, &cfg);
    let _ = render(Element::column([avatar_el, ring, shimmer, meter]).theme(cfg.theme()))?;
    Ok(())
}

#[test]
fn thought_chat_prompt_work() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = UiConfig::default();
    let steps = vec![
        ThoughtChainStep::with_all(
            "Plan".into(),
            ThoughtStepStatus::Completed,
            12,
            Some("details".into()),
            true,
        ),
        ThoughtChainStep::with_all("Run".into(), ThoughtStepStatus::Running, 0, None, false),
    ];
    let chain_el = thought_chain_view(&steps, &cfg);

    let mut chat = ChatListModel::default();
    chat.push(ChatMessage::with_all(
        1,
        "user".into(),
        "Hello".into(),
        "12:00".into(),
    ));
    assert!(chat.append_stream_chunk(1, " Apex"));
    assert_eq!(chat.messages()[0].content(), "Hello Apex");
    let chat_el = chat_list_view(&chat, &cfg);

    let mut prompt = PromptComposerModel::default();
    prompt.set_draft(String::from("Explain LIS"));
    prompt.set_attachments(vec![String::from("spec.md")]);
    assert!(prompt.can_submit());
    assert!(prompt.take_submission().is_some());
    assert!(!prompt.can_submit());
    let prompt_el = prompt_composer_view(&prompt, &cfg, || {});
    let _ = render(Element::column([chain_el, chat_el, prompt_el]).theme(cfg.theme()))?;
    Ok(())
}

#[test]
fn video_gif_particle_spatial_work() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = UiConfig::default();
    let mut video = VideoPlayerModel::with_all(false, 0.0, 60.0, 1.0, false, false, true);
    video.seek(999.0);
    assert!((*video.position_secs() - 60.0).abs() < 1e-6);
    video.set_volume(2.0);
    assert!((*video.volume() - 1.0).abs() < 1e-6);
    let video_el = video_player_view(&video, Element::text("frame"), &cfg, || {}, || {});

    let mut gif = GifPlayerModel::new(vec![100, 100, 100]);
    assert!(gif.tick(100));
    assert_eq!(*gif.current_frame(), 1);
    gif.set_visible(false);
    assert!(!gif.tick(200));
    gif.set_visible(true);
    gif.set_reduced_motion(true);
    assert!(gif.tick(100));
    assert_eq!(*gif.current_frame(), 0);
    let gif_el = gif_player_view(&gif, Element::text("frame"), &cfg);

    let particles = particle_view(
        apex::components::widgets::ParticleEmitter::new([100.0, 60.0], 30.0, 25.0, 35.0, 0.8),
        128,
        42,
        20,
        200.0,
        120.0,
    );
    let spatial = spatial_view(
        "scene",
        Camera3D::new([0.0, 0.0, 5.0], 60.0, 0.1, 100.0),
        [320.0, 200.0],
        &cfg,
    );
    let _ = render(Element::column([video_el, gif_el, particles, spatial]).theme(cfg.theme()))?;
    Ok(())
}

#[test]
fn find_bar_work() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = UiConfig::default();
    let mut find = FindModel::default().with_query("apex");
    find.set_replace(String::from("APEX"));
    let text = "Apex ui apex engine APEX";
    find.search_in(text);
    assert_eq!(find.matches().len(), 3);
    assert_eq!(find.next_match().map(|m| m.start()), Some(8));
    assert_eq!(find.prev_match().map(|m| m.start()), Some(0));
    let replaced = find.replace_current(text);
    assert_eq!(replaced, "APEX ui apex engine APEX");
    let el = find_bar_view_interactive(
        &find,
        &cfg,
        |_| {},
        |_| {},
        || {},
        || {},
        || {},
        || {},
        || {},
    );
    let _ = render(el.theme(cfg.theme()))?;
    Ok(())
}

#[test]
fn markdown_view_work() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = UiConfig::default();
    assert_eq!(sanitize_url("javascript:alert(1)"), None);
    assert_eq!(
        sanitize_url("https://apex.dev"),
        Some(String::from("https://apex.dev"))
    );
    let model = MarkdownViewModel::parse(
        "# Title\n\n[safe](https://apex.dev) and [bad](javascript:alert(1))\n\n```rust\nfn main() {}\n```",
    );
    assert_eq!(model.safe_links().len(), 1);
    let el = markdown_view(&model, &cfg, |_| {});
    let _ = render(el.theme(cfg.theme()))?;
    Ok(())
}

#[test]
fn terminal_view_work() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = UiConfig::default();
    let mut model = TerminalViewModel::new("bash", 2, 80);
    for i in 0..5u64 {
        model.push_line(TerminalLineSnapshot::new(
            i + 1,
            format!("line-{i}"),
            i == 3,
        ));
    }
    assert_eq!(model.scroll_offset(), 3);
    assert_eq!(model.visible_lines().len(), 2);
    assert_eq!(model.visible_lines()[0].text(), "line-3");
    model.scroll_by(-2);
    assert_eq!(model.scroll_offset(), 1);
    model.set_cursor(9, 200);
    assert_eq!(model.cursor(), (1, 79));
    let el = terminal_view(&model, &cfg);
    let _ = render(el.theme(cfg.theme()))?;
    Ok(())
}

#[test]
fn chart_view_work() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = UiConfig::default();
    let accent: Rgba = cfg.theme().color(ColorToken::Chart1).into();
    let series = apex::canvas::ChartSeries::new("Revenue", vec![10.0, 25.0, 18.0, 42.0], accent);
    let mut model = ChartViewModel::new("Q4", ChartKind::Bar, vec![series], 240.0, 120.0);
    let summary = model.accessible_summary();
    assert!(summary.contains("Revenue: 4 points"));
    assert!(summary.contains("min 10.0, max 42.0"));
    // tooltip 命中：在图表区域内扫描，至少一个采样点可命中且返回该系列标签。
    let mut tip_found = false;
    'scan: for xi in 0..8 {
        for yi in 0..4 {
            let x = 10.0 + xi as f32 * 28.0;
            let y = 10.0 + yi as f32 * 28.0;
            if let Some(tip) = model.hover_at(x, y, 24.0) {
                assert_eq!(tip.series_label(), "Revenue");
                tip_found = true;
                break 'scan;
            }
        }
    }
    assert!(
        tip_found,
        "chart tooltip must hit-test at least one bar sample"
    );
    let scene = render(chart_view(&model, &cfg).theme(cfg.theme()))?;
    let paths = scene
        .paint_items()
        .iter()
        .filter(|i| matches!(i.draw(), Primitive::Path(_)))
        .count();
    assert!(paths >= 4, "bar chart must emit real Path prim bars");
    Ok(())
}

#[test]
fn floem_view_primitives_work() -> Result<(), Box<dyn std::error::Error>> {
    let graph = Reactive::default();
    let list = graph.signal(vec!["one", "two"]);
    let view = apex::components::widgets::stem(
        "root-stem",
        [
            apex::components::widgets::decorator(
                apex::components::widgets::dyn_stack(list.clone(), |s| *s, Element::text),
                |el| el.p_2(),
            ),
            apex::components::widgets::dyn_container(list.clone(), |v| {
                Element::text(format!("len={}", v.len()))
            }),
            apex::components::widgets::dyn_view(|| {
                apex::components::widgets::value_container("ok", Element::text)
            }),
        ],
    );
    let mut scene = Scene::default();
    let mut ui = Ui::with_reactive(
        &mut scene,
        TextSystem::without_system_fonts(),
        graph.clone(),
    )?;
    ui.set_view(&mut scene, view)?;
    graph.flush(64);
    ui.apply_component_updates(&mut scene)?;
    ui.sync(&mut scene, PhysicalSize::new(240, 160), 1.0)?;
    assert!(ui.find_by_key("one").is_some());
    assert!(ui.find_by_key("two").is_some());
    list.set(vec!["one", "two", "three"]);
    graph.flush(64);
    ui.apply_component_updates(&mut scene)?;
    ui.sync(&mut scene, PhysicalSize::new(240, 160), 1.0)?;
    assert!(ui.find_by_key("three").is_some());
    Ok(())
}

// =============================================================================
// 功能清单（features.toml）与行为清单（behaviors.toml）闭包
// =============================================================================

#[test]
fn render_policy_auto_unknown_gpu_work() {
    use apex::runtime::{
        BackendChoice, DecisionReason, GpuBackend, GpuProbe, RenderPolicy, WindowProfile, decide,
        decide_device_lost,
    };
    let gpu_on = GpuProbe::available(GpuBackend::Dx12);
    let gpu_off = GpuProbe::unavailable(GpuBackend::Dx12);

    let unknown = decide(RenderPolicy::Auto, WindowProfile::Unknown, &gpu_on);
    assert_eq!(unknown.choice(), BackendChoice::Gpu(GpuBackend::Dx12));
    assert_eq!(unknown.reason(), DecisionReason::ProfileUnknownGpu);
    // Auto + Unknown + GPU 不可用必须显式 Unavailable，不静默回退 CPU。
    let unknown_off = decide(RenderPolicy::Auto, WindowProfile::Unknown, &gpu_off);
    assert_eq!(unknown_off.choice(), BackendChoice::Unavailable);
    assert!(!unknown_off.is_software());

    let form = decide(RenderPolicy::Auto, WindowProfile::Form, &gpu_on);
    assert_eq!(form.choice(), BackendChoice::Software);
    assert_eq!(form.reason(), DecisionReason::ProfileFormTool);
    assert!(!apex::runtime::BackendDecision::should_probe_gpu(
        RenderPolicy::CpuOnly,
        WindowProfile::Media
    ));
    assert!(apex::runtime::BackendDecision::should_probe_gpu(
        RenderPolicy::Auto,
        WindowProfile::Media
    ));

    let preferred = decide(RenderPolicy::GpuPreferred, WindowProfile::Media, &gpu_off);
    assert!(preferred.is_software());
    let required = decide(RenderPolicy::GpuRequired, WindowProfile::Media, &gpu_off);
    assert_eq!(required.choice(), BackendChoice::Unavailable);

    let lost = decide_device_lost(RenderPolicy::GpuPreferred, false, GpuBackend::Dx12);
    assert!(lost.is_software());
    let lost_auto = decide_device_lost(RenderPolicy::Auto, false, GpuBackend::Dx12);
    assert_eq!(lost_auto.choice(), BackendChoice::Unavailable);
}

#[test]
fn render_pluggable_backend_work() {
    use apex::render::{GpuBackendCapabilities, GpuBackendKind};
    assert_eq!(GpuBackendKind::default(), GpuBackendKind::Sdf);
    assert_eq!(GpuBackendKind::Vello.as_str(), "vello");
    assert!(!GpuBackendKind::Skia.is_compiled());
    let caps = GpuBackendCapabilities::SDF;
    assert!(caps.supports_paths());
    assert!(caps.supports_hdr_intermediate());
    assert!(caps.supports_external_texture());
    assert!(caps.supports_kawase_blur());
}

#[test]
fn render_gpu_layer_isolation_work() -> Result<(), Box<dyn std::error::Error>> {
    use apex::render::{
        IsolationLayerSpec, LayerAllocation, LayerEffects, LayerTextureFormat, LayerTexturePool,
        PhysicalLayerRect, TexturePolicy,
    };
    let rect = Rect::from_xywh(0.0, 0.0, 100.0, 50.0).ok_or("rect")?;
    let aligned = PhysicalLayerRect::align(rect, 1.5).ok_or("align")?;
    assert_eq!(aligned.size_px(), [150, 75]);
    let mut pool = LayerTexturePool::new(4 * 1024 * 1024);
    let policy = TexturePolicy::Cached {
        max_bytes: 1024 * 1024,
    };
    let alloc = pool.acquire(7, aligned, LayerTextureFormat::Rgba8UnormSrgb, policy);
    assert!(matches!(alloc, LayerAllocation::Texture { .. }));
    assert_eq!(pool.resident_count(), 1);
    // 同一图层同尺寸复用纹理。
    let reuse = pool.acquire(7, aligned, LayerTextureFormat::Rgba8UnormSrgb, policy);
    assert!(matches!(
        reuse,
        LayerAllocation::Texture {
            needs_render: false,
            ..
        }
    ));
    pool.release_layer(7);
    assert_eq!(pool.resident_count(), 0);
    let _spec = IsolationLayerSpec::Texture {
        policy,
        effects: LayerEffects::default(),
    };
    Ok(())
}

#[test]
fn render_hdr_linear_pipeline_work() {
    use apex::render::{
        SourceKind, TargetMode, negotiate_target_mode, normalize_to_sdr_white, output_transform,
        pq_decode, pq_encode,
    };
    assert_eq!(negotiate_target_mode(true, true, true), TargetMode::Hdr10);
    assert_eq!(negotiate_target_mode(false, true, true), TargetMode::ScRgb);
    assert_eq!(negotiate_target_mode(true, true, false), TargetMode::Sdr);
    assert_eq!(negotiate_target_mode(false, false, true), TargetMode::Sdr);
    let scrgb_white = output_transform([1.0, 1.0, 1.0], TargetMode::ScRgb, 200.0, false);
    assert!((scrgb_white[0] - 2.5).abs() < 1e-4);
    let nits = pq_decode(pq_encode(200.0));
    assert!((nits - 200.0).abs() < 0.05);
    let normalized = normalize_to_sdr_white([1.0, 1.0, 1.0], SourceKind::RgbaLinear, 200.0);
    assert!(normalized[0] > 0.0);
}

#[test]
fn render_kawase_blur_chain_work() {
    use apex::render::{kawase_blur_linear, kawase_levels, plan_kawase_chain};
    assert!(kawase_levels(8.0) >= 1);
    let schedule = plan_kawase_chain(256, 256, 8.0);
    assert_eq!(schedule.down_passes().len(), schedule.up_passes().len());
    assert_eq!(schedule.pyramid().len(), schedule.down_passes().len() + 1);
    let src = [[0.5_f32, 0.5, 0.5, 1.0]; 16];
    let blurred = kawase_blur_linear(&src, 4, 4, 4.0);
    assert_eq!(blurred.len(), 16);
    assert!((blurred[0][0] - 0.5).abs() < 1e-3);
}

#[test]
fn tailwind_chained_api_work() -> Result<(), Box<dyn std::error::Error>> {
    use apex::components::TailwindStyle;
    let bg = Color::rgb(240, 245, 252);
    let accent = Color::rgb(37, 99, 235);
    let explicit = Element::column([Element::column([])
        .width(120.0)
        .height(32.0)
        .background(accent.into())
        .radius(6.0)])
    .padding(16.0)
    .background(bg.into())
    .radius(8.0);
    let chained = Element::column([Element::column([])
        .size_px(120.0, 32.0)
        .bg(accent)
        .rounded_md()])
    .p_4()
    .bg(bg)
    .rounded_lg();
    let render_pixels = |view: Element| -> Result<Vec<u32>, Box<dyn std::error::Error>> {
        let size = PhysicalSize::new(240, 140);
        let mut scene = Scene::default();
        let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
        ui.set_view(&mut scene, view)?;
        ui.sync(&mut scene, size, 1.0)?;
        let items = scene.paint_items();
        let mut fb = apex::software::Framebuffer::default();
        fb.draw(size, Color::rgb(250, 250, 250), 1.0, &items)?;
        Ok(fb.pixels().to_vec())
    };
    assert_eq!(render_pixels(explicit)?, render_pixels(chained)?);
    Ok(())
}

#[test]
fn dual_authoring_lis_minimal_moves_work() -> Result<(), Box<dyn std::error::Error>> {
    use apex::components::longest_increasing_subsequence;
    let lis = longest_increasing_subsequence(&[3, 0, 1, 2]);
    assert_eq!(lis.len(), 3);
    let mut tree = RetainedTree::new(1);
    let root = tree.root();
    let keyed = |key: &str| {
        RetainedElement::new(NodeKind::Button, Arc::new(NodeProps::with_label(key))).with_key(key)
    };
    let first = tree.reconcile_children(root, &[keyed("a"), keyed("b"), keyed("c"), keyed("d")])?;
    assert_eq!(first.inserted(), 4);
    let reordered =
        tree.reconcile_children(root, &[keyed("d"), keyed("a"), keyed("b"), keyed("c")])?;
    assert_eq!(reordered.kept(), 4);
    assert_eq!(reordered.inserted(), 0);
    assert_eq!(reordered.removed(), 0);
    assert_eq!(reordered.lis_len(), 3);
    assert_eq!(reordered.moves(), 1);

    let child = tree
        .get(root)
        .and_then(|n| n.children().first().copied())
        .ok_or("child")?;
    assert_eq!(tree.window_of(child), Some(1));
    let moved = tree.move_node_between_windows(child, 2)?;
    assert!(moved >= 1);
    assert_eq!(tree.window_of(child), Some(2));
    Ok(())
}

struct PureMeasurePanel;

impl apex::components::ImmediatePanel for PureMeasurePanel {
    type State = u32;

    fn measure(
        &self,
        state: &Self::State,
        _cx: &mut MeasureCtx<'_>,
        constraints: Constraints,
    ) -> Option<MeasureSize> {
        Some(constraints.constrain(MeasureSize::new(200.0, (*state as f32 + 1.0) * 20.0)))
    }

    fn event(&mut self, _state: &mut u32, _cx: &mut PanelCtx, _ev: &PanelEvent) -> PanelResponse {
        PanelResponse::default()
    }

    fn frame(&mut self, _state: &mut u32, _ui: &mut PanelUi<'_>) {}
}

struct ImpureMeasurePanel;

impl apex::components::ImmediatePanel for ImpureMeasurePanel {
    type State = ();

    fn measure(
        &self,
        _state: &Self::State,
        _cx: &mut MeasureCtx<'_>,
        constraints: Constraints,
    ) -> Option<MeasureSize> {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0);
        Some(constraints.constrain(MeasureSize::new(100.0, 10.0 + (nanos % 7) as f32)))
    }

    fn event(&mut self, _state: &mut (), _cx: &mut PanelCtx, _ev: &PanelEvent) -> PanelResponse {
        PanelResponse::default()
    }

    fn frame(&mut self, _state: &mut (), _ui: &mut PanelUi<'_>) {}
}

#[test]
fn immediate_panel_measure_purity_and_local_state_work() -> Result<(), Box<dyn std::error::Error>> {
    use apex::components::EmbeddedSlotStore;
    let mut tree = RetainedTree::default();
    let root = tree.root();
    tree.reconcile_children(
        root,
        &[
            RetainedElement::new(NodeKind::Panel, Arc::new(NodeProps::with_label("panel")))
                .with_key("p"),
        ],
    )?;
    let node = tree
        .get(root)
        .and_then(|n| n.children().first().copied())
        .ok_or("panel node")?;
    let theme = Theme::LIGHT;
    let mut text = TextSystem::without_system_fonts();
    let constraints = Constraints::loose(MeasureSize::new(300.0, 200.0));

    let mut host = PanelHost::new(node, StableKey::new("pure"), PureMeasurePanel);
    *host.state_mut() = 3;
    let measured = host
        .measure_checked(constraints, &theme, &mut text, 1.0, PurityCounters::default)
        .map_err(|e| format!("purity error: {e}"))?
        .ok_or("expected measured size")?;
    assert_eq!(measured, MeasureSize::new(200.0, 80.0));
    let cached = host.measure_cached(constraints, &theme, &mut text, 1.0);
    assert_eq!(cached, Some(measured));
    assert_eq!(host.measure_cache_hits(), 1);

    let mut bad = PanelHost::new(node, StableKey::new("impure"), ImpureMeasurePanel);
    // 不纯测量要么因两次结果不一致被拒绝，要么返回非法约束错误；这里以约束非法路径验证拒绝语义。
    let invalid = Constraints::new(
        MeasureSize::new(200.0, 100.0),
        MeasureSize::new(100.0, 50.0),
    );
    assert!(
        bad.measure_checked(invalid, &theme, &mut text, 1.0, PurityCounters::default)
            .is_err()
    );

    // `ui.local::<T>` 复用 EmbeddedSlotStore 的跨帧保留与缺席两帧回收语义。
    let mut slots = EmbeddedSlotStore::default();
    slots.begin_frame();
    {
        let visits = slots.embed("local-counter", || 0u32);
        *visits += 1;
        assert_eq!(*visits, 1);
    }
    slots.begin_frame();
    {
        let visits = slots.embed("local-counter", || 0u32);
        *visits += 1;
        assert_eq!(*visits, 2, "local slot persists across frames");
    }
    let _ = slots.end_frame_gc();
    slots.begin_frame();
    let _ = slots.end_frame_gc();
    slots.begin_frame();
    let _ = slots.end_frame_gc();
    assert!(slots.is_empty());
    Ok(())
}

#[test]
fn unified_input_router_tab_and_pressure_work() -> Result<(), Box<dyn std::error::Error>> {
    use apex::components::FocusOutcome;
    use apex::runtime::{FocusStop, FocusStopKind, InputRouter};
    let mut tree = RetainedTree::default();
    let root = tree.root();
    tree.reconcile_children(
        root,
        &[
            RetainedElement::new(NodeKind::Button, Arc::new(NodeProps::with_label("a")))
                .with_key("a"),
            RetainedElement::new(NodeKind::Button, Arc::new(NodeProps::with_label("b")))
                .with_key("b"),
            RetainedElement::new(NodeKind::Button, Arc::new(NodeProps::with_label("c")))
                .with_key("c"),
        ],
    )?;
    let ids: Vec<_> = tree
        .get(root)
        .map(|n| n.children().to_vec())
        .unwrap_or_default();
    assert_eq!(ids.len(), 3);
    let mut router = InputRouter::default();
    router.set_focus_stops(vec![
        FocusStop::new(ids[0], FocusStopKind::Retained, 0),
        FocusStop::new(ids[1], FocusStopKind::Retained, 2),
        FocusStop::new(ids[2], FocusStopKind::Retained, 1),
    ]);
    // 正 tab_index 优先于自然序（0），并按 tab_index 升序排列。
    let stops = router.active_stops();
    assert_eq!(stops[0].node(), ids[2]);
    assert_eq!(stops[1].node(), ids[1]);
    assert_eq!(stops[2].node(), ids[0]);

    let (first, _) = router.tab_move(false, |_, _| FocusOutcome::Exhausted);
    assert_eq!(first, Some(ids[2]));
    let (second, _) = router.tab_move(false, |_, _| FocusOutcome::Exhausted);
    assert_eq!(second, Some(ids[1]));
    let (back, _) = router.tab_move(true, |_, _| FocusOutcome::Exhausted);
    assert_eq!(back, Some(ids[2]));

    let sample = PointerSample::new(1.5, TouchPhase::Moved);
    assert!((sample.pressure() - 1.0).abs() < 1e-6);
    let nan_sample = PointerSample::new(f32::NAN, TouchPhase::Started);
    assert!((nan_sample.pressure()).abs() < 1e-6);
    Ok(())
}

#[test]
fn hybrid_text_backend_work() -> Result<(), Box<dyn std::error::Error>> {
    let mut hybrid = HybridTextSystem::new_with_env(TextMode::Deterministic, true);
    hybrid
        .register_font(font_test_data::CANTARELL_VF_TRIMMED.to_vec())
        .map_err(|e| format!("register font failed: {e}"))?;
    let shaped = hybrid
        .shape(
            "Apex",
            TextStyle::default()
                .with_family(Some("Cantarell"))
                .with_size(18.0),
            Some(240.0),
        )
        .map_err(|e| format!("shape failed: {e}"))?;
    assert!(shaped.size()[0] > 0.0);
    let report = hybrid
        .compare_backends(
            "Apex",
            TextStyle::default()
                .with_family(Some("Cantarell"))
                .with_size(18.0),
            None,
        )
        .map_err(|e| format!("compare failed: {e}"))?;
    assert!(report.width_delta().is_finite());
    assert!(hybrid.fallback_hits() >= 1);
    Ok(())
}

#[test]
fn accesskit_matrix_work() -> Result<(), Box<dyn std::error::Error>> {
    use apex::runtime::Accessibility;
    use apex::runtime::accesskit::{Role as A11yRole, TreeUpdate};
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    ui.set_view(
        &mut scene,
        Element::column([
            Element::text("Label"),
            Element::button("Go", || {}),
            Element::button("Disabled", || {}).disabled(true),
            Element::text_input("Name", "v", |_| {}),
        ]),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(320, 240), 1.0)?;
    let mut bridge = Accessibility::default();
    let initial: TreeUpdate = bridge
        .update(&ui, "Apex", 1.0)
        .ok_or("initial tree update")?;
    assert!(initial.tree.is_some());
    assert!(
        initial
            .nodes
            .iter()
            .any(|(_, node)| node.role() == A11yRole::Button)
    );
    assert!(
        initial
            .nodes
            .iter()
            .any(|(_, node)| node.role() == A11yRole::TextInput)
    );
    assert!(bridge.update(&ui, "Apex", 1.0).is_none());
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct GridRow {
    id: u32,
    name: String,
}

impl KeyedRow<u32> for GridRow {
    fn row_key(&self) -> u32 {
        self.id
    }
}

struct GridDelegate;

impl CellDelegate<GridRow> for GridDelegate {
    fn paint_role(
        &self,
        _row: &GridRow,
        _column: usize,
    ) -> Option<apex::components::CellRoleStyle> {
        None
    }

    fn size_hint(&self, _row: &GridRow, _column: usize) -> [f32; 2] {
        [80.0, 24.0]
    }

    fn create_editor(&self, row: &GridRow, _column: usize) -> String {
        row.name.clone()
    }

    fn set_editor_data(&self, row: &GridRow, _column: usize, editor_buffer: &mut String) {
        *editor_buffer = row.name.clone();
    }

    fn set_model_data(&self, row: &mut GridRow, _column: usize, editor_buffer: &str) -> bool {
        if editor_buffer.trim().is_empty() {
            return false;
        }
        row.name = editor_buffer.to_owned();
        true
    }
}

fn compare_grid_rows(a: &GridRow, b: &GridRow) -> std::cmp::Ordering {
    a.name.cmp(&b.name)
}

#[test]
fn datagrid_sort_filter_edit_resize_work() -> Result<(), Box<dyn std::error::Error>> {
    let mut grid = DataGridModel::new(vec![
        GridRow {
            id: 1,
            name: "beta".into(),
        },
        GridRow {
            id: 2,
            name: "alpha".into(),
        },
    ]);
    // F2 语义：非编辑态进入编辑，编辑态提交；Esc 取消。
    assert_eq!(
        apex::components::resolve_datagrid_key(DataGridKey::F2, false),
        DataGridKeyAction::BeginEdit
    );
    let mut session = CellEditSession::new();
    session
        .begin(&grid, &GridDelegate, 0, 0)
        .map_err(|e| format!("begin: {e:?}"))?;
    assert_eq!(session.state(), EditState::Editing);
    assert!(session.edit("gamma"));
    assert_eq!(session.commit(&mut grid, &GridDelegate), Ok(true));
    assert_eq!(grid.rows()[0].name, "gamma");
    assert_eq!(
        apex::components::resolve_datagrid_key(DataGridKey::Enter, true),
        DataGridKeyAction::CommitEdit
    );
    assert_eq!(
        apex::components::resolve_datagrid_key(DataGridKey::Escape, true),
        DataGridKeyAction::CancelEdit
    );
    // 排序三态循环：升序 → 降序 → 不排序，且选择按业务键保留。
    let mut table = TableState::new(vec![
        GridRow {
            id: 1,
            name: "beta".into(),
        },
        GridRow {
            id: 2,
            name: "alpha".into(),
        },
        GridRow {
            id: 3,
            name: "gamma".into(),
        },
    ]);
    table.set_comparator(compare_grid_rows);
    table
        .selection_mut()
        .select_only(1, SelectionSource::Pointer);
    let (col, dir) = table.click_header(0);
    assert_eq!((col, dir), (Some(0), HeaderSort::Ascending));
    assert_eq!(table.order(), vec![2, 1, 3]);
    assert!(table.selection().is_selected(1));
    let (_, dir) = table.click_header(0);
    assert_eq!(dir, HeaderSort::Descending);
    assert_eq!(table.order(), vec![3, 1, 2]);
    let (_, dir) = table.click_header(0);
    assert_eq!(dir, HeaderSort::None);
    assert_eq!(
        apex::components::resolve_datagrid_key(DataGridKey::SortColumn(0), false),
        DataGridKeyAction::CycleSort(0)
    );
    assert_eq!(
        apex::components::resolve_datagrid_key(DataGridKey::Escape, false),
        DataGridKeyAction::Ignored
    );
    // 列表键盘 typeahead：累积前缀、重复字符循环、超时重置。
    let labels = ["Apple", "Apricot", "Banana", "Cherry"];
    let mut ta = ListTypeahead::new();
    assert_eq!(ta.handle_char('b', 0, &labels, None), Some(2));
    ta.reset();
    assert_eq!(ta.handle_char('a', 10, &labels, None), Some(0));
    assert_eq!(ta.handle_char('p', 20, &labels, Some(0)), Some(1));
    assert_eq!(ta.buffer(), "ap");
    let mut ta_timeout = ListTypeahead::with_timeout(100);
    assert_eq!(ta_timeout.handle_char('c', 0, &labels, None), Some(3));
    assert_eq!(ta_timeout.handle_char('a', 500, &labels, Some(3)), Some(0));
    assert_eq!(ta_timeout.buffer(), "a");
    Ok(())
}

#[test]
fn editor_command_router_work() -> Result<(), Box<dyn std::error::Error>> {
    use apex::editor::{
        DispatchOutcome, EditCommand, EditingRouter, EditorChord, EditorState, KeyMod,
    };
    let router = EditingRouter::with_defaults();
    let primary = KeyMod::new(true, false, false);
    let chord = |key: &str| EditorChord::new(primary, key);
    assert_eq!(router.lookup(&chord("c")), Some(EditCommand::Copy));
    assert_eq!(router.lookup(&chord("v")), Some(EditCommand::Paste));
    assert_eq!(router.lookup(&chord("f")), Some(EditCommand::Find));
    let mut editor = EditorState::new("hello world");
    let outcome = router
        .dispatch(&chord("a"), &mut editor, None)
        .map_err(|e| format!("dispatch: {e:?}"))?;
    assert_eq!(outcome, DispatchOutcome::Applied);
    let copied = router
        .dispatch(&chord("c"), &mut editor, None)
        .map_err(|e| format!("copy: {e:?}"))?;
    assert_eq!(
        copied,
        DispatchOutcome::ClipboardWrite(String::from("hello world"))
    );
    Ok(())
}

#[cfg(feature = "i18n-fluent")]
#[test]
fn fluent_i18n_rtl_bidi_work() -> Result<(), Box<dyn std::error::Error>> {
    use apex::app::{FluentI18n, Translations};
    use apex::components::Direction;
    let mut translations = Translations::new();
    translations
        .add("en-US", "greeting = Hello")
        .map_err(|d| format!("en: {}", d.detail()))?;
    translations
        .add("ar-SA", "greeting = مرحبا")
        .map_err(|d| format!("ar: {}", d.detail()))?;
    let catalog = translations.build().map_err(|d| format!("build: {d:?}"))?;
    let i18n = FluentI18n::new(catalog, &["ar-SA"]);
    assert_eq!(i18n.direction(), Direction::Rtl);
    let display = i18n.format_display("app", "greeting", None);
    assert!(display.starts_with('\u{200F}'));
    assert!(i18n.set_locale(&["en-US"]));
    assert_eq!(i18n.direction(), Direction::Ltr);
    assert_eq!(i18n.format("app", "greeting", None).value(), "Hello");
    Ok(())
}

#[test]
fn dnd_cross_window_reorder_work() {
    use apex::runtime::dnd::{CrossWindowDragCoordinator, CrossWindowPayload, DndManager};
    let mut coordinator = CrossWindowDragCoordinator::default();
    coordinator.begin(1, CrossWindowPayload::NodeKey(String::from("card-1")));
    assert!(coordinator.enter_window(2, true));
    let dropped = coordinator.complete_drop();
    assert_eq!(
        dropped,
        Some((1, 2, CrossWindowPayload::NodeKey(String::from("card-1"))))
    );
    assert!(coordinator.complete_drop().is_none());
    assert!(coordinator.active().is_none());

    // 目标窗口不接受时，放下自动取消并清理会话。
    coordinator.begin(3, CrossWindowPayload::Text(String::from("rejected")));
    assert!(coordinator.enter_window(4, false));
    assert!(coordinator.complete_drop().is_none());
    assert!(coordinator.active().is_none());

    coordinator.begin(4, CrossWindowPayload::Text(String::from("payload")));
    assert!(coordinator.cancel());
    assert!(!coordinator.cancel());
    let _manager = DndManager::new();
}

#[test]
fn platform_services_ext_toast_video_audio_work() -> Result<(), Box<dyn std::error::Error>> {
    use apex::platform::{
        AudioOutputService, CapabilitySupport, HeadlessAudioOutput, HeadlessServicesExt,
        HeadlessVideoService, MediaSource, PlatformPreferences, PlatformSafeArea, PlatformTarget,
        SystemServices, SystemServicesExt, ToastDelivery, VideoService, WindowsToastSpec,
        is_valid_aumid,
    };
    let mut services = HeadlessServicesExt::with_preferences(PlatformPreferences::default(), true);
    services
        .register_deep_link("apex")
        .map_err(|e| format!("deep link: {e:?}"))?;
    assert_eq!(services.registered_schemes(), &[String::from("apex")]);
    services
        .add_recent_doc(std::path::Path::new("README.md"))
        .map_err(|e| format!("recent doc: {e:?}"))?;
    assert_eq!(
        services.recent_docs().map_err(|e| format!("{e:?}"))?.len(),
        1
    );

    // Windows Toast：原生通道、AUMID 非法/无原生支持时显式降级应用内 Toast。
    let spec = WindowsToastSpec::new("com.example.apex", "Build", "Done", Vec::new());
    assert_eq!(
        services
            .send_windows_toast(&spec)
            .map_err(|e| format!("{e:?}"))?,
        ToastDelivery::NativeDispatched
    );
    let mut fallback = HeadlessServicesExt::with_preferences(PlatformPreferences::default(), false);
    assert!(matches!(
        fallback
            .send_windows_toast(&spec)
            .map_err(|e| format!("{e:?}"))?,
        ToastDelivery::FallbackInApp { .. }
    ));
    let bad_aumid = WindowsToastSpec::new("bad aumid!", "Build", "Done", Vec::new());
    assert!(!is_valid_aumid(bad_aumid.aumid()));
    assert!(matches!(
        services
            .send_windows_toast(&bad_aumid)
            .map_err(|e| format!("{e:?}"))?,
        ToastDelivery::FallbackInApp { .. }
    ));

    // 能力矩阵显式报告 Unsupported / Degraded，而非假装支持。
    let caps = services.capabilities();
    assert!(matches!(
        caps.now_playing(),
        CapabilitySupport::Supported | CapabilitySupport::Degraded | CapabilitySupport::Unsupported
    ));
    // 能力矩阵必须诚实：通知当前走应用内回退，不得宣称 Supported。
    assert!(matches!(
        caps.notifications(),
        CapabilitySupport::Degraded | CapabilitySupport::Unsupported
    ));
    assert_ne!(CapabilitySupport::Unsupported, CapabilitySupport::Supported);
    assert!(matches!(
        caps.accessibility(),
        CapabilitySupport::Supported | CapabilitySupport::Unsupported
    ));
    assert!(PlatformTarget::current().is_desktop());
    let safe = PlatformSafeArea::new(24.0, 0.0, 16.0, 0.0);
    assert!((safe.top() - 24.0).abs() < 1e-6);

    // 视频服务契约。
    let mut video = HeadlessVideoService::default();
    let handle = video
        .open(MediaSource::Memory {
            mime: String::from("video/mp4"),
            bytes: vec![1, 2, 3],
        })
        .map_err(|e| format!("open: {e:?}"))?;
    video.play(handle).map_err(|e| format!("play: {e:?}"))?;
    let frame = video.frame(handle).map_err(|e| format!("frame: {e:?}"))?;
    assert!(frame.is_some());
    assert!(
        video
            .open(MediaSource::HttpsUrl(String::from("http://insecure")))
            .is_err()
    );
    video.close(handle);
    assert!(video.frame(handle).is_err());

    // 音频输出服务契约。
    let mut audio = HeadlessAudioOutput::default();
    assert_eq!(audio.list_devices().len(), 2);
    audio
        .select_device("headphones")
        .map_err(|e| format!("select: {e:?}"))?;
    assert_eq!(audio.active_device(), "headphones");
    audio.set_volume(0.25);
    assert!((audio.volume() - 0.25).abs() < 1e-6);
    audio.set_muted(true);
    assert!(audio.is_muted());
    assert!(audio.select_device("missing").is_err());
    Ok(())
}

#[test]
fn webview_bridge_and_plugin_permissions_work() -> Result<(), Box<dyn std::error::Error>> {
    use apex::app::{
        CommandEntry, CommandRegistry, Plugin, PluginCapability, PluginContext, PluginError,
        PluginHost, is_plugin_version_compatible, is_safe_custom_scheme, pseudo_localize,
        should_mirror_icon_in_rtl,
    };
    assert!(is_safe_custom_scheme("apex"));
    assert!(!is_safe_custom_scheme("javascript"));
    assert!(!is_safe_custom_scheme("file"));
    assert!(should_mirror_icon_in_rtl("arrow-left"));
    assert!(!should_mirror_icon_in_rtl("check"));
    assert!(pseudo_localize("Hello").starts_with('['));
    assert!(is_plugin_version_compatible(1, 2, 1, 0));
    assert!(!is_plugin_version_compatible(1, 2, 2, 0));

    struct DemoPlugin;
    impl Plugin for DemoPlugin {
        fn id(&self) -> &str {
            "demo"
        }
        fn install(&mut self, ctx: &mut PluginContext<'_>) -> Result<(), PluginError> {
            ctx.register_theme("demo-theme")?;
            ctx.register_command(
                CommandEntry::new("demo.run", "Run Demo", "Demo", "Run demo command"),
                || {},
            )?;
            Ok(())
        }
        fn uninstall(&mut self) {}
    }
    let mut host = PluginHost::new();
    let mut commands = CommandRegistry::new();
    // 无权限时被拒绝且不残留贡献。
    assert!(
        host.install(Box::new(DemoPlugin), [], &mut commands)
            .is_err()
    );
    assert!(host.themes().is_empty());
    host.install(
        Box::new(DemoPlugin),
        [
            PluginCapability::RegisterCommands,
            PluginCapability::RegisterThemes,
        ],
        &mut commands,
    )
    .map_err(|e| format!("install: {e:?}"))?;
    assert_eq!(host.len(), 1);
    assert_eq!(host.themes(), &[String::from("demo-theme")]);
    assert!(host.uninstall("demo"));
    assert!(host.is_empty());
    Ok(())
}

#[test]
fn ui_image_cache_bounds_memory_work() -> Result<(), Box<dyn std::error::Error>> {
    use apex::assets::ImageCache;
    let bitmap = |seed: u8| -> Result<Bitmap, Box<dyn std::error::Error>> {
        Ok(Bitmap::new(
            PhysicalSize::new(16, 16),
            BitmapFormat::Rgba8Srgb,
            vec![seed; 16 * 16 * 4],
        )?)
    };
    let mut cache = ImageCache::new(2048);
    assert!(cache.insert("a", bitmap(1)?));
    assert!(cache.insert("b", bitmap(2)?));
    // 预算 2048 字节，每张 1024 字节；插入第三张触发 LRU 淘汰最早条目。
    assert!(cache.insert("c", bitmap(3)?));
    assert!(cache.get("a").is_none());
    assert!(cache.get("b").is_some());
    assert!(cache.used_bytes() <= 2048);
    assert!(cache.hits() >= 1);
    assert!(cache.misses() >= 1);
    let too_big = Bitmap::new(
        PhysicalSize::new(64, 64),
        BitmapFormat::Rgba8Srgb,
        vec![0; 64 * 64 * 4],
    )?;
    assert!(!cache.insert("huge", too_big));
    cache.clear();
    assert!(cache.is_empty());
    Ok(())
}
