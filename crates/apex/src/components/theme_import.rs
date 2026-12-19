//! NSH `nsh-base/src/theme.rs` 对标：shadcn `cssVars` 主题导入。
//!
//! 上游 `Theme::from_json_lenient`（`theme.rs:239`）与 `apply_css_vars`（`:857`）的契约是
//! **宽容但有记录**：
//!
//! - `{ "cssVars": { "theme": {...}, "light": {...}, "dark": {...} } }` 三层；
//! - `theme` 同时作用于明暗，`light` 只覆盖明色、`dark` 只覆盖暗色（暗色继承明色）；
//! - 值可以是颜色字面量、`var(--name)` 引用、或 `calc()` 数值；
//! - **无法识别的内容被跳过并记入 `ignored`，而不是让整份主题失败**——只有「根本不是
//!   JSON」才是硬错误。这保证新版本产出的主题在旧运行时上仍能部分生效；
//! - 命名自己的变量属于循环，必须记录而不是无限递归。
//!
//! Apex 的 `Theme`/`ColorToken` 是静态语义 token；本模块补上从 shadcn 主题文件导入的
//! 能力，产出可迭加在既有 `Theme` 之上的覆盖层。

use std::collections::{BTreeMap, BTreeSet};

/// 导入失败的唯一硬错误：输入不是 JSON 对象。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeImportError(String);

impl ThemeImportError {
    /// 人类可读的原因。
    #[must_use]
    pub fn message(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ThemeImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ThemeImportError {}

/// 一个自适应的颜色值：明色与暗色两套。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdaptiveColor {
    light: [u8; 4],
    dark: [u8; 4],
}

impl AdaptiveColor {
    /// 明色 `0xRRGGBBAA`。
    #[must_use]
    pub const fn light(self) -> [u8; 4] {
        self.light
    }

    /// 暗色 `0xRRGGBBAA`。
    #[must_use]
    pub const fn dark(self) -> [u8; 4] {
        self.dark
    }

    /// 同一颜色同时用于明暗。
    #[must_use]
    pub const fn uniform(rgba: [u8; 4]) -> Self {
        Self {
            light: rgba,
            dark: rgba,
        }
    }
}

/// 导入结果：解析出的 token 与全部被跳过的内容。
#[derive(Debug, Default, Clone, PartialEq)]
pub struct ImportedTheme {
    colors: BTreeMap<String, AdaptiveColor>,
    numbers: BTreeMap<String, f32>,
    ignored: Vec<String>,
}

impl ImportedTheme {
    /// 解析出的自适应颜色，按名字排序。
    #[must_use]
    pub const fn colors(&self) -> &BTreeMap<String, AdaptiveColor> {
        &self.colors
    }

    /// 解析出的数值（例如 `radius`）。
    #[must_use]
    pub const fn numbers(&self) -> &BTreeMap<String, f32> {
        &self.numbers
    }

    /// 被跳过的内容及原因。宽容解析不会因这些条目失败。
    #[must_use]
    pub fn ignored(&self) -> &[String] {
        &self.ignored
    }

    /// 是否完全没有被跳过的内容。
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.ignored.is_empty()
    }

    /// 查询一个颜色。
    #[must_use]
    pub fn color(&self, name: &str) -> Option<AdaptiveColor> {
        self.colors.get(name).copied()
    }

    /// 查询一个数值。
    #[must_use]
    pub fn number(&self, name: &str) -> Option<f32> {
        self.numbers.get(name).copied()
    }

    /// 将导入的 shadcn `cssVars` 颜色覆盖映射并合入给定的明暗基础 [`crate::components::Theme`] 对（`nsh.style.theme` 主链路接线）。
    pub fn into_theme_pair(
        &self,
        base_light: crate::components::Theme,
        base_dark: crate::components::Theme,
    ) -> (crate::components::Theme, crate::components::Theme) {
        let mut light = base_light;
        let mut dark = base_dark;
        for (name, adaptive) in &self.colors {
            if let Some(token) = crate::components::css::resolve_shadcn_semantic_token(name) {
                let [lr, lg, lb, _] = adaptive.light();
                let [dr, dg, db, _] = adaptive.dark();
                light = light.with_color(token, apex::core::Color::rgb(lr, lg, lb));
                dark = dark.with_color(token, apex::core::Color::rgb(dr, dg, db));
            }
        }
        (light, dark)
    }
}

