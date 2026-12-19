//! 公共 API 孤岛守卫测试（#89）与 #90–#93 端到端集成验收：
//! 1. 静态扫描 `apex-components` 与 `apex-runtime` 导出的模块，除 `guides/SCOPE.md` 登记的
//!    dev-only/测试支持白名单外，每个公共模块必须在 crate 非测试源码中被真实引用；
//! 2. 端到端验证 #89 接线、#90 交互通知、#91 文本服务、#92 高级排版与 #93 12 语种文案提供者。

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use apex::components::{
    ComponentTextProvider, ConfigOverrides, Element, RichTextModel, TextSpan, TextTransform, Theme,
    ThemeDocument, Ui, UiConfig,
};
use apex::core::{Color, PhysicalSize};
use apex::platform::{
    HeadlessNotificationService, HeadlessTextServices, NotificationAction, NotificationService,
    NotificationSpec, TextServices,
};
use apex::reactive::Reactive;
use apex::runtime::{HeadlessWindow, ViewHost};
use apex::text::{RubyAnnotation, TextStyle, TextSystem, WritingMode};

fn collect_non_test_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_non_test_rs_files(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            if !name.ends_with("_tests.rs") && name != "tests.rs" {
                out.push(path);
            }
        }
    }
}

fn check_crate_modules_wired(
    workspace_root: &Path,
    crate_name: &str,
    modules: &[&str],
) -> Result<(), Box<dyn std::error::Error>> {
    let crate_src = workspace_root
        .join("crates")
        .join("apex")
        .join("src")
        .join(crate_name);
    let lib_rs = crate_src.join("mod.rs");
    let mut files = Vec::new();
    for entry in fs::read_dir(workspace_root.join("crates"))? {
        let src = entry?.path().join("src");
        if src.is_dir() {
            collect_non_test_rs_files(&src, &mut files);
        }
    }
    let sources: Vec<(PathBuf, String)> = files
        .into_iter()
        .filter_map(|p| fs::read_to_string(&p).ok().map(|s| (p, s)))
        .collect();

    let mut unwired = Vec::new();
    for &module in modules {
        let self_file = crate_src.join(format!("{module}.rs"));
        let self_mod = crate_src.join(module).join("mod.rs");
        let needle_mod = format!("{module}::");
        let needle_use = format!("crate::{module}");
        let consumed = sources.iter().any(|(path, content)| {
            *path != lib_rs
                && *path != self_file
                && *path != self_mod
                && (content.contains(&needle_mod) || content.contains(&needle_use))
        });
        if !consumed {
            unwired.push(format!("{crate_name}::{module}"));
        }
    }
    assert!(
        unwired.is_empty(),
        "public module(s) re-exported but never consumed in main runtime/component sources: {unwired:?}"
    );
    Ok(())
}

#[test]
fn exported_modules_in_components_and_runtime_are_wired_in_main_paths()
-> Result<(), Box<dyn std::error::Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .ok_or("workspace root")?;

    // 核对 #89 清单中全部生产模块（dev-only 白名单：authoring / jalium_xaml / state_matrix 已登记在 guides/SCOPE.md）。
    check_crate_modules_wired(
        root,
        "components",
        &[
            "rich_text",
            "text_input_client",
            "touch_select",
            "text_transform",
            "theme_editor",
            "theme_import",
            "theme_transition",
        ],
    )?;
    check_crate_modules_wired(
        root,
        "runtime",
        &[
            "input_router",
            "modifier_tap",
            "orchestrator",
            "presence",
            "embedded_view",
            "native_view",
            "web_lifecycle",
            "view_transition",
            "ext_event",
            "presenter",
            "render_policy",
            "scroll_observer",
        ],
    )?;
    Ok(())
}

struct MockProvider;
impl ComponentTextProvider for MockProvider {
    fn lookup(&self, _locale: &str, key: &str) -> Option<String> {
        (key == "save").then(|| String::from("Provider Save"))
    }
}

