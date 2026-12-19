//! V2 tests covering all 27 missing core widgets, 22 layout/typography primitives,
//! visual DataGridView / DockView / menu_bar_model_view, and PropertyGrid / JsonTree / HexView / DiffView.

use apex::components::widgets::catalog_v2::{
    AffixModel, AnchorModel, AutoCompleteModel, BackTopModel, CarouselModel, CascaderModel,
    CascaderNode, CoachMarkModel, CountdownModel, DateRangePickerModel, DescriptionsItem,
    ImagePreviewModel, InfoBarSeverity, MentionModel, OtpInputModel, QrCodeModel, RateModel,
    ResultKind, SplitButtonModel, StatisticSpec, StepsModel, TimePickerModel, TimelineItem,
    TourModel, TransferModel, TreeSelectModel, UploadFile, UploadModel, WatermarkSpec, affix_view,
    anchor_view, auto_complete_view, back_top_view, carousel_view, cascader_view, coach_mark_view,
    countdown_view, date_range_picker_view, descriptions_view, image_preview_view, info_bar_view,
    mention_view, otp_input_view, qr_code_view, rate_view, result_view, split_button_view,
    statistic_view, steps_view, time_picker_view, timeline_view, tour_view, transfer_view,
    tree_select_view, upload_view, watermark_view,
};
use apex::components::widgets::primitives_v2::{
    DynamicInputModel, GridColSpec, InfiniteScrollModel, InputTagModel, LoadingBarModel,
    NotificationStack, PopconfirmModel, code_block_view, discrete_slider_view, dynamic_input_view,
    equation_view, float_button_view, gradient_text_view, grid_row_24_view, icon_wrapper_view,
    infinite_scroll_view, input_tag_view, layout_container_view, link_view, loading_bar_view,
    marquee_view, notification_stack_view, page_header_view, popconfirm_view, popselect_view,
    segmented_view, space_view, split_pane_view, typography_blockquote, typography_heading,
    typography_hr, typography_list, typography_p,
};
use apex::components::widgets::views_v2::{
    DataGridView, DiffViewModel, DockView, GridColumnSpec, HexViewModel, JsonTreeModel,
    PropertyField, PropertyGridModel, diff_view, hex_view, json_tree_view, menu_bar_model_view,
    property_grid_view,
};
use apex::components::{
    DataGridModel, DockArea, DockPanel, DockWorkspace, MenuBarItem, MenuBarModel, UiConfig,
};

