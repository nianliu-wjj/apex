//! Tests for Domain 8 (`apex-cli`): rpm/PKGBUILD/macOS notarize-staple packaging metadata,
//! transactional backup-and-rollback updater, candidate-verified hot reloader, doc symbol
//! existence verification, and single-source ToolSpec -> CLI help + MCP JSON schema generation.

use apex::cli::{
    DocSymbolVerifier, ExtendedPackageFormat, ToolParamSpec, ToolSpec, TransactionalUpdater,
    VerifiedDevReloader, generate_extended_package_descriptor, macos_notarize_staple_plan,
};

#[test]
fn cli_extended_packaging_rollback_updater_verified_reload_docs_and_toolspec_work()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. rpm .spec + Arch PKGBUILD + macOS notarize/staple 流水线契约。
    let rpm = generate_extended_package_descriptor(
        ExtendedPackageFormat::RpmSpec,
        "apex-studio",
        "1.2.0",
        "Apex Native UI Studio",
    );
    assert!(rpm.contains("Name: apex-studio"));
    assert!(rpm.contains("Version: 1.2.0"));

    let pkgbuild = generate_extended_package_descriptor(
        ExtendedPackageFormat::ArchPkgbuild,
        "apex-studio",
        "1.2.0",
        "Apex Native UI Studio",
    );
    assert!(pkgbuild.contains("pkgname=apex-studio"));
    assert!(pkgbuild.contains("pkgver=1.2.0"));

    let plan = macos_notarize_staple_plan("dist/Apex.dmg", "Developer ID Application");
    assert!(plan.iter().any(|cmd| cmd.contains("notarytool")));
    assert!(plan.iter().any(|cmd| cmd.contains("stapler staple")));

    // 2. 事务化更新器：升级前备份旧二进制，启动健康探针失败自动回滚。
    let target = std::env::temp_dir().join("apex_cli_tx_updater_bin.dat");
    std::fs::write(&target, b"v1.0-binary")?;
    let updater = TransactionalUpdater::new(&target);
    let err = updater.apply_with_health_check(b"v2.0-broken", |_bytes| false);
    assert!(err.is_err());
    assert_eq!(std::fs::read(&target)?, b"v1.0-binary");
    updater.apply_with_health_check(b"v2.1-good", |bytes| bytes == b"v2.1-good")?;
    assert_eq!(std::fs::read(&target)?, b"v2.1-good");
    let _ = std::fs::remove_file(&target);
    let _ = std::fs::remove_file(target.with_extension("bak"));

    // 3. 候选构建预验证热重载：坏构建保留旧 UI 与焦点/滚动状态不丢。
    let mut reloader = VerifiedDevReloader::new("rev-1", "input.search", 240.0);
    assert!(reloader.try_swap("rev-2-broken", false).is_err());
    assert_eq!(reloader.active_revision(), "rev-1");
    assert_eq!(reloader.focus_id(), "input.search");
    assert_eq!(reloader.scroll_y(), 240.0);
    reloader.try_swap("rev-3-ok", true)?;
    assert_eq!(reloader.active_revision(), "rev-3-ok");

    // 4. 文档符号存在性校验：声明缺失符号即报错。
    let missing = DocSymbolVerifier::verify(
        &["Button", "GhostWidget"],
        "pub fn button() {} pub struct Button;",
    );
    assert_eq!(missing, vec!["GhostWidget"]);

    // 5. ToolSpec 单一事实源同时产出 CLI help 与 MCP JSON Schema。
    let spec = ToolSpec::new("package", "Build cross-platform installers")
        .with_param(ToolParamSpec::new("target", "string", true, "Target OS"));
    assert!(spec.to_cli_help().contains("--target"));
    let schema = spec.to_mcp_schema_json();
    assert!(schema.contains("\"name\":\"package\""));
    assert!(schema.contains("\"required\":[\"target\"]"));
    Ok(())
}
