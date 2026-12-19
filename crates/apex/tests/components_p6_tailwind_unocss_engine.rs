//! P6 acceptance tests for Tailwind CSS v4 + UnoCSS atomic utility style engine, OKLCH 288-color
//! palette, numeric token scales, multi-design-system presets, `@apply` cycle detection, `prose`,
//! and live end-to-end `Element::classes(...)` evaluation inside `Ui::sync`.

use apex::components::css::{
    DesignSystem, ProseSize, StyleState, TAILWIND_COLOR_FAMILIES, TAILWIND_COLOR_SHADES, TypeScale,
    UtilityCompiler, resolve_tailwind_color,
};
use apex::components::{Element, PointerInput, Theme, Ui};
use apex::core::{Color, PhysicalSize, Point};
use apex::scene::{BlendMode, Primitive, Scene};
use apex::text::TextSystem;

#[test]
fn tailwind_v4_288_oklch_colors_oklab_mix_and_scales_resolve_deterministically()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. 验证全部 26 族 × 11 阶 + black + white = 288 色均能从 OKLCH 解析。
    let mut resolved_count = 0usize;
    for family in TAILWIND_COLOR_FAMILIES {
        for shade in TAILWIND_COLOR_SHADES {
            let name = format!("{family}-{shade}");
            let c = resolve_tailwind_color(&name).ok_or_else(|| format!("missing {name}"))?;
            let _ = c.rgb32();
            resolved_count += 1;
        }
    }
    assert_eq!(
        resolve_tailwind_color("black"),
        Some(Color::from_oklch(0.0, 0.0, 0.0))
    );
    assert_eq!(
        resolve_tailwind_color("white"),
        Some(Color::from_oklch(1.0, 0.0, 0.0))
    );
    assert_eq!(resolved_count + 2, 288);

    // 2. OKLab 感知均匀混合（color-mix(in oklab, ...)）。
    let red = resolve_tailwind_color("red-500").ok_or("red-500")?;
    let blue = resolve_tailwind_color("blue-500").ok_or("blue-500")?;
    let mid = red.mix_oklab(blue, 0.5);
    assert_ne!(mid, red);
    assert_ne!(mid, blue);
    assert_eq!(TypeScale::ALL.len(), 13);
    Ok(())
}

