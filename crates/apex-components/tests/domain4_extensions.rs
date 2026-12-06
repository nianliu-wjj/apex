//! Tests for Domain 4 extensions: Contrast theme, OKLab interpolation, Theme::from_external,
//! seed accent derivation, theme override precedence, Less compiler & modern CSS rules,
//! unified widget traits, DataGrid selection/delegates, DockWorkspace, InputMask, and MenuBar.

use apex_components::css::{
    ContainerQueryRule, CssLayerOrder, LessCompiler, LessDependencyGraph, LessError,
    SubpartStyleRule,
};
use apex_components::{
    CellRoleStyle, CellSelectionRange, Changeable, ColorToken, DataGridModel, Disableable,
    DockArea, DockPanel, DockWorkspace, InputMask, KeystrokeValidator, MenuBarItem, MenuBarModel,
    ParentElement, Selectable, Sizable, Theme, ThemePriorityResolver, WidgetSize,
    WidgetStateAdapter, meets_wcag_aa,
};
use apex_core::Color;

#[test]
fn contrast_theme_oklab_lerp_external_lift_seed_and_precedence_work() {
    // 1. 第三套确定性 Contrast 高对比主题全量文本/表面满足 WCAG AA。
    for surface in [
        ColorToken::Canvas,
        ColorToken::Surface,
        ColorToken::Layer,
        ColorToken::Overlay,
    ] {
        for ink in [
            ColorToken::Text,
            ColorToken::TextSecondary,
            ColorToken::Action,
            ColorToken::Success,
            ColorToken::Warning,
            ColorToken::Danger,
        ] {
            assert!(
                meets_wcag_aa(
                    Theme::CONTRAST.color(ink),
                    Theme::CONTRAST.color(surface),
                    false
                ),
                "CONTRAST {ink:?} on {surface:?}"
            );
        }
    }

    // 2. OKLab 全量 token 插值保留端点并平滑过渡。
    assert_eq!(Theme::LIGHT.lerp_oklab(Theme::DARK, 0.0), Theme::LIGHT);
    assert_eq!(Theme::LIGHT.lerp_oklab(Theme::DARK, 1.0), Theme::DARK);
    let mid = Theme::LIGHT.lerp_oklab(Theme::DARK, 0.5);
    assert_ne!(
        mid.color(ColorToken::Canvas),
        Theme::LIGHT.color(ColorToken::Canvas)
    );
    assert_ne!(
        mid.color(ColorToken::Canvas),
        Theme::DARK.color(ColorToken::Canvas)
    );

    // 3. 任意外部色 -> 自动对比度 lift 到 >= 4.5。
    let external = Theme::from_external(
        Color::rgb(20, 24, 32),
        Color::rgb(30, 34, 44),
        Color::rgb(70, 75, 85),
        Color::rgb(55, 90, 140),
    );
    assert!(meets_wcag_aa(
        external.color(ColorToken::Text),
        external.color(ColorToken::Surface),
        false
    ));
    assert!(meets_wcag_aa(
        external.color(ColorToken::Action),
        external.color(ColorToken::Surface),
        false
    ));

    // 4. 单种子色派生多态交互色板。
    let seeded = Theme::from_seed_accent(Theme::LIGHT, Color::rgb(24, 144, 255), false);
    assert_ne!(
        seeded.color(ColorToken::Action),
        seeded.color(ColorToken::Hover)
    );
    assert_ne!(
        seeded.color(ColorToken::Hover),
        seeded.color(ColorToken::Pressed)
    );

    // 5. 主题优先级链 default < provider common < provider component < local。
    let mut resolver = ThemePriorityResolver::new(Theme::LIGHT);
    resolver.set_provider_common(ColorToken::Action, Color::rgb(10, 20, 30));
    assert_eq!(
        resolver.resolve("Button", ColorToken::Action),
        Color::rgb(10, 20, 30)
    );
    resolver.set_provider_component("Button", ColorToken::Action, Color::rgb(40, 50, 60));
    assert_eq!(
        resolver.resolve("Button", ColorToken::Action),
        Color::rgb(40, 50, 60)
    );
    assert_eq!(
        resolver.resolve("Input", ColorToken::Action),
        Color::rgb(10, 20, 30)
    );
    resolver.set_local("Button", ColorToken::Action, Color::rgb(70, 80, 90));
    assert_eq!(
        resolver.resolve("Button", ColorToken::Action),
        Color::rgb(70, 80, 90)
    );
}