#[test]
fn all_27_core_missing_widgets_model_and_mount_cleanly() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = UiConfig::new();

    // 输入 A (10)
    let mut upload = UploadModel::new(5, 10 * 1024 * 1024);
    upload.add(UploadFile::new(1, "spec.pdf", 4096))?;
    upload.set_progress(1, 0.5);
    let _ = upload_view(&upload, &cfg);

    let mut cascader = CascaderModel::new(vec![
        CascaderNode::new("cn", "China").with_child(CascaderNode::new("sh", "Shanghai")),
    ]);
    cascader.select_path(vec!["cn".into(), "sh".into()]);
    let _ = cascader_view(&cascader, &cfg);

    let mut tree_sel = TreeSelectModel::new(vec![("1".into(), "Root".into(), 0)]);
    tree_sel.toggle("1");
    let _ = tree_select_view(&tree_sel, &cfg);

    let mut transfer = TransferModel::new(vec!["A".into(), "B".into()]);
    transfer.move_right("A");
    assert_eq!(transfer.right_items(), &["A"]);
    let _ = transfer_view(&transfer, &cfg);

    let mut ac = AutoCompleteModel::new(vec!["apex".into(), "apple".into(), "rust".into()]);
    ac.set_query("ap");
    assert_eq!(ac.suggestions().len(), 2);
    let _ = auto_complete_view(&ac, &cfg);

    let mut time = TimePickerModel::new(14, 30, 0, true);
    time.step_minute(15);
    assert_eq!(time.minute(), 45);
    let _ = time_picker_view(&time, &cfg);

    let mut range = DateRangePickerModel::new("2026-12-01", "2026-12-07");
    range.set_range("2026-12-02", "2026-12-10");
    let _ = date_range_picker_view(&range, &cfg);

    let mut rate = RateModel::new(5, true);
    rate.set_value(3.5);
    assert_eq!(rate.value(), 3.5);
    let _ = rate_view(&rate, &cfg);

    let mut otp = OtpInputModel::new(6);
    otp.paste("123456");
    assert_eq!(otp.code(), "123456");
    let _ = otp_input_view(&otp, &cfg);

    let split_btn = SplitButtonModel::new("Deploy", vec!["Staging".into(), "Prod".into()]);
    let _ = split_button_view(&split_btn, &cfg);

    // 反馈 B (5)
    let _ = result_view(ResultKind::Success, "Done", "Saved", &cfg);
    let _ = info_bar_view(InfoBarSeverity::Warning, "Heads up", true, &cfg);
    let coach = CoachMarkModel::new("toolbar", "Quick Search", 0, 3);
    let _ = coach_mark_view(&coach, &cfg);
    let mut steps = StepsModel::new(vec!["Plan".into(), "Build".into(), "Ship".into()]);
    steps.set_current(1);
    let _ = steps_view(&steps, &cfg);
    let _ = timeline_view(&[TimelineItem::new("09:00", "Started")], &cfg);

    // 展示 C (6)
    let mut carousel = CarouselModel::new(vec!["Slide 1".into(), "Slide 2".into()]);
    carousel.next();
    assert_eq!(carousel.active_index(), 1);
    let _ = carousel_view(&carousel, &cfg);
    let _ = statistic_view(&StatisticSpec::new("FPS", "144").with_suffix("Hz"), &cfg);
    let mut cd = CountdownModel::new(60_000);
    cd.tick(15_000);
    assert_eq!(cd.remaining_ms(), 45_000);
    let _ = countdown_view(&cd, &cfg);
    let _ = descriptions_view(&[DescriptionsItem::new("OS", "Windows 11")], 2, &cfg);
    let _ = watermark_view(&WatermarkSpec::new("CONFIDENTIAL", -22.0, 0.12), &cfg);
    let qr = QrCodeModel::encode("https://apex.dev", 21)?;
    assert_eq!(qr.modules().len(), 21 * 21);
    let _ = qr_code_view(&qr, &cfg)?;

    // 导航与展示 D (6)
    let mut mention = MentionModel::new('@', vec!["alice".into(), "bob".into()]);
    mention.update_input("hi @al");
    assert_eq!(mention.candidates(), vec!["alice"]);
    let _ = mention_view(&mention, &cfg);
    let mut anchor = AnchorModel::new(vec!["intro".into(), "api".into()]);
    anchor.set_active("api");
    let _ = anchor_view(&anchor, &cfg);
    let mut affix = AffixModel::new(40.0);
    affix.on_scroll(100.0);
    assert!(affix.is_pinned());
    let _ = affix_view(&affix, "Pinned", &cfg);
    let mut back = BackTopModel::new(200.0);
    back.on_scroll(320.0);
    assert!(back.is_visible());
    let _ = back_top_view(&back, &cfg);
    let mut tour = TourModel::new(vec!["Step 1".into(), "Step 2".into()]);
    tour.next();
    let _ = tour_view(&tour, &cfg);
    let mut preview = ImagePreviewModel::new(vec!["a.png".into(), "b.png".into()]);
    preview.zoom_by(1.5);
    preview.rotate_90();
    let _ = image_preview_view(&preview, &cfg);
    Ok(())
}

