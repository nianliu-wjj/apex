//! Tests for runtime-reflectable metadata signatures (`#[derive(ReflectMeta)]`) and
//! compile-time optimization/patch-flag analysis in `apex-macros`.

use apex_macros::ReflectMeta;

#[derive(ReflectMeta)]
#[allow(dead_code)]
struct SampleButtonProps {
    label: String,
    disabled: bool,
    width: f32,
}

#[test]
fn reflect_meta_emits_field_signatures_and_cross_language_stubs() {
    let meta = SampleButtonProps::reflect_meta();
    assert_eq!(meta.type_name(), "SampleButtonProps");
    assert_eq!(meta.fields().len(), 3);
    assert_eq!(meta.fields()[0], ("label", "String"));
    assert_eq!(meta.fields()[1], ("disabled", "bool"));
    assert_eq!(meta.fields()[2], ("width", "f32"));

    let ts = SampleButtonProps::typescript_interface();
    assert!(ts.contains("export interface SampleButtonProps"));
    assert!(ts.contains("label: string;"));
    assert!(ts.contains("disabled: boolean;"));
    assert!(ts.contains("width: number;"));

    let pyi = SampleButtonProps::python_stub();
    assert!(pyi.contains("class SampleButtonProps:"));
    assert!(pyi.contains("label: str"));
    assert!(pyi.contains("disabled: bool"));
    assert!(pyi.contains("width: float"));
}
