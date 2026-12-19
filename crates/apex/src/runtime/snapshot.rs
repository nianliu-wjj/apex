//! Hot-reload state snapshots (restart + restore) and runtime theme data hot-swap without recompile.

use std::collections::BTreeMap;

use apex::components::{ColorToken, Theme};
use apex::core::Color;
use thiserror::Error;

/// Errors returned when encoding or decoding a hot-reload snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum SnapshotError {
    /// Snapshot wire text is malformed or missing a required section.
    #[error("invalid snapshot format: {0}")]
    Malformed(String),
}

/// Serializable window geometry and title state for hot-restart recovery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowSnapshot {
    id: String,
    title: String,
    width: u32,
    height: u32,
    x: i32,
    y: i32,
}

impl WindowSnapshot {
    /// Creates a window geometry snapshot.
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        width: u32,
        height: u32,
        x: i32,
        y: i32,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            width,
            height,
            x,
            y,
        }
    }

    /// Window identifier.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Window title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Window width in logical pixels.
    #[must_use]
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// Window height in logical pixels.
    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// Window X origin.
    #[must_use]
    pub const fn x(&self) -> i32 {
        self.x
    }

    /// Window Y origin.
    #[must_use]
    pub const fn y(&self) -> i32 {
        self.y
    }
}

/// Complete application snapshot persisted across hot-restarts (`apex dev`).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct AppSnapshot {
    version: u32,
    windows: Vec<WindowSnapshot>,
    stores: BTreeMap<String, String>,
    routes: Vec<String>,
}

impl AppSnapshot {
    /// Creates an empty v1 application snapshot.
    #[must_use]
    pub fn new() -> Self {
        Self {
            version: 1,
            windows: Vec::new(),
            stores: BTreeMap::new(),
            routes: Vec::new(),
        }
    }

    /// Adds a window entry to the snapshot.
    pub fn push_window(&mut self, window: WindowSnapshot) {
        self.windows.push(window);
    }

    /// Records a named store value entry.
    pub fn insert_store(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.stores.insert(key.into(), value.into());
    }

    /// Appends a navigation route path entry.
    pub fn push_route(&mut self, route: impl Into<String>) {
        self.routes.push(route.into());
    }

    /// Snapshot format version.
    #[must_use]
    pub const fn version(&self) -> u32 {
        self.version
    }

    /// Captured window entries.
    #[must_use]
    pub fn windows(&self) -> &[WindowSnapshot] {
        &self.windows
    }

    /// Captured key-value store entries.
    #[must_use]
    pub const fn stores(&self) -> &BTreeMap<String, String> {
        &self.stores
    }

    /// Captured navigation history routes.
    #[must_use]
    pub fn routes(&self) -> &[String] {
        &self.routes
    }

    /// Encodes the snapshot into a deterministic line-oriented text format without external dependencies.
    #[must_use]
    pub fn encode(&self) -> String {
        let mut out = format!("APEX_SNAPSHOT {}\n", self.version);
        for w in &self.windows {
            out.push_str(&format!(
                "WIN\t{}\t{}\t{}\t{}\t{}\t{}\n",
                escape_field(&w.id),
                escape_field(&w.title),
                w.width,
                w.height,
                w.x,
                w.y
            ));
        }
        for (k, v) in &self.stores {
            out.push_str(&format!(
                "STORE\t{}\t{}\n",
                escape_field(k),
                escape_field(v)
            ));
        }
        for r in &self.routes {
            out.push_str(&format!("ROUTE\t{}\n", escape_field(r)));
        }
        out
    }