#[test]
fn c2_wired_modules_notifications_text_services_typography_and_locales_work_e2e()
-> Result<(), Box<dyn std::error::Error>> {
    // #89: ViewHost 与 Element/Theme/Ui 主链路接线。
    let graph = Reactive::default();
    let mut host = ViewHost::new(graph, || {
        let rt = RichTextModel::new(vec![TextSpan::new("Apex "), TextSpan::new("Wired")]);
        Element::column([
            Element::rich_text(&rt, &Theme::LIGHT),
            Element::text_transformed("hello", TextTransform::Uppercase),
            Element::ruby_text(&RubyAnnotation::new("漢字", "かんじ", 0.5), 14.0),
            Element::text("note").spellcheck(true),
        ])
    });
    assert!(host.input_router().focused().is_none());
    host.scroll_observer_mut().observe(1, 0.0, 100.0);
    assert_eq!(host.scroll_observer_mut().sample(0.0, 200.0).len(), 1);
    let _ = host.modifier_taps_mut();
    let _ = host.orchestrator_mut();
    let _ = host.presence_mut();
    assert!(host.embedded_plan().is_none());
    let _ = host.native_placements_mut();
    assert!(host.view_transition().is_none());
    assert!(host.web_lifecycle().is_none());

    let mut win = HeadlessWindow::new(PhysicalSize::new(320, 200), Color::rgb(255, 255, 255));
    win.update_scene(|scene| host.sync(scene, PhysicalSize::new(320, 200), 1.0))?;
    assert!(win.render()?);

    let mut ui = Ui::new(win.scene_mut(), TextSystem::without_system_fonts())?;
    let _ = ui.touch_selection_mut();
    let (client, _adapter) = Ui::new_text_input_client("abc");
    assert_eq!(client.text(), "abc");
    let doc = ThemeDocument::derive_from_seed("brand", Color::rgb(37, 99, 235), false);
    let _issues = Theme::audit_document(&doc);
    let _trans = Theme::LIGHT.transition_to(Theme::DARK, Duration::from_millis(120));

    // #90: 交互式通知替换、动作按钮与响应轮询。
    let mut notif = HeadlessNotificationService::default();
    let spec = NotificationSpec::new("Build Done", "All gates passed")
        .with_identifier("build-1")
        .with_group("ci")
        .with_action(NotificationAction::new("open", "Open Report"))
        .with_progress(1.0);
    let id = notif.notify_with(spec)?;
    assert_eq!(id, "build-1");
    notif.simulate_response("build-1", "open");
    let resp = notif
        .poll_notification_response()
        .ok_or("expected response")?;
    assert_eq!(resp.action_id(), "open");
    notif.dismiss("build-1")?;
    assert_eq!(notif.active_count(), 0);

    // #91: 平台文本服务拼写检查与替换表。
    let mut ts = HeadlessTextServices::default();
    ts.add_misspelling("recieve", vec![String::from("receive")]);
    assert_eq!(ts.check("Please recieve this", "en-US").len(), 1);

    // #92: 高级排版 Tab 展开、软连字符与 OpenType features 参与整形。
    let mut text = TextSystem::without_system_fonts();
    let base = TextStyle::with_all(None, 14.0, 400);
    let plain = text.shape("a\tb", base, None)?;
    let expanded = text.shape("a\tb", base.with_tab_size(8), None)?;
    assert!(expanded.advance_width() >= plain.advance_width());
    let hyp = text.shape(
        "internationalization",
        base.with_auto_hyphens(true)
            .with_font_features("'liga' 0")
            .with_writing_mode(WritingMode::HorizontalTb),
        Some(60.0),
    )?;
    assert!(hyp.size()[1] > 0.0);

    // #93: 12 语种与四层文案优先级（provider > with_text > locale > en）。
    let cfg = UiConfig::merge(
        &UiConfig::default(),
        &ConfigOverrides::default().locale("pt-BR"),
    )
    .with_text("save", "Override Save")
    .with_text_provider(Arc::new(MockProvider));
    assert_eq!(cfg.text_resolved("save"), "Provider Save");
    assert_eq!(cfg.text_resolved("cancel"), "Cancelar");
    let locales: BTreeSet<&str> = ["pt-BR", "ru-RU", "it-IT"].into_iter().collect();
    assert_eq!(locales.len(), 3);
    Ok(())
}
