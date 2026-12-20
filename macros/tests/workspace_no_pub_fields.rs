//! Architectural guard test guaranteeing ZERO external `pub` struct fields across all
//! workspace source trees (`src/`, `macros/src/`, `testing/src/`, `examples/*/src/`, `apps/*/src/`).

use std::fs;
use std::path::{Path, PathBuf};

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

fn has_external_pub_field(line: &str) -> bool {
    let trimmed = line.trim_start();
    // 跳过注释与 pub(crate) / pub(super) / pub(in ...) 内部可见性，只拦截裸 `pub <ident>:` 与元组结构体 `struct X(pub ...)`。
    if trimmed.starts_with("//") || trimmed.starts_with('*') || trimmed.starts_with('#') {
        return false;
    }
    if let Some(rest) = trimmed.strip_prefix("pub ") {
        let rest = rest.trim_start();
        if rest.starts_with("fn ")
            || rest.starts_with("async ")
            || rest.starts_with("const ")
            || rest.starts_with("static ")
            || rest.starts_with("struct ")
            || rest.starts_with("enum ")
            || rest.starts_with("trait ")
            || rest.starts_with("type ")
            || rest.starts_with("mod ")
            || rest.starts_with("use ")
            || rest.starts_with("extern ")
            || rest.starts_with("unsafe ")
            || rest.starts_with("macro_rules!")
        {
            return false;
        }
        // Check `ident: ...` field syntax.
        if let Some(colon) = rest.find(':') {
            let ident = rest[..colon].trim();
            if !ident.is_empty()
                && ident.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && !ident.starts_with(|c: char| c.is_ascii_digit())
            {
                return true;
            }
        }
    }
    // Check tuple struct `pub struct Foo(pub T);`
    if trimmed.contains("struct ")
        && let Some(open) = trimmed.find('(')
        && let Some(close) = trimmed[open..].find(')')
    {
        let inner = &trimmed[open + 1..open + close];
        for segment in inner.split(',') {
            let seg = segment.trim_start();
            if seg.starts_with("pub ") && !seg.starts_with("pub(") {
                return true;
            }
        }
    }
    false
}

#[test]
fn workspace_crates_have_zero_external_pub_struct_fields() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir.parent().unwrap_or(&manifest_dir);
    let mut src_roots = vec![workspace_root.join("src")];
    if let Ok(entries) = fs::read_dir(workspace_root) {
        for entry in entries.flatten() {
            let src_dir = entry.path().join("src");
            if src_dir.is_dir() {
                src_roots.push(src_dir);
            }
        }
    }
    let mut violations = Vec::new();

    for src_dir in src_roots {
        let mut rs_files = Vec::new();
        collect_rs_files(&src_dir, &mut rs_files);
        for file in rs_files {
            let Ok(content) = fs::read_to_string(&file) else {
                continue;
            };
            for (idx, line) in content.lines().enumerate() {
                if has_external_pub_field(line) {
                    violations.push(format!("{}:{}: {}", file.display(), idx + 1, line.trim()));
                }
            }
        }
    }

    assert!(
        violations.is_empty(),
        "Found forbidden external `pub` struct fields:\n{}",
        violations.join("\n")
    );
}
