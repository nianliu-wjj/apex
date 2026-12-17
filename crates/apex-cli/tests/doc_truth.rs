//! 文档与事实一致性守卫测试（P2-1 / §6.10.1 / §20.2）：
//! 1. `README.md` 与 `TESTING.md` 中的 crate 数量必须等于实际 `crates/*/Cargo.toml` 数量；
//! 2. `README.md` 中所有相对路径 Markdown 链接必须指向仓库中真实存在的文件；
//! 3. `components.toml` / `features.toml` 仅允许 A6 授权的 `qml-bridge` 标记为 `not_applicable = true`。

use std::fs;
use std::path::Path;

#[test]
fn readme_testing_and_manifests_match_workspace_facts() -> Result<(), Box<dyn std::error::Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .ok_or("workspace root")?;

    let crate_count = fs::read_dir(root.join("crates"))?
        .filter_map(Result::ok)
        .filter(|entry| entry.path().join("Cargo.toml").is_file())
        .count();

    let readme = fs::read_to_string(root.join("README.md"))?;
    assert!(
        readme.contains(&format!("**{crate_count} 个高内聚 crate**")),
        "README.md crate count is stale; actual = {crate_count}"
    );
    let testing = fs::read_to_string(root.join("TESTING.md"))?;
    assert!(
        testing.contains(&format!("{crate_count} 个 crate")),
        "TESTING.md crate count is stale; actual = {crate_count}"
    );

    // 扫描 README.md 中全部 Markdown 相对链接并验证目标存在。
    for (line_no, line) in readme.lines().enumerate() {
        let mut cursor = line;
        while let Some(start) = cursor.find("](") {
            let after = &cursor[start + 2..];
            let Some(end) = after.find(')') else {
                break;
            };
            let target = after[..end].trim();
            if !target.is_empty()
                && !target.starts_with("http://")
                && !target.starts_with("https://")
                && !target.starts_with('#')
            {
                let rel = target.split('#').next().unwrap_or(target);
                assert!(
                    root.join(rel).exists(),
                    "broken README.md link at line {}: `{rel}`",
                    line_no + 1
                );
            }
            cursor = &after[end + 1..];
        }
    }

    // 校验 A6 约束：全仓仅 `qml-bridge` 允许为 `not_applicable = true`。
    let comp_raw = fs::read_to_string(root.join("components.toml"))?;
    let comps = apex_cli::parse_manifest(&comp_raw, "component")?;
    let na_comps: Vec<&str> = comps
        .iter()
        .filter(|e| e.not_applicable())
        .map(apex_cli::ManifestEntry::id)
        .collect();
    assert_eq!(
        na_comps,
        vec!["qml-bridge"],
        "Decision A6 allows only `qml-bridge` to remain not_applicable"
    );

    let feat_raw = fs::read_to_string(root.join("features.toml"))?;
    let feats = apex_cli::parse_manifest(&feat_raw, "feature")?;
    let na_feats: Vec<&str> = feats
        .iter()
        .filter(|e| e.not_applicable())
        .map(apex_cli::ManifestEntry::id)
        .collect();
    assert!(
        na_feats.is_empty(),
        "features.toml should have zero not_applicable entries: {na_feats:?}"
    );

    // 校验成熟度检查清单的所有 evidence 路径、platform 与 verified_on/verified_at 元数据。
    let checked =
        apex_cli::verify_maturity_checklist(&root.join("guides/MATURITY_CHECKLIST.yaml"), root)?;
    assert!(checked >= 20);
    Ok(())
}

#[test]
fn checklist_verify_rejects_vague_all_platform_and_unverified_passed_entries()
-> Result<(), Box<dyn std::error::Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .ok_or("workspace root")?;
    let tmp =
        std::env::temp_dir().join(format!("apex-checklist-strict-{}.yaml", std::process::id()));

    // 1. 拒绝模糊的 platform: "all"
    fs::write(
        &tmp,
        "checklist:\n  - id: bad-all\n    platform: \"all\"\n    evidence: \"Cargo.toml\"\n    verified_on: \"windows\"\n    verified_at: \"2026-12-17\"\n    status: \"passed\"\n",
    )?;
    assert!(apex_cli::verify_maturity_checklist(&tmp, root).is_err());

    // 2. 拒绝 passed 条目缺少 verified_on / verified_at
    fs::write(
        &tmp,
        "checklist:\n  - id: missing-meta\n    platform: \"windows\"\n    evidence: \"Cargo.toml\"\n    status: \"passed\"\n",
    )?;
    assert!(apex_cli::verify_maturity_checklist(&tmp, root).is_err());

    // 3. 允许 pending 条目不带 verified_on，且 passed 条目带合法平台和日期时通过
    fs::write(
        &tmp,
        "checklist:\n  - id: ok-passed\n    platform: \"windows|macos|linux\"\n    verified_on: \"windows\"\n    verified_at: \"2026-12-17\"\n    evidence: \"Cargo.toml\"\n    status: \"passed\"\n  - id: ok-pending\n    platform: \"linux\"\n    evidence: \"Cargo.toml\"\n    status: \"pending\"\n",
    )?;
    assert_eq!(apex_cli::verify_maturity_checklist(&tmp, root)?, 2);
    let _ = fs::remove_file(&tmp);
    Ok(())
}
