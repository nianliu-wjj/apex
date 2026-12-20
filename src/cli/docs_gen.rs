//! Automatic Markdown and HTML component catalog generator (`apex docs`).

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use crate::cli::error::CliError;

const CATALOG_ENTRIES: &[(&str, &str, &str)] = &[
    ("Text", "Display", "Paragraph and label text primitive"),
    ("Icon", "Display", "Vector/glyph icon slot"),
    ("Image", "Display", "Framed bitmap media surface"),
    ("Avatar", "Display", "User avatar badge with initials"),
    ("Badge", "Display", "Status pill indicator"),
    ("Alert", "Feedback", "Inline informational/error banner"),
    ("Kbd", "Display", "Keyboard shortcut keycap"),
    ("Skeleton", "Feedback", "Loading placeholder block"),
    ("Spinner", "Feedback", "Indeterminate activity indicator"),
    ("Progress", "Feedback", "Determinate progress bar"),
    ("Empty", "Display", "Empty-state guidance card"),
    ("Button", "Input", "Base+Recipe interactive button"),
    ("Toggle", "Input", "Stateful toggle button"),
    ("Checkbox", "Input", "Boolean checkbox control"),
    ("Radio", "Input", "Single-selection radio group"),
    ("Switch", "Input", "On/off switch control"),
    ("Slider", "Input", "Continuous value slider"),
    ("RangeSlider", "Input", "Dual-thumb range slider"),
    ("ColorPicker", "Input", "Hex/sRGB palette picker"),
    ("NumberInput", "Input", "Clamped numeric stepper input"),
    (
        "TextInput",
        "Input",
        "Single-line controlled IME text field",
    ),
    ("Textarea", "Input", "Multi-line text input surface"),
    ("Select", "Input", "Single-select dropdown trigger"),
    ("Combobox", "Input", "Filterable autocomplete input"),
    ("DatePicker", "Input", "Calendar-backed date input"),
    ("Calendar", "Input", "Month grid date selector"),
    ("Tabs", "Navigation", "Keyboard-navigable tab strip"),
    ("Collapsible", "Layout", "Expandable single section"),
    ("Accordion", "Layout", "Multi-section collapsible group"),
    ("Form", "Form", "Sync + concurrent async form model"),
    (
        "VirtualList",
        "Data",
        "100k-row dynamic-height virtual list",
    ),
    ("VirtualTable", "Data", "1024-column pinned windowed table"),
    ("VirtualTree", "Data", "Keyed expandable preorder tree"),
    ("VirtualGrid", "Data", "2D virtualized cell matrix"),
    ("Popover", "Overlay", "Anchored collision-flipping popover"),
    ("Dialog", "Overlay", "Modal dialog with focus trap"),
    ("Sheet", "Overlay", "Edge-anchored modal sheet"),
    ("Drawer", "Overlay", "Slide-over side drawer"),
    ("AlertDialog", "Overlay", "Confirmation modal dialog"),
    ("DropdownMenu", "Overlay", "Anchored action menu"),
    ("ContextMenu", "Overlay", "Pointer-anchored context menu"),
    ("MenuBar", "Navigation", "Top-level application menu bar"),
    ("Toast", "Feedback", "Ephemeral status notification"),
    ("Tooltip", "Overlay", "Hover/focus descriptive hint"),
    ("Card", "Layout", "Elevated surface container"),
    ("Resizable", "Layout", "Draggable split pane container"),
    ("Scroll", "Layout", "Clipped scroll viewport with scrollbar"),
    (
        "Separator",
        "Layout",
        "Horizontal/vertical hairline divider",
    ),
    ("Divider", "Layout", "Horizontal content rule"),
    ("Chip", "Display", "Selectable interactive tag pill"),
    ("ListItem", "Data", "Structured title and subtitle list row"),
    ("KeyValue", "Data", "Compact horizontal key-value pair"),
    ("Toolbar", "Navigation", "Horizontal grouped action strip"),
    ("Breadcrumb", "Navigation", "Hierarchical clickable trail"),
    ("Pagination", "Navigation", "Page switcher with prev/next"),
    ("Backdrop", "Overlay", "Translucent modal scrim surface"),
    ("ToastHost", "Feedback", "Bounded queue toast stack host"),
    (
        "InspectorOverlay",
        "Debug",
        "Compact floating frame telemetry HUD",
    ),
    (
        "InspectorTree",
        "Debug",
        "Semantic/scene hierarchy inspector",
    ),
    (
        "InspectorPanels",
        "Debug",
        "Combined telemetry, diagnostics, and tree panel",
    ),
];

/// Renders the catalog Markdown (`components.md`) and HTML (`index.html`) into `out_dir`.
///
/// # Errors
/// Returns [`CliError::Io`] if writing files fails.
pub fn generate_catalog_docs(out_dir: &Path) -> Result<Vec<PathBuf>, CliError> {
    fs::create_dir_all(out_dir).map_err(|source| CliError::Io {
        path: out_dir.display().to_string(),
        source,
    })?;

    let mut md = String::from(
        "# Apex Component Catalog\n\n| Component | Category | Description |\n| --- | --- | --- |\n",
    );
    let mut rows_html = String::new();
    for &(name, category, desc) in CATALOG_ENTRIES {
        let _ = writeln!(md, "| `{name}` | {category} | {desc} |");
        let _ = writeln!(
            rows_html,
            "<tr><td><code>{name}</code></td><td>{category}</td><td>{desc}</td></tr>"
        );
    }

    let html = format!(
        "<!doctype html>\n<html lang=\"en\">\n<head><meta charset=\"utf-8\"/><title>Apex Component Catalog</title>\n<style>body{{font-family:system-ui,sans-serif;max-width:960px;margin:2rem auto;padding:0 1rem;color:#1c232f;background:#f5f8fc}}table{{width:100%;border-collapse:collapse;background:#fff}}th,td{{padding:8px 12px;border-bottom:1px solid #dce3ec;text-align:left}}th{{background:#ebf1f8}}</style>\n</head>\n<body><h1>Apex Component Catalog ({} widgets)</h1>\n<table><thead><tr><th>Component</th><th>Category</th><th>Description</th></tr></thead>\n<tbody>\n{rows_html}</tbody></table></body></html>\n",
        CATALOG_ENTRIES.len()
    );

    let md_path = out_dir.join("components.md");
    let html_path = out_dir.join("index.html");
    fs::write(&md_path, md).map_err(|source| CliError::Io {
        path: md_path.display().to_string(),
        source,
    })?;
    fs::write(&html_path, html).map_err(|source| CliError::Io {
        path: html_path.display().to_string(),
        source,
    })?;
    Ok(vec![md_path, html_path])
}