#[test]
fn all_22_layout_typography_primitives_and_pro_views_work() {
    let cfg = UiConfig::new();

    // 22 结构/排版/小交互原语
    let _ = link_view("Docs", "https://apex.dev", true, &cfg);
    let _ = page_header_view("Settings", "Workspace preferences", &cfg);
    let _ = space_view(
        8.0,
        vec![typography_p("Item 1", &cfg), typography_p("Item 2", &cfg)],
    );
    let _ = layout_container_view(
        typography_heading(1, "Header", &cfg),
        typography_p("Aside", &cfg),
        typography_p("Main", &cfg),
        typography_p("Footer", &cfg),
        &cfg,
    );
    let _ = grid_row_24_view(
        &[
            GridColSpec::new(12, 0).with_breakpoints(24, 12, 8),
            GridColSpec::new(12, 0),
        ],
        1200.0,
        &cfg,
    );
    let _ = segmented_view(&["Day", "Week", "Month"], 1, &cfg);
    let mut tags = InputTagModel::new();
    tags.add_tag("rust");
    let _ = input_tag_view(&tags, &cfg);
    let mut dyn_in = DynamicInputModel::new(vec!["row1".into()]);
    dyn_in.push_row("row2");
    let _ = dynamic_input_view(&dyn_in, &cfg);
    let mut lbar = LoadingBarModel::new();
    lbar.set_progress(0.65);
    let _ = loading_bar_view(&lbar, &cfg);
    let mut notifs = NotificationStack::new();
    notifs.push("Saved", "Changes written");
    let _ = notification_stack_view(&notifs, &cfg);
    let pop = PopconfirmModel::new("Delete item?");
    let _ = popconfirm_view(&pop, &cfg);
    let mut inf = InfiniteScrollModel::new(20);
    inf.on_reach_bottom(20);
    assert_eq!(inf.loaded_count(), 40);
    let _ = infinite_scroll_view(&inf, &cfg);
    let _ = typography_list(&["One", "Two"], true, &cfg);
    let _ = typography_blockquote("Quoted", &cfg);
    let _ = typography_hr(&cfg);
    let _ = code_block_view("rust", "fn main() {}", &cfg);
    let _ = equation_view("\\frac{a}{b}", &cfg);
    let _ = gradient_text_view("Apex GPU", &cfg);
    let _ = icon_wrapper_view("search", 20.0, &cfg);
    let _ = float_button_view("+", &cfg);
    let _ = marquee_view("Live status ticker", &cfg);
    let _ = split_pane_view(0.3, typography_p("L", &cfg), typography_p("R", &cfg), &cfg);
    let _ = popselect_view("Filter", &["All", "Errors"], 0, &cfg);
    let _ = discrete_slider_view(&["S", "M", "L", "XL"], 2, &cfg);

    // DataGridView / DockView / menu_bar_model_view
    let grid_model = DataGridModel::new(vec![(1u64, String::from("Alpha"), 10i32)]);
    let grid_view = DataGridView::new(
        vec![
            GridColumnSpec::new("ID", 60.0, true),
            GridColumnSpec::new("Name", 160.0, false),
        ],
        grid_model,
    );
    let _ = grid_view.view(&cfg);

    let mut dock_ws = DockWorkspace::new();
    dock_ws.add_panel(DockPanel::new("nav", "Navigator", DockArea::Left, 220.0));
    let dock = DockView::new(dock_ws);
    let _ = dock.view(&cfg);

    let mut mbar = MenuBarModel::new(vec![
        MenuBarItem::new("file", "File").with_children(vec![MenuBarItem::new("file.save", "Save")]),
    ]);
    mbar.open_menu(0);
    let _ = menu_bar_model_view(&mbar, &cfg);

    // 开发者四件套：PropertyGrid / JsonTreeViewer / HexView / DiffView
    let mut prop_grid = PropertyGridModel::new(vec![
        PropertyField::new("Layout", "width", "320"),
        PropertyField::new("Style", "radius", "6"),
    ]);
    prop_grid.set_value("width", "480");
    assert_eq!(prop_grid.value("width"), Some("480"));
    let _ = property_grid_view(&prop_grid, &cfg);

    let mut json_tree =
        JsonTreeModel::from_entries(vec![("root.theme", "\"dark\""), ("root.fps", "144")]);
    json_tree.toggle_expand("root");
    let _ = json_tree_view(&json_tree, &cfg);

    let hex = HexViewModel::new(b"Hello Apex Hex Viewer!", 16);
    assert_eq!(hex.row_count(), 2);
    let _ = hex_view(&hex, 0..2, &cfg);

    let diff = DiffViewModel::unified("line1\nold\nline3", "line1\nnew\nline3");
    assert!(diff.lines().iter().any(|l| l.starts_with('-')));
    assert!(diff.lines().iter().any(|l| l.starts_with('+')));
    let _ = diff_view(&diff, &cfg);
}