#[test]
fn utility_compiler_property_order_variants_shortcuts_apply_and_prose_work()
-> Result<(), Box<dyn std::error::Error>> {
    let mut compiler = UtilityCompiler::for_system(DesignSystem::Tailwind);

    // 1. 属性序保证：`px-4 p-2` 与 `p-2 px-4` 产出一致内边距（padding-inline 覆盖左右）。
    let a = compiler.evaluate("p-2 px-4", &StyleState::new());
    let b = compiler.evaluate("px-4 p-2", &StyleState::new());
    assert_eq!(a.padding(), [Some(8.0), Some(16.0), Some(8.0), Some(16.0)]);
    assert_eq!(a.padding(), b.padding());

    // 2. text-base/6、text-sm/none 字号+行高组合 + 阴影/内阴影/环。
    let typ = compiler.evaluate(
        "text-base/6 shadow-md ring-2 ring-blue-500",
        &StyleState::new(),
    );
    assert_eq!(typ.font_size(), Some(16.0));
    assert_eq!(typ.line_height(), Some(24.0));
    assert!(typ.shadow().is_some_and(|(_, inset)| !inset));
    assert!(typ.ring().is_some_and(|(_, w)| (w - 2.0).abs() < 1e-4));

    let tight = compiler.evaluate("text-sm/none inset-shadow-sm", &StyleState::new());
    assert_eq!(tight.font_size(), Some(14.0));
    assert_eq!(tight.line_height(), Some(14.0));
    assert!(tight.shadow().is_some_and(|(_, inset)| inset));

    // 3. 变体叠加：hover + disabled + dark + breakpoints + container + group/peer/has/aria/data/motion。
    let state = StyleState::new()
        .with_hovered(true)
        .with_environment(true, false, true, true)
        .with_widths(1024.0, 520.0)
        .with_scope(true, false, true, false, true)
        .with_aria("expanded", "true")
        .with_data("state", "open");
    let resolved = compiler.evaluate(
        "bg-slate-100 dark:bg-slate-800 hover:bg-blue-600/80 lg:p-6 @lg:rounded-xl group-hover:opacity-90 peer-checked:ring-2 has-checked:shadow-lg motion-reduce:backdrop-blur-none aria-expanded:gap-4 data-state=open:mix-blend-multiply",
        &state,
    );
    assert_eq!(resolved.padding(), [Some(24.0); 4]);
    assert_eq!(resolved.radius(), Some(12.0));
    assert_eq!(resolved.gap(), Some(16.0));
    assert_eq!(resolved.opacity(), Some(0.9));
    assert_eq!(resolved.blend_mode(), Some(BlendMode::Multiply));
    assert_eq!(resolved.backdrop_blur(), Some(0.0));
    assert!(resolved.background().is_some_and(|c| *c.alpha() < 220));

    // 4. 语义快捷方式 `btn-primary` / `card` + `@apply` 环检测 + `prose`/`not-prose`。
    let btn = compiler.evaluate("btn-primary", &StyleState::new());
    assert_eq!(
        btn.padding(),
        [Some(8.0), Some(16.0), Some(8.0), Some(16.0)]
    );
    assert!(btn.background().is_some());
    assert_eq!(btn.radius(), Some(6.0));

    let prose = compiler.evaluate("prose prose-lg", &StyleState::new());
    assert_eq!(
        prose
            .prose()
            .map(apex::components::css::TypographyPreset::size),
        Some(ProseSize::Comfortable)
    );
    let no_prose = compiler.evaluate("prose not-prose", &StyleState::new());
    assert!(no_prose.prose().is_none());

    compiler.preset_mut().register_shortcut("loop-a", "loop-b");
    compiler.preset_mut().register_shortcut("loop-b", "loop-a");
    assert!(compiler.compose_apply("loop-a").is_err());
    Ok(())
}

#[test]
fn inset_shadow_is_not_parsed_as_inset_position() {
    let compiler = UtilityCompiler::for_system(DesignSystem::Tailwind);
    let style = compiler.evaluate("inset-shadow-sm", &StyleState::new());
    assert!(style.shadow().is_some_and(|(_, inset)| inset));
    assert_eq!(style.inset(), [None; 4]);
}

#[test]
fn element_classes_wire_live_hover_dark_shadow_and_ring_into_ui_sync()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;

    let view = Element::button("Tailwind Btn", || {})
        .classes("btn-primary shadow-md ring-1 ring-blue-300 dark:bg-sky-500")
        .width(160.0)
        .height(40.0);
    ui.set_view(&mut scene, view)?;
    ui.sync(&mut scene, PhysicalSize::new(300, 120), 1.0)?;

    let rest_items = scene.paint_items();
    assert!(
        rest_items
            .iter()
            .any(|it| matches!(it.draw(), Primitive::Shadow(_))),
        "expected shadow-md utility class to emit Primitive::Shadow"
    );
    let rest_bg = rest_items
        .iter()
        .find_map(|it| match it.draw() {
            Primitive::Quad(q) if q.bounds().size()[0] >= 150.0 => Some(q.fill().clone()),
            _ => None,
        })
        .ok_or("missing rest quad")?;

    // 悬停触发 hover:bg-blue-700 实时改色！
    let _ = ui.pointer_input(PointerInput::Move, Some(Point::new(40.0, 20.0)))?;
    ui.sync(&mut scene, PhysicalSize::new(300, 120), 1.0)?;
    let hover_bg = scene
        .paint_items()
        .iter()
        .find_map(|it| match it.draw() {
            Primitive::Quad(q) if q.bounds().size()[0] >= 150.0 => Some(q.fill().clone()),
            _ => None,
        })
        .ok_or("missing hover quad")?;
    assert_ne!(rest_bg, hover_bg);

    // 切换暗色主题触发 dark:bg-sky-500 实时改色！
    let _ = ui.pointer_input(PointerInput::Move, None)?;
    ui.set_theme(Theme::DARK);
    ui.sync(&mut scene, PhysicalSize::new(300, 120), 1.0)?;
    let dark_bg = scene
        .paint_items()
        .iter()
        .find_map(|it| match it.draw() {
            Primitive::Quad(q) if q.bounds().size()[0] >= 150.0 => Some(q.fill().clone()),
            _ => None,
        })
        .ok_or("missing dark quad")?;
    assert_ne!(rest_bg, dark_bg);
    Ok(())
}

