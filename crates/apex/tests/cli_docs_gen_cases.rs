//! Catalog output failures identify the blocked file and preserve existing directories.
use apex::cli::{CliError, generate_catalog_docs};
use std::{
    fs,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn catalog_write_errors_identify_each_output_file() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::temp_dir().join(format!(
        "apex-catalog-write-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    for filename in ["components.md", "index.html"] {
        let out = root.join(filename);
        let blocked = out.join(filename);
        fs::create_dir_all(&blocked)?;
        fs::write(blocked.join("keep"), b"existing")?;

        let Err(CliError::Io { path, .. }) = generate_catalog_docs(&out) else {
            return Err("expected contextual catalog write error".into());
        };
        assert_eq!(path, blocked.display().to_string());
        assert_eq!(fs::read(blocked.join("keep"))?, b"existing");
        if filename == "components.md" {
            assert!(!out.join("index.html").exists());
        } else {
            let markdown = fs::read_to_string(out.join("components.md"))?;
            assert!(markdown.starts_with("# Apex Component Catalog"));
            assert!(markdown.contains("| `Button` | Input |"));
        }
    }
    fs::remove_dir_all(root)?;
    Ok(())
}