/// 从 shadcn 主题 JSON 导入。
///
/// # Errors
/// 仅当输入不是合法 JSON、或顶层不是对象时返回 [`ThemeImportError`]。其余一切问题
/// （`cssVars` 缺失、值为不支持的形状、循环引用、无法解析的颜色）都记入
/// [`ImportedTheme::ignored`] 并继续。
pub fn import_shadcn_theme(json: &str) -> Result<ImportedTheme, ThemeImportError> {
    let root =
        Json::parse(json).map_err(|reason| ThemeImportError(format!("not JSON: {reason}")))?;
    let Json::Object(fields) = &root else {
        return Err(ThemeImportError(String::from(
            "theme JSON must be an object",
        )));
    };
    let mut theme = ImportedTheme::default();
    let Some(vars) = fields.get("cssVars") else {
        theme
            .ignored
            .push(String::from("no shadcn `{ \"cssVars\": { ... } }`"));
        return Ok(theme);
    };
    let Json::Object(vars) = vars else {
        theme
            .ignored
            .push(String::from("cssVars: expected an object"));
        return Ok(theme);
    };

    let mut both = BTreeMap::new();
    let mut light = BTreeMap::new();
    let mut dark = BTreeMap::new();
    collect_section(vars, "theme", &mut both, &mut theme.ignored);
    collect_section(vars, "light", &mut light, &mut theme.ignored);
    collect_section(vars, "dark", &mut dark, &mut theme.ignored);

    // 明色 = theme ∪ light；暗色 = theme ∪ light ∪ dark（暗色继承明色，与上游一致）。
    let mut light_vars = both.clone();
    light_vars.extend(light);
    let mut dark_vars = light_vars.clone();
    dark_vars.extend(dark);

    let mut names: BTreeSet<&String> = light_vars.keys().collect();
    names.extend(dark_vars.keys());

    for name in names {
        let light_value = resolve(name, &light_vars, false, &mut theme.ignored);
        let dark_value = resolve(name, &dark_vars, true, &mut theme.ignored);
        match (light_value, dark_value) {
            (Some(light), Some(dark)) => {
                theme
                    .colors
                    .insert(name.clone(), AdaptiveColor { light, dark });
            }
            (Some(value), None) | (None, Some(value)) => {
                // 一侧可取时两侧共用，避免出现半有效 token。
                theme
                    .colors
                    .insert(name.clone(), AdaptiveColor::uniform(value));
            }
            (None, None) => {}
        }
    }

    // 数值 token（`radius` 及 `calc()` 之外的直接数字）。
    for (name, raw) in &light_vars {
        if theme.colors.contains_key(name) {
            continue;
        }
        if let Some(value) = parse_number(raw) {
            theme.numbers.insert(name.clone(), value);
        }
    }
    Ok(theme)
}

fn collect_section(
    vars: &BTreeMap<String, Json>,
    section: &str,
    out: &mut BTreeMap<String, String>,
    ignored: &mut Vec<String>,
) {
    let Some(Json::Object(fields)) = vars.get(section) else {
        if vars.contains_key(section) {
            ignored.push(format!("cssVars.{section}: expected an object"));
        }
        return;
    };
    for (key, value) in fields {
        match value {
            // `null` 表示「不设置」，静默跳过。
            Json::Null => {}
            Json::String(text) => {
                out.insert(key.clone(), text.clone());
            }
            Json::Number(number) => {
                out.insert(key.clone(), number.clone());
            }
            other => ignored.push(format!(
                "cssVars.{section}.{key}: expected a CSS value, got {}",
                other.describe()
            )),
        }
    }
}

/// 把 `var(--name)` 递归展开为颜色字面量。
///
/// 命名自己的变量属于循环；深度上限防止病态嵌套。两者都记入 `ignored` 并返回 `None`
/// 而不是失败。
fn resolve(
    name: &str,
    vars: &BTreeMap<String, String>,
    dark: bool,
    ignored: &mut Vec<String>,
) -> Option<[u8; 4]> {
    let mut seen = BTreeSet::new();
    resolve_inner(name, vars, dark, &mut seen, 0, ignored)
}

