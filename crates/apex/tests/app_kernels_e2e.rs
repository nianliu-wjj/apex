//! 专业内核端到端集成测试（P1-3 / P1-5）：
//! 覆盖 Editor（编辑/撤销/查找/像素渲染）、Markdown（XSS 消毒/链接/渲染）、
//! Canvas（图形命中/事务撤销/渲染）、Audio（WAV 混音输出）与 Image（PNG 解码→渲染）。

use std::error::Error;

use apex::app::AudioPlaybackHost;
use apex::canvas::{CanvasScene, PaintStyle, Path as CanvasPath, PathPoint, Transform2D};
use apex::components::widgets::{MarkdownViewModel, image_view, markdown_view};
use apex::components::{ColorToken, Ui, UiConfig, vector_frame_view};
use apex::core::{Color, PhysicalSize, Rgba};
use apex::editor::{Change, ChangeSet, EditorState, Transaction, find_all};
use apex::markdown::{sanitize_html_label, sanitize_svg, sanitize_url};
use apex::runtime::HeadlessWindow;
use apex::text::TextSystem;

#[test]
fn editor_markdown_canvas_audio_and_image_end_to_end() -> Result<(), Box<dyn Error>> {
    let size = PhysicalSize::new(360, 240);
    let cfg = UiConfig::default();

    // 1. Editor：打开 → 编辑 → 撤销 → 查找。
    let ed = EditorState::new("fn main() {}\n");
    let cs = ChangeSet::new(
        ed.doc().len_bytes(),
        vec![Change::new(0, 0, "let x = 1;\n")?],
    )?;
    let tx = Transaction::new(cs);
    let ed2 = ed.apply(tx)?;
    assert!(ed2.doc().to_string_owned().starts_with("let x = 1;"));
    let undone = ed2.undo()?.ok_or("expected undo snapshot")?;
    assert_eq!(undone.doc().to_string_owned(), "fn main() {}\n");
    let matches = find_all(undone.doc(), "main", true);
    assert_eq!(matches.len(), 1);

    // 2. Markdown：XSS 消毒 + 真实软件光栅渲染。
    let sanitized_svg =
        sanitize_svg("<svg><script>alert(1)</script><rect width='4' height='4'/></svg>");
    assert!(!sanitized_svg.contains("<script"));
    assert_eq!(sanitize_html_label("<b>Safe</b>"), "Safe");
    assert!(sanitize_url("javascript:alert(1)").is_none());
    let md = MarkdownViewModel::parse("# Heading\n- item\n[Apex](https://apex.dev)");
    let mut win = HeadlessWindow::new(size, Color::rgb(255, 255, 255));
    let mut ui = Ui::new(win.scene_mut(), TextSystem::without_system_fonts())?;
    ui.set_view(win.scene_mut(), markdown_view(&md, &cfg, |_| {}))?;
    ui.sync(win.scene_mut(), size, 1.0)?;
    assert!(win.render()?);

    // 3. Canvas：新增图形 → 空间命中 → 矢量帧渲染。
    let mut canvas = CanvasScene::new();
    let accent: Rgba = cfg.theme().color(ColorToken::Action).into();
    let node_id = canvas.add_node(
        "box",
        CanvasPath::rect(10.0, 10.0, 80.0, 40.0),
        PaintStyle::fill(accent),
        Transform2D::IDENTITY,
    );
    assert_eq!(canvas.hit_test(PathPoint::new(30.0, 25.0)), Some(node_id));
    let frame = apex::components::VectorFrame::from_canvas_scene(&canvas, [120.0, 80.0]);
    ui.set_view(
        win.scene_mut(),
        vector_frame_view(frame, 120.0, 80.0, ColorToken::Action),
    )?;
    ui.sync(win.scene_mut(), size, 1.0)?;
    assert!(win.render()?);

    // 4. Image：PNG 解码 → Element::bitmap → 渲染像素非白。
    let png = [
        0x89u8, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8,
        0xCF, 0xC0, 0xF0, 0x1F, 0x00, 0x05, 0x00, 0x01, 0xFF, 0x89, 0x99, 0x3D, 0x1D, 0x00, 0x00,
        0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    let img_el = image_view("sample-red", &png, &cfg)?
        .width(32.0)
        .height(32.0);
    ui.set_view(win.scene_mut(), img_el)?;
    ui.sync(win.scene_mut(), size, 1.0)?;
    assert!(win.render()?);
    assert_eq!(win.pixels()[4 * 360 + 4], 0x00ff_0000);

    // 5. Audio：AudioPlaybackHost 混音并输出到 NullDevice。
    let mut audio = AudioPlaybackHost::headless()?;
    assert!(audio.is_degraded());
    audio.enqueue_pcm(vec![0.25, -0.25, 0.5, -0.5], 2)?;
    let written = audio.pump_frames(64)?;
    assert_eq!(written, 128);
    Ok(())
}
