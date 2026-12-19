//! `apex css build|check` 端到端：扫描、判定未知类、输出 Preflight 与主题变量。

use std::fs;
use std::path::PathBuf;

use apex::cli::{build_css, check_css, run_from_args};

fn temp_dir(name: &str) -> std::io::Result<PathBuf> {
    let dir = std::env::temp_dir().join(format!("apex-css-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

#[test]
fn build_emits_preflight_theme_vars_and_utility_classes() -> Result<(), Box<dyn std::error::Error>>
{
    let dir = temp_dir("build")?;
    let src = dir.join("app.css");
    fs::write(
        &src,
        r#"
@theme {
  --color-brand: #0f172a;
  --radius-card: 14px;
}
@utility tab-4 { tab-size: 4; }
@source "./ui";
"#,
    )?;
    let ui = dir.join("ui");
    fs::create_dir_all(&ui)?;
    fs::write(
        ui.join("view.rs"),
        r#"let el = Element::row([]).classes("flex items-center gap-4");"#,
    )?;

    let out = dir.join("dist/app.css");
    let result = build_css(&src, &out, true)?;
    assert!(result.report().files_scanned() >= 1);
    assert!(result.report().classes().contains("flex"));
    assert!(result.report().classes().contains("items-center"));
    assert!(
        result.report().unknown().is_empty(),
        "{:?}",
        result.report().unknown()
    );

    let written = fs::read_to_string(&out)?;
    assert!(written.contains("--color-brand: #0f172a;"));
    assert!(written.contains("--radius-card: 14px;"));
    assert!(written.contains(".tab-4"));
    // Preflight 包含盒模型重置。
    assert!(written.contains("box-sizing"));
    Ok(())
}

#[test]
fn check_reports_unknown_utilities_without_writing() -> Result<(), Box<dyn std::error::Error>> {
    let dir = temp_dir("check")?;
    let src = dir.join("app.css");
    fs::write(&src, "@source \"./ui\";")?;
    let ui = dir.join("ui");
    fs::create_dir_all(&ui)?;
    fs::write(
        ui.join("view.rs"),
        r#"let el = Element::row([]).classes("flex totally-made-up-class");"#,
    )?;

    let result = check_css(&src)?;
    assert!(result.css().is_empty());
    assert!(result.report().unknown().contains("totally-made-up-class"));
    assert!(!result.report().unknown().contains("flex"));
    Ok(())
}

#[test]
fn custom_variant_prefixes_still_resolve_their_base_utility()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = temp_dir("variant")?;
    let src = dir.join("app.css");
    fs::write(&src, "@source \"./ui\";")?;
    let ui = dir.join("ui");
    fs::create_dir_all(&ui)?;
    fs::write(
        ui.join("view.rs"),
        r#"let el = Element::row([]).classes("hover:bg-blue-600 dark:items-center");"#,
    )?;
    let result = check_css(&src)?;
    assert!(
        result.report().unknown().is_empty(),
        "unexpected unknowns: {:?}",
        result.report().unknown()
    );
    Ok(())
}

#[test]
fn cli_rejects_unknown_css_mode() {
    let args = vec!["css".to_owned(), "frobnicate".to_owned()];
    assert!(run_from_args(&args).is_err());
}

#[test]
fn cli_check_fails_on_unknown_class_and_passes_on_clean_input()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = temp_dir("cli")?;
    let src = dir.join("app.css");
    fs::write(&src, "@source \"./ui\";")?;
    let ui = dir.join("ui");
    fs::create_dir_all(&ui)?;
    fs::write(ui.join("a.rs"), r#"Element::row([]).classes("flex")"#)?;

    let ok = run_from_args(&[
        "css".to_owned(),
        "check".to_owned(),
        "--input".to_owned(),
        src.display().to_string(),
    ])?;
    assert!(ok.contains("no unknown utilities"));

    fs::write(
        ui.join("a.rs"),
        r#"Element::row([]).classes("not-a-real-class")"#,
    )?;
    let err = run_from_args(&[
        "css".to_owned(),
        "check".to_owned(),
        "--input".to_owned(),
        src.display().to_string(),
    ]);
    assert!(err.is_err());
    Ok(())
}
