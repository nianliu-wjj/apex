//! U4 组件矩阵与故事书全覆盖门禁：`components.toml` 中的每一条 canonical 组件
//! 都必须在 `guides/COMPONENT_MATRIX.md` 与 `guides/COMPONENT_STORYBOOK.md` 中有对应行。

use std::fs;
use std::path::Path;

use apex_cli::parse_manifest;

#[test]
fn every_canonical_component_has_matrix_and_storybook_rows()
-> Result<(), Box<dyn std::error::Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .ok_or("workspace root")?;
    let manifest = fs::read_to_string(root.join("components.toml"))?;
    let entries = parse_manifest(&manifest, "component")?;
    assert!(
        entries.len() >= 78,
        "expected at least 78 canonical entries in components.toml, got {}",
        entries.len()
    );

    let matrix = fs::read_to_string(root.join("guides/COMPONENT_MATRIX.md"))?;
    let missing_matrix: Vec<&str> = entries
        .iter()
        .map(apex_cli::ManifestEntry::id)
        .filter(|id| !matrix.contains(&format!("`{id}`")))
        .collect();
    assert!(
        missing_matrix.is_empty(),
        "guides/COMPONENT_MATRIX.md 缺少 canonical 组件行: {missing_matrix:?}"
    );

    let storybook = fs::read_to_string(root.join("guides/COMPONENT_STORYBOOK.md"))?;
    let missing_storybook: Vec<&str> = entries
        .iter()
        .map(apex_cli::ManifestEntry::id)
        .filter(|id| !storybook.contains(&format!("`{id}`")))
        .collect();
    assert!(
        missing_storybook.is_empty(),
        "guides/COMPONENT_STORYBOOK.md 缺少 canonical 组件索引: {missing_storybook:?}"
    );
    Ok(())
}
