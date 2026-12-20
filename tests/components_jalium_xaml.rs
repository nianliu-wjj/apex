//! Jalium.UI 依赖属性元数据（validate/coerce/on_changed/override_metadata/inherits）
//! 与 JALXAML 解析、标记扩展、实时结构差分补丁及 Element 编译回归测试。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use apex::components::{
    DependencyPropertyError, DependencyPropertyMetadata, ManagedPropertySlot, PropertyInvalidation,
    ResourceDictionary, ResourceValue, Ui, XamlError, XamlMarkupExtension, XamlNode, XamlPatchOp,
    apply_xaml_patch, compile_xaml_to_element, diff_xaml_trees, parse_jalxaml,
};
use apex::core::{Color, PhysicalSize};
use apex::reactive::ValuePriority;
use apex::scene::Scene;
use apex::text::TextSystem;

#[test]
fn dependency_property_validate_coerce_changed_and_metadata_override()
-> Result<(), Box<dyn std::error::Error>> {
    let changes = Rc::new(RefCell::new(Vec::<(f32, f32)>::new()));
    let log_base = Rc::clone(&changes);
    let mut prop = DependencyPropertyMetadata::new(
        "Slider",
        "Value",
        50.0_f32,
        PropertyInvalidation::none().with_render().with_inherits(),
    )
    .with_validate(|v| v.is_finite())
    .with_coerce(|v| v.clamp(0.0, 100.0))
    .with_on_changed(move |old, new| log_base.borrow_mut().push((*old, *new)));

    // 1. 基础校验拒绝 NaN，并保持有效值不变。
    let mut slot = ManagedPropertySlot::new(prop.clone());
    assert_eq!(*slot.effective(), 50.0);
    assert_eq!(
        slot.set_at(ValuePriority::Local, f32::NAN, 1),
        Err(DependencyPropertyError::ValidationFailed {
            property: String::from("Value")
        })
    );
    assert_eq!(*slot.effective(), 50.0);

    // 2. 写入越界值 180.0 时自动通过 coerce 钳制为 100.0，并触发一次 on_changed 与渲染失效。
    let (local_id, inv) = slot.set_at(ValuePriority::Local, 180.0, 2)?;
    assert_eq!(*slot.effective(), 100.0);
    assert!(inv.is_some_and(PropertyInvalidation::affects_render));
    assert_eq!(*changes.borrow(), vec![(50.0, 100.0)]);

    // 3. 动画层优先级高于本地层；清除动画层后自动回落到本地层 100.0。
    let _ = slot.set_at(ValuePriority::Animation, 25.0, 3)?;
    assert_eq!(*slot.effective(), 25.0);
    let _ = slot.clear_priority(ValuePriority::Animation);
    assert_eq!(*slot.effective(), 100.0);

    // 4. 移除本地层后回落到继承层，继承层清空后回到默认值 50.0。
    let _ = slot.set_inherited(Some(72.0));
    assert_eq!(*slot.effective(), 100.0);
    let _ = slot.remove_entry(local_id);
    assert_eq!(*slot.effective(), 72.0);
    let _ = slot.set_inherited(None);
    assert_eq!(*slot.effective(), 50.0);

    // 5. 派生控件类型覆盖元数据（新默认值与新钳制范围）。
    prop.override_metadata(
        "VolumeSlider",
        10.0,
        PropertyInvalidation::none().with_measure().with_render(),
        Some(Rc::new(|v| v.clamp(0.0, 10.0))),
        None,
    );
    let derived_meta = prop.resolve_for_type("VolumeSlider");
    let mut derived_slot = ManagedPropertySlot::new(derived_meta);
    assert_eq!(*derived_slot.effective(), 10.0);
    let (_, derived_inv) = derived_slot.set_at(ValuePriority::Local, 99.0, 4)?;
    // coerce 将 99.0 钳制为 10.0，与当前值相等故不触发重复失效。
    assert!(derived_inv.is_none());
    let (_, down_inv) = derived_slot.set_at(ValuePriority::Local, 4.0, 5)?;
    assert!(down_inv.is_some_and(PropertyInvalidation::affects_measure));
    assert_eq!(*derived_slot.effective(), 4.0);
    Ok(())
}