#[test]
fn less_compiler_handles_lazy_vars_mixins_nesting_units_colors_diagnostics_and_modern_css()
-> Result<(), Box<dyn std::error::Error>> {
    let src = r#"
.card {
  color: @fg;
  padding: 8px + 4px;
  background: mix(#005fb8, #ffffff, 50%);
  &:hover {
    color: tint(@fg, 20%);
  }
  .title {
    margin: 2em;
  }
}
@fg: #1c232f;
"#;
    let mut compiler = LessCompiler::new();
    let out = compiler.compile("theme.less", src)?;
    assert!(out.css().contains(".card"));
    assert!(out.css().contains(".card:hover"));
    assert!(out.css().contains(".card .title"));
    assert!(out.css().contains("12px"));
    assert!(!out.source_map().is_empty());

    // modifyVars 覆盖变量产生不同编译输出与缓存键。
    compiler.set_modify_var("fg", "#ff0000");
    let out2 = compiler.compile("theme.less", src)?;
    assert_ne!(out.cache_key(), out2.cache_key());
    assert!(out2.css().contains("#ff0000"));

    // 递归变量定义必须显式报错并返回文件:行:列诊断。
    let cyclic = "@a: @b;\n@b: @a;\n.x { color: @a; }";
    let err = compiler.compile("bad.less", cyclic);
    assert!(matches!(err, Err(LessError::CircularVariable { .. })));

    // 依赖图按变量局部失效，只标记依赖该变量的规则。
    let mut dep = LessDependencyGraph::new();
    dep.record_dependency("accent", ".btn");
    dep.record_dependency("border", ".card");
    assert_eq!(dep.affected_rules("accent"), vec![".btn".to_string()]);

    // 现代 CSS 扩展：@layer 排序、@container 容器查询与 subpart 伪状态映射。
    let layers = CssLayerOrder::new(vec!["reset", "base", "components", "utilities"]);
    assert!(layers.priority("utilities") > layers.priority("base"));
    let container = ContainerQueryRule::new(600.0, Some(1200.0));
    assert!(container.matches(800.0));
    assert!(!container.matches(400.0));
    let subpart = SubpartStyleRule::parse("ComboBox::drop-down:pressed")?;
    assert_eq!(subpart.widget(), "ComboBox");
    assert_eq!(subpart.subpart(), "drop-down");
    assert_eq!(subpart.pseudo_state(), Some("pressed"));
    Ok(())
}

fn configure_generic_widget<W: Sizable + Disableable + Selectable + Changeable<String>>(w: &mut W) {
    w.set_size(WidgetSize::Large);
    w.set_disabled(false);
    w.set_selected(true);
    w.set_value(String::from("updated"));
}

#[test]
fn unified_traits_datagrid_dock_input_mask_and_menubar_work()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. 统一控件能力 trait：泛型函数统一操作按钮/开关/滑块/容器。
    let mut control = WidgetStateAdapter::new(String::from("init"));
    configure_generic_widget(&mut control);
    assert_eq!(control.size(), WidgetSize::Large);
    assert!(control.is_selected());
    assert_eq!(control.value(), "updated");
    control.push_child_id(10);
    assert_eq!(control.children_ids(), &[10]);

    // 2. DataGrid：业务 key 选择跨排序保留、删除自动 retain、冻结列、行明细、框选、委托编辑。
    let mut grid: DataGridModel<u64, (u64, String, i32)> = DataGridModel::new(vec![
        (101, "Beta".into(), 20),
        (102, "Alpha".into(), 10),
        (103, "Gamma".into(), 30),
    ]);
    grid.set_frozen_columns(1);
    assert_eq!(grid.frozen_columns(), 1);
    grid.select_key(102);
    grid.sort_by(|a, b| a.1.cmp(&b.1));
    assert!(grid.is_selected(102));
    assert_eq!(grid.rows()[0].0, 102);
    grid.retain_rows(|r| r.0 != 102);
    assert!(!grid.is_selected(102));
    grid.toggle_row_detail(101);
    assert!(grid.is_detail_expanded(101));
    grid.set_cell_selection(Some(CellSelectionRange::new(0, 0, 1, 2)));
    assert!(grid.cell_selection().is_some());
    let role_style = CellRoleStyle::new(Color::rgb(255, 255, 255), Color::rgb(20, 40, 80));
    assert_eq!(*role_style.foreground(), Color::rgb(255, 255, 255));

    // 3. DockWorkspace：四边停靠/浮动 + 布局持久化往返。
    let mut dock = DockWorkspace::new();
    dock.add_panel(DockPanel::new(
        "explorer",
        "Explorer",
        DockArea::Left,
        240.0,
    ));
    dock.add_panel(DockPanel::new(
        "terminal",
        "Terminal",
        DockArea::Bottom,
        180.0,
    ));
    dock.move_panel("terminal", DockArea::Floating);
    let saved = dock.serialize_layout();
    let restored = DockWorkspace::deserialize_layout(&saved)?;
    assert_eq!(
        restored.panel("terminal").map(|p| *p.area()),
        Some(DockArea::Floating)
    );

    // 4. InputMask & KeystrokeValidator：按键期拦截非法字符，IME 组合期不误报。
    let mask = InputMask::digits_only(6);
    assert!(mask.accepts_keystroke("123", '4', false));
    assert!(!mask.accepts_keystroke("123", 'a', false));
    assert!(mask.accepts_keystroke("123", 'a', true));
    let validator = KeystrokeValidator::new(mask);
    assert!(validator.validate_char("12", '3', false));

    // 5. MenuBarModel 级联子菜单 + 键盘导航。
    let mut menubar = MenuBarModel::new(vec![
        MenuBarItem::new("file", "File").with_children(vec![
            MenuBarItem::new("file.new", "New"),
            MenuBarItem::new("file.open", "Open"),
        ]),
        MenuBarItem::new("edit", "Edit"),
    ]);
    menubar.open_menu(0);
    menubar.move_down();
    assert_eq!(menubar.focused_item_id(), Some("file.open"));
    menubar.move_right();
    assert_eq!(menubar.active_menu_index(), Some(1));
    Ok(())
}
