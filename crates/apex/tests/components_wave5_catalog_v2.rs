//! Wave 5 `catalog_v2` 全量实战化组件交互与模型验收测试。

use apex::components::widgets::catalog_v2::{
    AutoCompleteModel, CarouselModel, CascaderModel, CascaderNode, DateRangePickerModel,
    DescriptionsItem, ImagePreviewModel, MentionModel, OtpInputModel, RateModel, SplitButtonModel,
    TimePickerModel, TourModel, TransferModel, TreeSelectModel, UploadFile, UploadModel,
    auto_complete_view, carousel_view, cascader_view, date_range_picker_view, descriptions_view,
    image_preview_view, mention_view, otp_input_view, rate_view, split_button_view_interactive,
    time_picker_view, tour_view, transfer_view, tree_select_view, upload_view,
};
use apex::components::{Element, Ui, UiConfig};
use apex::core::PhysicalSize;
use apex::scene::Scene;
use apex::text::TextSystem;

#[test]
fn catalog_v2_models_and_interactive_views_work_end_to_end()
-> Result<(), Box<dyn std::error::Error>> {
    let cfg = UiConfig::default();

    // Transfer 双向穿梭
    let mut tr = TransferModel::new(vec![String::from("Alpha"), String::from("Beta")]);
    assert!(tr.move_right("Alpha"));
    assert_eq!(tr.right_items(), &["Alpha"]);
    assert!(tr.move_left("Alpha"));
    assert!(tr.right_items().is_empty());
    assert_eq!(tr.left_items().len(), 2);

    // TimePicker 时/分/秒步进与 12h AM/PM
    let mut tp = TimePickerModel::new(13, 30, 0, false);
    assert_eq!(tp.formatted(), "01:30:00 PM");
    tp.step_hour(1);
    tp.step_second(15);
    tp.toggle_meridiem();
    assert_eq!(tp.hour(), 2);
    assert_eq!(tp.second(), 15);
    assert_eq!(tp.formatted(), "02:30:15 AM");

    // DateRangePicker ISO 合法范围校验
    let mut dr = DateRangePickerModel::new("2026-12-01", "2026-12-17");
    assert!(dr.is_valid_iso_range());
    dr.set_range("2026-12-20", "2026-12-01");
    assert!(!dr.is_valid_iso_range());

    // Carousel 上下翻页
    let mut car = CarouselModel::new(vec![String::from("S1"), String::from("S2")]);
    car.next();
    assert_eq!(car.active_index(), 1);
    car.prev();
    assert_eq!(car.active_index(), 0);

    // Upload 移除与重试
    let mut up = UploadModel::new(5, 1024 * 1024);
    assert!(up.add(UploadFile::new(1, "logo.png", 1024)).is_ok());
    assert!(up.retry_file("logo.png"));
    assert_eq!(up.files().len(), 1);
    assert!(up.remove_file("logo.png"));
    assert!(up.files().is_empty());

    // Cascader 多级路径
    let mut casc = CascaderModel::new(vec![
        CascaderNode::new("cn", "China").with_child(CascaderNode::new("sh", "Shanghai")),
    ]);
    casc.select_path(vec![String::from("cn"), String::from("sh")]);

    let mut ts = TreeSelectModel::new(vec![
        (String::from("root"), String::from("Root"), 0),
        (String::from("child"), String::from("Child"), 1),
    ]);
    ts.toggle("child");
    assert!(ts.is_selected("child"));

    let mut ac = AutoCompleteModel::new(vec![String::from("Apex"), String::from("Rust")]);
    ac.set_query("a");

    let mut rate = RateModel::new(5, true);
    rate.set_value(3.5);

    let mut otp = OtpInputModel::new(4);
    otp.set_slot(0, Some('9'));

    let split = SplitButtonModel::new(
        "Deploy",
        vec![String::from("Staging"), String::from("Prod")],
    );
    let desc = vec![
        DescriptionsItem::new("OS", "Windows"),
        DescriptionsItem::new("Arch", "x86_64"),
        DescriptionsItem::new("Backend", "DX12"),
    ];
    let mut mention = MentionModel::new('@', vec![String::from("alice"), String::from("bob")]);
    mention.update_input("hi @a");
    let mut tour = TourModel::new(vec![String::from("Step 1"), String::from("Step 2")]);
    tour.next();
    tour.prev();
    let mut img = ImagePreviewModel::new(vec![String::from("a.png"), String::from("b.png")]);
    img.next();
    img.prev();
    img.reset();

    let root = Element::column([
        upload_view(&up, &cfg),
        cascader_view(&casc, &cfg),
        tree_select_view(&ts, &cfg),
        transfer_view(&tr, &cfg),
        auto_complete_view(&ac, &cfg),
        time_picker_view(&tp, &cfg),
        date_range_picker_view(&dr, &cfg),
        rate_view(&rate, &cfg),
        otp_input_view(&otp, &cfg),
        split_button_view_interactive(&split, true, &cfg, || {}, || {}, |_| {}),
        carousel_view(&car, &cfg),
        descriptions_view(&desc, 2, &cfg),
        mention_view(&mention, &cfg),
        tour_view(&tour, &cfg),
        image_preview_view(&img, &cfg),
    ])
    .width(720.0)
    .height(1200.0);

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    ui.set_view(&mut scene, root)?;
    ui.sync(&mut scene, PhysicalSize::new(720, 1200), 1.0)?;
    assert!(!scene.paint_items().is_empty());
    Ok(())
}