    /// Decodes a snapshot produced by [`Self::encode`].
    ///
    /// # Errors
    /// Returns [`SnapshotError::Malformed`] if the header or any record is invalid.
    pub fn decode(raw: &str) -> Result<Self, SnapshotError> {
        let mut lines = raw.lines();
        let header = lines
            .next()
            .ok_or_else(|| SnapshotError::Malformed(String::from("missing header")))?;
        let ver_str = header
            .strip_prefix("APEX_SNAPSHOT ")
            .ok_or_else(|| SnapshotError::Malformed(String::from("invalid header prefix")))?;
        let version = ver_str
            .trim()
            .parse::<u32>()
            .map_err(|_| SnapshotError::Malformed(String::from("invalid version number")))?;

        let mut snap = Self {
            version,
            windows: Vec::new(),
            stores: BTreeMap::new(),
            routes: Vec::new(),
        };

        for line in lines {
            if line.trim().is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.split('\t').collect();
            match parts.first().copied() {
                Some("WIN") if parts.len() == 7 => {
                    let width = parts[3]
                        .parse::<u32>()
                        .map_err(|_| SnapshotError::Malformed(String::from("bad window width")))?;
                    let height = parts[4]
                        .parse::<u32>()
                        .map_err(|_| SnapshotError::Malformed(String::from("bad window height")))?;
                    let x = parts[5]
                        .parse::<i32>()
                        .map_err(|_| SnapshotError::Malformed(String::from("bad window x")))?;
                    let y = parts[6]
                        .parse::<i32>()
                        .map_err(|_| SnapshotError::Malformed(String::from("bad window y")))?;
                    snap.windows.push(WindowSnapshot::new(
                        unescape_field(parts[1]),
                        unescape_field(parts[2]),
                        width,
                        height,
                        x,
                        y,
                    ));
                }
                Some("STORE") if parts.len() == 3 => {
                    snap.stores
                        .insert(unescape_field(parts[1]), unescape_field(parts[2]));
                }
                Some("ROUTE") if parts.len() == 2 => {
                    snap.routes.push(unescape_field(parts[1]));
                }
                _ => {
                    return Err(SnapshotError::Malformed(format!("unknown record: {line}")));
                }
            }
        }
        Ok(snap)
    }
}

/// Parses a `key=#RRGGBB` theme stylesheet text to hot-update a [`Theme`] at runtime without recompiling.
///
/// # Errors
/// Returns [`SnapshotError::Malformed`] if any color value or token name is invalid.
pub fn parse_hot_theme_overrides(base: Theme, spec: &str) -> Result<Theme, SnapshotError> {
    let mut theme = base;
    for line in spec.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let (key, val) = trimmed
            .split_once('=')
            .ok_or_else(|| SnapshotError::Malformed(format!("expected key=#RRGGBB: {trimmed}")))?;
        let color = parse_hex_color(val.trim())?;
        let token = match key.trim().to_ascii_lowercase().as_str() {
            "canvas" => ColorToken::Canvas,
            "surface" => ColorToken::Surface,
            "text" => ColorToken::Text,
            "action" => ColorToken::Action,
            "hover" => ColorToken::Hover,
            "pressed" => ColorToken::Pressed,
            "on_action" => ColorToken::OnAction,
            "disabled" => ColorToken::Disabled,
            "on_disabled" => ColorToken::OnDisabled,
            "focus" => ColorToken::Focus,
            "selection" => ColorToken::Selection,
            other => {
                return Err(SnapshotError::Malformed(format!(
                    "unknown color token '{other}'"
                )));
            }
        };
        theme = theme.with(token, color);
    }
    Ok(theme)
}

fn parse_hex_color(raw: &str) -> Result<Color, SnapshotError> {
    let hex = raw.strip_prefix('#').unwrap_or(raw);
    if hex.len() != 6 || !hex.is_ascii() {
        return Err(SnapshotError::Malformed(format!(
            "invalid hex color '{raw}'"
        )));
    }
    let r = u8::from_str_radix(&hex[0..2], 16)
        .map_err(|_| SnapshotError::Malformed(format!("invalid red channel in '{raw}'")))?;
    let g = u8::from_str_radix(&hex[2..4], 16)
        .map_err(|_| SnapshotError::Malformed(format!("invalid green channel in '{raw}'")))?;
    let b = u8::from_str_radix(&hex[4..6], 16)
        .map_err(|_| SnapshotError::Malformed(format!("invalid blue channel in '{raw}'")))?;
    Ok(Color::rgb(r, g, b))
}

fn escape_field(raw: &str) -> String {
    raw.replace('\\', "\\\\")
        .replace('\t', "\\t")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

fn unescape_field(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}