fn resolve_inner(
    name: &str,
    vars: &BTreeMap<String, String>,
    dark: bool,
    seen: &mut BTreeSet<String>,
    depth: usize,
    ignored: &mut Vec<String>,
) -> Option<[u8; 4]> {
    const MAX_DEPTH: usize = 16;
    let value = vars.get(name)?;
    let trimmed = value.trim();
    // 字体族与 `calc()` 不是颜色。
    if name.starts_with("font-") || starts_with_ignore_case(trimmed, "calc(") {
        return None;
    }
    if !seen.insert(name.to_owned()) {
        ignored.push(format!("`{name}` names itself"));
        return None;
    }
    if depth >= MAX_DEPTH {
        seen.remove(name);
        return None;
    }
    let resolved = if let Some((reference, fallback)) = var_reference_with_fallback(trimmed) {
        resolve_inner(&reference, vars, dark, seen, depth + 1, ignored)
            .or_else(|| fallback.as_deref().and_then(|fb| parse_color(fb.trim())))
    } else {
        match parse_color(trimmed) {
            Some(color) => Some(color),
            None => {
                ignored.push(format!("`{name}`: cannot read `{value}` as a color"));
                None
            }
        }
    };
    seen.remove(name);
    let _ = dark;
    resolved
}

fn starts_with_ignore_case(text: &str, prefix: &str) -> bool {
    text.len() >= prefix.len() && text[..prefix.len()].eq_ignore_ascii_case(prefix)
}

/// 解析 `var(--name)` 或 `var(--name, fallback)`，同时返回变量名与可选回退值。
fn var_reference_with_fallback(value: &str) -> Option<(String, Option<String>)> {
    let inner = value.strip_prefix("var(")?.strip_suffix(')')?;
    let (raw_name, fallback) = match inner.split_once(',') {
        Some((n, fb)) => (n.trim(), Some(fb.trim().to_owned())),
        None => (inner.trim(), None),
    };
    let name = raw_name.strip_prefix("--").unwrap_or(raw_name);
    (!name.is_empty()).then(|| (name.to_owned(), fallback))
}

/// 解析 `#rgb`、`#rrggbb`、`#rrggbbaa`、`rgb()/rgba()`、`hsl()/hsla()`、`oklch()` 及 shadcn 裸 HSL 三元组。
fn parse_color(value: &str) -> Option<[u8; 4]> {
    let text = value.trim();
    if let Some(hex) = text.strip_prefix('#') {
        return match hex.len() {
            3 => {
                let mut out = [255u8; 4];
                for (index, ch) in hex.chars().enumerate() {
                    let digit = ch.to_digit(16)? as u8;
                    out[index] = digit * 17;
                }
                Some(out)
            }
            6 | 8 => {
                let mut out = [255u8; 4];
                let bytes: Vec<u8> = (0..hex.len() / 2)
                    .map(|index| u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16))
                    .collect::<Result<_, _>>()
                    .ok()?;
                out[..bytes.len()].copy_from_slice(&bytes);
                Some(out)
            }
            _ => None,
        };
    }
    let lower = text.to_ascii_lowercase();
    if let Some(body) = lower
        .strip_prefix("oklch(")
        .and_then(|s| s.strip_suffix(')'))
    {
        return parse_oklch_body(body);
    }
    if let Some(body) = lower
        .strip_prefix("hsla(")
        .or_else(|| lower.strip_prefix("hsl("))
        .and_then(|s| s.strip_suffix(')'))
    {
        return parse_hsl_body(body);
    }
    if let Some(body) = lower
        .strip_prefix("rgba(")
        .or_else(|| lower.strip_prefix("rgb("))
        .and_then(|s| s.strip_suffix(')'))
    {
        let parts: Vec<&str> = body.split(',').map(str::trim).collect();
        if parts.len() != 3 && parts.len() != 4 {
            return None;
        }
        let channel = |part: &str| -> Option<u8> {
            if let Some(percent) = part.strip_suffix('%') {
                let value: f32 = percent.trim().parse().ok()?;
                Some((value * 2.55).round().clamp(0.0, 255.0) as u8)
            } else {
                part.parse::<f32>()
                    .ok()
                    .map(|v| v.round().clamp(0.0, 255.0) as u8)
            }
        };
        return Some([
            channel(parts[0])?,
            channel(parts[1])?,
            channel(parts[2])?,
            match parts.get(3) {
                Some(alpha) => parse_alpha_channel(alpha)?,
                None => 255,
            },
        ]);
    }
    // 兼容 shadcn v3 常见的裸 HSL 空格三元组（如 `222.2 84% 4.9%`）。
    if lower.contains('%') && lower.split_whitespace().count() == 3 {
        return parse_hsl_body(&lower);
    }
    None
}

