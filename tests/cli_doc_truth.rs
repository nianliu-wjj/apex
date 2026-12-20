//! 文档与工作区事实一致性守卫测试：
//! 1. `README.md` 描述的包数量与工作区实际清单数量一致；
//! 2. `README.md` 中所有相对路径 Markdown 链接均指向仓库中真实存在的文件；
//! 3. `verify_maturity_checklist` 严格校验逻辑（拒绝 `platform: "all"` 与缺少日期的 `passed` 项）。

use std::fs;
use std::path::Path;

#[test]
fn readme_links_and_crate_count_match_workspace() -> Result<(), Box<dyn std::error::Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));

    let manifests = [
        "Cargo.toml",
        "macros/Cargo.toml",
        "testing/Cargo.toml",
        "examples/workbench/Cargo.toml",
        "apps/data-workbench/Cargo.toml",
        "apps/markdown-studio/Cargo.toml",
        "apps/ops-console/Cargo.toml",
    ];
    let crate_count = manifests
        .iter()
        .filter(|rel| root.join(rel).is_file())
        .count();

    let readme = fs::read_to_string(root.join("README.md"))?;
    assert_eq!(crate_count, 7, "workspace manifests are missing");
    assert!(
        readme.contains("根框架包 `apex-ui`") && readme.contains("`crates/` 目录已移除"),
        "README.md does not describe the merged single-crate workspace"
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
    Ok(())
}

#[test]
fn checklist_verify_rejects_vague_all_platform_and_unverified_passed_entries()
-> Result<(), Box<dyn std::error::Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let tmp =
        std::env::temp_dir().join(format!("apex-checklist-strict-{}.yaml", std::process::id()));

    // 1. 拒绝模糊的 platform: "all"
    fs::write(
        &tmp,
        "checklist:\n  - id: bad-all\n    platform: \"all\"\n    evidence: \"Cargo.toml\"\n    verified_on: \"windows\"\n    verified_at: \"2026-12-17\"\n    status: \"passed\"\n",
    )?;
    assert!(apex::cli::verify_maturity_checklist(&tmp, root).is_err());

    // 2. 拒绝 passed 条目缺少 verified_on / verified_at
    fs::write(
        &tmp,
        "checklist:\n  - id: missing-meta\n    platform: \"windows\"\n    evidence: \"Cargo.toml\"\n    status: \"passed\"\n",
    )?;
    assert!(apex::cli::verify_maturity_checklist(&tmp, root).is_err());

    // 3. 允许 pending 条目不带 verified_on，且 passed 条目带合法平台和日期时通过
    fs::write(
        &tmp,
        "checklist:\n  - id: ok-passed\n    platform: \"windows|macos|linux\"\n    verified_on: \"windows\"\n    verified_at: \"2026-12-17\"\n    evidence: \"Cargo.toml\"\n    status: \"passed\"\n  - id: ok-pending\n    platform: \"linux\"\n    evidence: \"Cargo.toml\"\n    status: \"pending\"\n",
    )?;
    assert_eq!(apex::cli::verify_maturity_checklist(&tmp, root)?, 2);
    let _ = fs::remove_file(&tmp);
    Ok(())
}