#[test]
fn arbitrary_vertical_hex_gradient_resolves_on_pointer_focus() {
    use apex::core::Color;
    use apex::scene::Fill;

    let compiler = UtilityCompiler::default();
    let classes = "bg-[#fefefe] focus:bg-[linear-gradient(#4faefc,#006bff)]";
    let fill = |state| compiler.evaluate(classes, &state).background_fill();
    let normal = StyleState::new();
    assert_eq!(
        fill(normal.clone()),
        Some(Fill::Solid(Color::rgb(254, 254, 254).into()))
    );
    assert_eq!(
        fill(normal.clone().with_focused(true, false)),
        Some(Fill::VerticalSrgb {
            top: Color::rgb(79, 174, 252).into(),
            bottom: Color::rgb(0, 107, 255).into(),
        })
    );
    for invalid in [
        "bg-[#1猫23]",
        "bg-[linear-gradient(#1猫23,#006bff)]",
        "bg-[linear-gradient(#4faefc,#006bff,)]",
        "bg-[linear-gradient(NaNdeg,#4faefc,#006bff)]",
        "bg-[linear-gradient(20deg,blue_5px,aqua)]",
        "bg-[linear-gradient(rgb(1,2,3,red)]",
        "bg-[linear-gradient(red)]",
    ] {
        assert_eq!(
            compiler.evaluate(invalid, &normal).background_fill(),
            None,
            "{invalid}"
        );
    }
}

#[test]
fn angular_gradient_resolves_hard_stops_and_hover() -> Result<(), Box<dyn std::error::Error>> {
    use apex::scene::Fill;

    let compiler = UtilityCompiler::default();
    let classes = "bg-[linear-gradient(135deg,purple,pink,blue,aqua)] hover:bg-[linear-gradient(.25turn,rgba(255,_0,_0,_0)_20%,pink,blue_60%,aqua_45%)]";
    let normal = StyleState::new();
    let fill = |state| match compiler.evaluate(classes, &state).background_fill() {
        Some(Fill::LinearSrgb(gradient)) => Ok(gradient),
        _ => Err("missing gradient"),
    };
    let resting = fill(normal.clone())?;
    let offsets =
        |g: &apex::scene::LinearGradient| g.stops().iter().map(|s| s.0).collect::<Vec<_>>();
    assert_eq!(offsets(&resting), [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0]);
    let [dx, dy] = resting.axis([160.0, 48.0]);
    assert!((dx - 1.0 / 208.0).abs() < 1e-8 && (dy - dx).abs() < 1e-8);
    let hover = fill(normal.with_hovered(true))?;
    assert_eq!(hover.axis([160.0, 48.0]), [1.0 / 160.0, 0.0]);
    assert!(
        offsets(&hover)
            .into_iter()
            .zip([0.2, 0.4, 0.6, 0.6])
            .all(|(a, b)| (a - b).abs() < f32::EPSILON)
    );
    assert_eq!(hover.srgb_at(0.0), [0.0; 4]);
    assert_eq!(hover.srgb_at(0.6), [0.0, 1.0, 1.0, 1.0]);
    Ok(())
}
