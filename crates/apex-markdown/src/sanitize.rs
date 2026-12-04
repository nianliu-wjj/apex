//! Strict HTML label, SVG markup, URL sanitization, and local asset trust-boundary validation.

use std::fs;
use std::path::{Path, PathBuf};

/// Failure returned when a local asset path escapes the trusted workspace root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetPathError {
    reason: String,
}

impl std::fmt::Display for AssetPathError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.reason)
    }
}

impl std::error::Error for AssetPathError {}

/// Canonicalizes `candidate` and verifies it resides strictly inside `workspace_root`,
/// blocking `../` traversal and symlink escapes (`docs/APEX.md` §9.7).
///
/// # Errors
/// Returns [`AssetPathError`] if either path cannot be canonicalized or `candidate` escapes `workspace_root`.
pub fn validate_local_asset_path(
    workspace_root: &Path,
    candidate: &Path,
) -> Result<PathBuf, AssetPathError> {
    let root_canon = fs::canonicalize(workspace_root).map_err(|err| AssetPathError {
        reason: format!("workspace root canonicalize failed: {err}"),
    })?;
    let candidate_canon = fs::canonicalize(candidate).map_err(|err| AssetPathError {
        reason: format!("asset path canonicalize failed: {err}"),
    })?;
    if !candidate_canon.starts_with(&root_canon) {
        return Err(AssetPathError {
            reason: String::from("asset path escapes trusted workspace boundary"),
        });
    }
    Ok(candidate_canon)
}

/// Sanitizes a URL against dangerous schemes (`javascript:`, `vbscript:`, `data:text/html`).
///
/// Permits `https:`, `http:`, `mailto:`, `#fragment`, and relative paths.
#[must_use]
pub fn sanitize_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lowered: String = trimmed
        .chars()
        .filter(|c| !c.is_control() && !c.is_whitespace())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if lowered.starts_with("javascript:")
        || lowered.starts_with("vbscript:")
        || lowered.starts_with("data:text/html")
    {
        return None;
    }
    if lowered.starts_with("https://")
        || lowered.starts_with("http://")
        || lowered.starts_with("mailto:")
        || lowered.starts_with('#')
        || lowered.starts_with('/')
        || lowered.starts_with("./")
        || lowered.starts_with("../")
        || !lowered.contains(':')
    {
        Some(trimmed.to_owned())
    } else {
        None
    }
}

/// Strips HTML tags and unsafe attributes from diagram/markdown labels, retaining safe plain text.
#[must_use]
pub fn sanitize_html_label(raw: &str) -> String {
    let stripped_scripts = remove_tag_blocks(raw, "script");
    let stripped_styles = remove_tag_blocks(&stripped_scripts, "style");
    let mut out = String::with_capacity(stripped_styles.len());
    let mut in_tag = false;
    for ch in stripped_styles.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.trim().to_owned()
}

/// Sanitizes external SVG markup by stripping `<script>`, `<foreignObject>`, inline `on*=` handlers,
/// and `javascript:` references.
#[must_use]
pub fn sanitize_svg(svg: &str) -> String {
    let no_script = remove_tag_blocks(svg, "script");
    let no_foreign = remove_tag_blocks(&no_script, "foreignobject");
    let mut result = String::with_capacity(no_foreign.len());
    let mut rest = no_foreign.as_str();
    while let Some(pos) = find_ascii_case_insensitive(rest, " on") {
        // Strip inline event attributes like ` onclick="..."` or ` onload='...'`.
        let before = &rest[..pos];
        let after_on = &rest[pos + 3..];
        let attr_name_len = after_on
            .bytes()
            .take_while(|b| b.is_ascii_alphabetic())
            .count();
        let after_name = &after_on[attr_name_len..].trim_start();
        if attr_name_len > 0 && after_name.starts_with('=') {
            result.push_str(before);
            let after_eq = after_name[1..].trim_start();
            let skipped = if let Some(q) = after_eq.as_bytes().first().copied()
                && (q == b'"' || q == b'\'')
            {
                after_eq[1..]
                    .find(q as char)
                    .map_or(after_eq.len(), |end| end + 2)
            } else {
                after_eq
                    .find(|c: char| c.is_whitespace() || c == '>')
                    .unwrap_or(after_eq.len())
            };
            rest = &after_eq[skipped..];
        } else {
            result.push_str(&rest[..pos + 3]);
            rest = after_on;
        }
    }
    result.push_str(rest);
    replace_case_insensitive(&result, "javascript:", "")
}

fn remove_tag_blocks(input: &str, tag: &str) -> String {
    let open_pat = format!("<{tag}");
    let close_pat = format!("</{tag}>");
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = find_ascii_case_insensitive(rest, &open_pat) {
        out.push_str(&rest[..start]);
        let after_open = &rest[start + open_pat.len()..];
        if let Some(close_pos) = find_ascii_case_insensitive(after_open, &close_pat) {
            rest = &after_open[close_pos + close_pat.len()..];
        } else {
            return out;
        }
    }
    out.push_str(rest);
    out
}

fn find_ascii_case_insensitive(haystack: &str, needle: &str) -> Option<usize> {
    let h = haystack.to_ascii_lowercase();
    let n = needle.to_ascii_lowercase();
    h.find(&n)
}

fn replace_case_insensitive(input: &str, needle: &str, replacement: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(pos) = find_ascii_case_insensitive(rest, needle) {
        out.push_str(&rest[..pos]);
        out.push_str(replacement);
        rest = &rest[pos + needle.len()..];
    }
    out.push_str(rest);
    out
}