fn parse_alpha_channel(raw: &str) -> Option<u8> {
    let trimmed = raw.trim();
    let ratio = if let Some(pct) = trimmed.strip_suffix('%') {
        pct.trim().parse::<f32>().ok()? / 100.0
    } else {
        trimmed.parse::<f32>().ok()?
    };
    Some((ratio.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn parse_hsl_body(body: &str) -> Option<[u8; 4]> {
    let (main, alpha_str) = match body.split_once('/') {
        Some((m, a)) => (m.trim(), Some(a.trim())),
        None => (body.trim(), None),
    };
    let tokens: Vec<&str> = if main.contains(',') {
        main.split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect()
    } else {
        main.split_whitespace().collect()
    };
    if tokens.len() < 3 {
        return None;
    }
    let h_deg: f32 = tokens[0].trim_end_matches("deg").trim().parse().ok()?;
    let s: f32 = tokens[1].strip_suffix('%')?.trim().parse::<f32>().ok()? / 100.0;
    let l: f32 = tokens[2].strip_suffix('%')?.trim().parse::<f32>().ok()? / 100.0;
    let a = match alpha_str.or_else(|| tokens.get(3).copied()) {
        Some(raw) => parse_alpha_channel(raw)?,
        None => 255,
    };
    let h = h_deg.rem_euclid(360.0);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s.clamp(0.0, 1.0);
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l.clamp(0.0, 1.0) - c * 0.5;
    let (r1, g1, b1) = match h as u32 {
        0..=59 => (c, x, 0.0),
        60..=119 => (x, c, 0.0),
        120..=179 => (0.0, c, x),
        180..=239 => (0.0, x, c),
        240..=299 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    Some([
        ((r1 + m).clamp(0.0, 1.0) * 255.0).round() as u8,
        ((g1 + m).clamp(0.0, 1.0) * 255.0).round() as u8,
        ((b1 + m).clamp(0.0, 1.0) * 255.0).round() as u8,
        a,
    ])
}

/// 精确将 CSS Color 4 `oklch(L C H / alpha)` 换算为 sRGB RGBA8。
fn parse_oklch_body(body: &str) -> Option<[u8; 4]> {
    let (main, alpha_str) = match body.split_once('/') {
        Some((m, a)) => (m.trim(), Some(a.trim())),
        None => (body.trim(), None),
    };
    let tokens: Vec<&str> = main.split_whitespace().collect();
    if tokens.len() < 3 {
        return None;
    }
    let l = if let Some(pct) = tokens[0].strip_suffix('%') {
        pct.trim().parse::<f32>().ok()? / 100.0
    } else {
        tokens[0].parse::<f32>().ok()?
    };
    let c: f32 = tokens[1].parse().ok()?;
    let h_deg: f32 = tokens[2].trim_end_matches("deg").trim().parse().ok()?;
    let alpha = match alpha_str {
        Some(raw) => parse_alpha_channel(raw)?,
        None => 255,
    };
    let h_rad = h_deg.to_radians();
    let a = c * h_rad.cos();
    let b = c * h_rad.sin();
    // OKLab -> LMS -> Linear sRGB（Björn Ottosson 官方矩阵）。
    let l_ = l + 0.396_337_78 * a + 0.215_803_76 * b;
    let m_ = l - 0.105_561_35 * a - 0.063_854_17 * b;
    let s_ = l - 0.089_484_18 * a - 1.291_485_5 * b;
    let l3 = l_ * l_ * l_;
    let m3 = m_ * m_ * m_;
    let s3 = s_ * s_ * s_;
    let lr = 4.076_741_7 * l3 - 3.307_711_6 * m3 + 0.230_969_94 * s3;
    let lg = -1.268_438 * l3 + 2.609_757_4 * m3 - 0.341_319_38 * s3;
    let lb = -0.004_196_086_3 * l3 - 0.703_418_6 * m3 + 1.707_614_7 * s3;
    let encode = |v: f32| -> u8 {
        let clamped = v.clamp(0.0, 1.0);
        let srgb = if clamped <= 0.003_130_8 {
            12.92 * clamped
        } else {
            1.055 * clamped.powf(1.0 / 2.4) - 0.055
        };
        (srgb.clamp(0.0, 1.0) * 255.0).round() as u8
    };
    Some([encode(lr), encode(lg), encode(lb), alpha])
}

/// 解析一个数值 token，接受可选单位后缀（`rem`/`px`）。
fn parse_number(value: &str) -> Option<f32> {
    let text = value.trim();
    let trimmed = text
        .strip_suffix("rem")
        .or_else(|| text.strip_suffix("px"))
        .unwrap_or(text);
    let parsed: f32 = trimmed.trim().parse().ok()?;
    parsed.is_finite().then_some(parsed)
}

/// 只覆盖本模块所需语法的最小 JSON 解析器。
///
/// 不引入 `serde_json` 是为了让主题导入不增加供应链面；错误信息足以定位问题。
#[derive(Debug, Clone, PartialEq)]
enum Json {
    Null,
    Number(String),
    String(String),
    Array,
    Object(BTreeMap<String, Json>),
}

impl Json {
    fn describe(&self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::Number(_) => "number",
            Self::String(_) => "string",
            Self::Array => "array",
            Self::Object(_) => "object",
        }
    }

    fn parse(input: &str) -> Result<Self, String> {
        let mut parser = Parser {
            bytes: input.as_bytes(),
            cursor: 0,
        };
        let value = parser.value(0)?;
        parser.skip_whitespace();
        if parser.cursor != parser.bytes.len() {
            return Err(format!("trailing data at byte {}", parser.cursor));
        }
        Ok(value)
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    cursor: usize,
}

impl Parser<'_> {
    const MAX_DEPTH: usize = 64;

    fn skip_whitespace(&mut self) {
        while self
            .bytes
            .get(self.cursor)
            .is_some_and(|byte| byte.is_ascii_whitespace())
        {
            self.cursor += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.cursor).copied()
    }

    fn value(&mut self, depth: usize) -> Result<Json, String> {
        if depth >= Self::MAX_DEPTH {
            return Err(String::from("nesting too deep"));
        }
        self.skip_whitespace();
        match self.peek() {
            Some(b'{') => self.object(depth),
            Some(b'[') => {
                self.array(depth)?;
                Ok(Json::Array)
            }
            Some(b'"') => Ok(Json::String(self.string()?)),
            Some(b't') => self.literal("true", Json::Number(String::from("1"))),
            Some(b'f') => self.literal("false", Json::Number(String::from("0"))),
            Some(b'n') => self.literal("null", Json::Null),
            Some(byte) if byte == b'-' || byte.is_ascii_digit() => self.number(),
            Some(byte) => Err(format!("unexpected byte `{}`", byte as char)),
            None => Err(String::from("unexpected end of input")),
        }
    }

    fn literal(&mut self, text: &str, value: Json) -> Result<Json, String> {
        if self.bytes[self.cursor..].starts_with(text.as_bytes()) {
            self.cursor += text.len();
            Ok(value)
        } else {
            Err(format!("expected `{text}` at byte {}", self.cursor))
        }
    }

    fn number(&mut self) -> Result<Json, String> {
        let start = self.cursor;
        if self.peek() == Some(b'-') {
            self.cursor += 1;
        }
        while self.peek().is_some_and(|byte| {
            byte.is_ascii_digit() || matches!(byte, b'.' | b'e' | b'E' | b'+' | b'-')
        }) {
            self.cursor += 1;
        }
        let text = std::str::from_utf8(&self.bytes[start..self.cursor])
            .map_err(|_| String::from("invalid number encoding"))?;
        text.parse::<f64>()
            .map_err(|_| format!("invalid number `{text}`"))?;
        Ok(Json::Number(text.to_owned()))
    }

    fn string(&mut self) -> Result<String, String> {
        self.cursor += 1; // 跳过开引号
        let mut out = String::new();
        loop {
            match self.peek() {
                None => return Err(String::from("unterminated string")),
                Some(b'"') => {
                    self.cursor += 1;
                    return Ok(out);
                }
                Some(b'\\') => {
                    self.cursor += 1;
                    let escaped = self.peek().ok_or("unterminated escape")?;
                    self.cursor += 1;
                    out.push(match escaped {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'/' => '/',
                        b'n' => '\n',
                        b't' => '\t',
                        b'r' => '\r',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'u' => {
                            let hex = self
                                .bytes
                                .get(self.cursor..self.cursor + 4)
                                .ok_or("truncated \\u escape")?;
                            let code = u32::from_str_radix(
                                std::str::from_utf8(hex).map_err(|_| "invalid \\u escape")?,
                                16,
                            )
                            .map_err(|_| "invalid \\u escape")?;
                            self.cursor += 4;
                            char::from_u32(code).unwrap_or('\u{fffd}')
                        }
                        other => return Err(format!("unsupported escape `\\{}`", other as char)),
                    });
                }
                Some(byte) => {
                    // 多字节 UTF-8 直接按字节复制，由 `String::from_utf8` 校验。
                    let start = self.cursor;
                    while self
                        .peek()
                        .is_some_and(|byte| byte != b'"' && byte != b'\\')
                    {
                        self.cursor += 1;
                    }
                    let chunk = std::str::from_utf8(&self.bytes[start..self.cursor])
                        .map_err(|_| String::from("invalid UTF-8 in string"))?;
                    out.push_str(chunk);
                    let _ = byte;
                }
            }
        }
    }

    fn array(&mut self, depth: usize) -> Result<(), String> {
        self.cursor += 1; // `[`
        self.skip_whitespace();
        if self.peek() == Some(b']') {
            self.cursor += 1;
            return Ok(());
        }
        loop {
            let _ = self.value(depth + 1)?;
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => {
                    self.cursor += 1;
                }
                Some(b']') => {
                    self.cursor += 1;
                    return Ok(());
                }
                _ => return Err(format!("expected `,` or `]` at byte {}", self.cursor)),
            }
        }
    }

    fn object(&mut self, depth: usize) -> Result<Json, String> {
        self.cursor += 1; // `{`
        let mut fields = BTreeMap::new();
        self.skip_whitespace();
        if self.peek() == Some(b'}') {
            self.cursor += 1;
            return Ok(Json::Object(fields));
        }
        loop {
            self.skip_whitespace();
            if self.peek() != Some(b'"') {
                return Err(format!("expected a key at byte {}", self.cursor));
            }
            let key = self.string()?;
            self.skip_whitespace();
            if self.peek() != Some(b':') {
                return Err(format!("expected `:` at byte {}", self.cursor));
            }
            self.cursor += 1;
            let value = self.value(depth + 1)?;
            fields.insert(key, value);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => {
                    self.cursor += 1;
                }
                Some(b'}') => {
                    self.cursor += 1;
                    return Ok(Json::Object(fields));
                }
                _ => return Err(format!("expected `,` or `}}` at byte {}", self.cursor)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_shadcn_css_vars_with_adaptive_light_and_dark() {
        let json = r##"{
            "cssVars": {
                "theme": { "radius": "0.75rem", "background": "#ffffff" },
                "light": { "primary": "unknown-color-fn(1 2 3)", "accent": "oklch(0.5 0.2 250)" },
                "dark": { "background": "#000000", "primary": "#3b82f6" }
            }
        }"##;
        let theme = import_shadcn_theme(json).unwrap_or_else(|_| unreachable!());
        // `radius` 走数值通道。
        assert_eq!(theme.number("radius"), Some(0.75));
        // `background` 明暗不同。
        let background = theme.color("background").unwrap_or_else(|| unreachable!());
        assert_eq!(background.light(), [255, 255, 255, 255]);
        assert_eq!(background.dark(), [0, 0, 0, 255]);
        // `accent` 的 `oklch()` 现已真实解析为 sRGB。
        assert!(theme.color("accent").is_some());
        // `primary` 在 light 段不可解析但 dark 段是十六进制：取可解析的一侧给两侧共用。
        let primary = theme.color("primary").unwrap_or_else(|| unreachable!());
        assert_eq!(primary.light(), [0x3b, 0x82, 0xf6, 255]);
        assert_eq!(primary.dark(), [0x3b, 0x82, 0xf6, 255]);
        // 不可解析的自定义函数被记录而不是让整份主题失败。
        assert!(
            theme
                .ignored()
                .iter()
                .any(|line| line.contains("unknown-color-fn")),
            "ignored: {:?}",
            theme.ignored()
        );
    }

    #[test]
    fn var_references_resolve_and_cycles_are_recorded() {
        let json = r##"{
            "cssVars": {
                "theme": {
                    "ring": "var(--primary)",
                    "primary": "#10b981",
                    "self": "var(--self)"
                }
            }
        }"##;
        let theme = import_shadcn_theme(json).unwrap_or_else(|_| unreachable!());
        let ring = theme.color("ring").unwrap_or_else(|| unreachable!());
        assert_eq!(ring.light(), [0x10, 0xb9, 0x81, 255]);
        // 自引用被记录为循环。
        assert!(
            theme
                .ignored()
                .iter()
                .any(|line| line.contains("names itself")),
            "ignored: {:?}",
            theme.ignored()
        );
        assert!(theme.color("self").is_none());
    }

    #[test]
    fn non_json_is_the_only_hard_error() {
        assert!(import_shadcn_theme("not json at all").is_err());
        // 顶层不是对象也失败。
        assert!(import_shadcn_theme("[1, 2, 3]").is_err());

        // 缺少 cssVars 只记录。
        let theme = import_shadcn_theme("{}").unwrap_or_else(|_| unreachable!());
        assert!(theme.colors().is_empty());
        assert_eq!(theme.ignored().len(), 1);

        // cssVars 是数组只记录。
        let theme = import_shadcn_theme(r#"{"cssVars": [1,2]}"#).unwrap_or_else(|_| unreachable!());
        assert!(theme.ignored()[0].contains("expected an object"));
    }

    #[test]
    fn unsupported_value_shapes_are_skipped_with_reasons() {
        let json = r##"{
            "cssVars": {
                "theme": {
                    "kept": "#abcdef",
                    "nulled": null,
                    "nested": { "a": 1 },
                    "listed": [1, 2]
                }
            }
        }"##;
        let theme = import_shadcn_theme(json).unwrap_or_else(|_| unreachable!());
        assert!(theme.color("kept").is_some());
        // `null` 静默跳过：表示「不设置」。
        assert!(theme.color("nulled").is_none());
        assert!(!theme.ignored().iter().any(|line| line.contains("nulled")));
        // 对象与数组被记录。
        assert!(theme.ignored().iter().any(|line| line.contains("nested")));
        assert!(theme.ignored().iter().any(|line| line.contains("listed")));
        assert!(!theme.is_complete());
    }

    #[test]
    fn color_parsers_cover_hex_rgb_and_percentages() {
        assert_eq!(parse_color("#abc"), Some([0xaa, 0xbb, 0xcc, 255]));
        assert_eq!(parse_color("#aabbcc"), Some([0xaa, 0xbb, 0xcc, 255]));
        assert_eq!(parse_color("#aabbcc80"), Some([0xaa, 0xbb, 0xcc, 0x80]));
        assert_eq!(parse_color("rgb(1, 2, 3)"), Some([1, 2, 3, 255]));
        assert_eq!(parse_color("rgba(1, 2, 3, 0.5)"), Some([1, 2, 3, 128]));
        assert_eq!(parse_color("rgb(100%, 0%, 0%)"), Some([255, 0, 0, 255]));
        assert!(parse_color("oklch(0.5 0.2 250)").is_some());
        assert!(parse_color("hsl(210 100% 50%)").is_some());
        assert_eq!(parse_color("unknown-fn(1 2 3)"), None);
        assert_eq!(parse_color("#gggggg"), None);
    }

    #[test]
    fn font_and_calc_tokens_are_not_colors() {
        let json = r##"{
            "cssVars": {
                "theme": {
                    "font-sans": "Inter, sans-serif",
                    "spacing": "calc(0.25rem * 4)",
                    "radius": "0.5rem"
                }
            }
        }"##;
        let theme = import_shadcn_theme(json).unwrap_or_else(|_| unreachable!());
        assert!(theme.color("font-sans").is_none());
        assert!(theme.color("spacing").is_none());
        assert_eq!(theme.number("radius"), Some(0.5));
    }

    #[test]
    fn json_parser_handles_escapes_and_nested_objects() {
        let json = r#"{"a": {"b": [1, "x\ny", true, false, null]}}"#;
        let value = Json::parse(json).unwrap_or_else(|_| unreachable!());
        let Json::Object(root) = value else {
            unreachable!()
        };
        let Json::Object(nested) = &root["a"] else {
            unreachable!()
        };
        assert!(matches!(nested["b"], Json::Array));
        assert!(Json::parse("{").is_err());
        assert!(Json::parse("{\"a\": }").is_err());
        assert!(Json::parse("\"unterminated").is_err());
    }
}