#[test]
fn jalxaml_parses_extensions_diffs_patches_and_compiles_to_mounted_ui()
-> Result<(), Box<dyn std::error::Error>> {
    let v1_src = r#"
        <!-- Jalium.UI live view -->
        <StackPanel xmlns="http://jalium.ui/2026" xmlns:x="http://jalium.ui/xaml"
                    x:Name="root-panel" Orientation="Vertical" Padding="12" Spacing="8"
                    Background="{StaticResource SurfaceBg}">
            <TextBlock x:Name="title" Text="{Binding Title, Mode=OneWay, FallbackValue=Untitled}" FontSize="18" />
            <Button x:Name="submit" Grid.Row="1" Content="Save &amp; Apply" Width="140" Height="36" />
        </StackPanel>
    "#;
    let v2_src = r#"
        <StackPanel x:Name="root-panel" Orientation="Horizontal" Width="640" Height="320" Padding="16" Spacing="8"
                    Background="{StaticResource SurfaceBg}">
            <TextBlock x:Name="title" Text="{Binding Title, Mode=TwoWay}" FontSize="20" />
            <Button x:Name="submit" Grid.Row="2" Content="Saved" Width="160" Height="36" />
            <TextBlock x:Name="status" Text="Ready" />
        </StackPanel>
    "#;

    let mut tree = parse_jalxaml(v1_src)?;
    let target = parse_jalxaml(v2_src)?;
    assert_eq!(tree.tag(), "StackPanel");
    assert_eq!(tree.key(), Some("root-panel"));
    assert_eq!(tree.children().len(), 2);
    assert_eq!(
        tree.children()[1].attribute("Content"),
        Some("Save & Apply")
    );
    assert_eq!(tree.children()[1].attribute("Grid.Row"), Some("1"));

    assert_eq!(
        XamlNode::parse_markup_extension("{Binding Title, Mode=TwoWay, FallbackValue=Empty}"),
        Some(XamlMarkupExtension::Binding {
            path: String::from("Title"),
            mode: String::from("TwoWay"),
            fallback: Some(String::from("Empty")),
        })
    );

    // 实时结构差分补丁应用后必须与 v2 树逐节点等价。
    let ops = diff_xaml_trees(&tree, &target);
    assert!(
        ops.iter()
            .any(|op| matches!(op, XamlPatchOp::InsertChild { .. }))
    );
    assert!(ops.iter().any(
        |op| matches!(op, XamlPatchOp::SetAttachedProperty { name, .. } if name == "Grid.Row")
    ));
    apply_xaml_patch(&mut tree, &ops)?;
    assert_eq!(tree, target);

    // 错误标签闭合返回明确错误。
    assert!(matches!(
        parse_jalxaml("<StackPanel><TextBlock></StackPanel>"),
        Err(XamlError::MismatchedTag { .. })
    ));

    // 编译为真实 Element 并挂载到 Ui 同步布局。
    let mut resources = ResourceDictionary::new();
    resources.insert("SurfaceBg", ResourceValue::Color(Color::rgb(245, 247, 250)));
    let mut data = BTreeMap::new();
    data.insert(String::from("Title"), String::from("Jalium Live Patch"));

    let element = compile_xaml_to_element(&tree, &resources, &data);
    let mut scene = Scene::default();
    let mut fonts = TextSystem::without_system_fonts();
    fonts.register_font_with_alias(font_test_data::CANTARELL_VF_TRIMMED.to_vec(), "sans-serif")?;
    let mut ui = Ui::new(&mut scene, fonts)?;
    ui.set_view(&mut scene, element)?;
    ui.sync(&mut scene, PhysicalSize::new(640, 320), 1.0)?;

    let root_id = ui.find_by_key("root-panel").ok_or("missing root-panel")?;
    let submit_id = ui.find_by_key("submit").ok_or("missing submit")?;
    let title_id = ui.find_by_key("title").ok_or("missing title node")?;
    assert_eq!(ui.label(title_id), Some("Jalium Live Patch"));
    let status_id = ui.find_by_key("status").ok_or("missing status node")?;
    assert_eq!(ui.label(status_id), Some("Ready"));
    assert!(
        ui.bounds(title_id).is_some(),
        "root={:?} submit={:?} title={:?} status={:?}",
        ui.bounds(root_id),
        ui.bounds(submit_id),
        ui.bounds(title_id),
        ui.bounds(status_id)
    );
    Ok(())
}
