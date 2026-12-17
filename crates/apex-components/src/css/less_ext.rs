//! Less 4.9.1 高级预处理与函数库：`@import` 展开（含循环检测与 `once` 去重）、
//! 参数化 Mixin 与默认参数、Guard 条件守卫（`when (...)`）、`:extend()` 选择器继承、
//! 以及 HSL 颜色与数学函数求值。

use std::collections::{BTreeMap, BTreeSet};

use super::less::LessError;

/// Less 预处理阶段的最大递归/导入深度，防止恶意输入导致无限展开。
const MAX_IMPORT_DEPTH: usize = 32;
/// 单个 Mixin 展开调用的最大深度。
const MAX_MIXIN_DEPTH: usize = 32;
/// Guard 表达式嵌套求值的最大深度。
const MAX_GUARD_DEPTH: usize = 32;

/// 预处理后的源码状态，同时携带 `:extend()` 选择器映射供最终 CSS 阶段改写。
pub(super) struct PreprocessedLess {
    pub(super) source: String,
    pub(super) extends: Vec<(String, String)>,
}

#[derive(Clone)]
struct MixinDef {
    name: String,
    params: Vec<(String, Option<String>)>,
    guard: Option<String>,
    body: String,
}

/// 执行 `@import` -> Mixin/Guard -> `:extend()` 预处理，输出标准 Less 源码交给主编译器。
pub(super) fn preprocess(
    file: &str,
    source: &str,
    imports: &BTreeMap<String, String>,
    modify_vars: &BTreeMap<String, String>,
) -> Result<PreprocessedLess, LessError> {
    let mut visited_once = BTreeSet::new();
    let mut import_stack = vec![file.to_owned()];
    let expanded_imports = expand_imports(
        file,
        source,
        imports,
        &mut visited_once,
        &mut import_stack,
        0,
    )?;
    // 先展开 Less 4.9 高阶特性：Maps 查表、Detached Ruleset、命名空间与可变参数 Mixin。
    let expanded_imports = expand_less_advanced(&expanded_imports);

    // 收集顶层变量供 Guard 守卫评估使用，modifyVars 覆盖同名顶层变量。
    let mut top_vars = collect_top_vars(&expanded_imports);
    for (k, v) in modify_vars {
        top_vars.insert(k.clone(), v.clone());
    }

    // 提取所有参数化 Mixin（含可选 `when (...)` Guard），并从源码中移除定义体（Less 参数化 Mixin 不输出为 CSS 规则）。
    let (mixins, without_mixins) = extract_mixins(file, &expanded_imports)?;

    // 递归展开规则中的 Mixin 调用。
    let expanded_mixins = expand_mixin_calls(file, &without_mixins, &mixins, &top_vars, 0)?;

    // 提取并清洗 `:extend(.target)` / `&:extend(.target);` 声明，返回待改写映射。
    let (clean_source, extends) = extract_extends(&expanded_mixins);

    Ok(PreprocessedLess {
        source: clean_source,
        extends,
    })
}

/// 在最终生成的 CSS 中应用 `:extend()` 映射：将扩展者选择器追加到目标选择器之后。
pub(super) fn apply_extends(css: &str, extends: &[(String, String)]) -> String {
    if extends.is_empty() {
        return css.to_owned();
    }
    let mut out = String::with_capacity(css.len() + 64);
    for line in css.split_inclusive('\n') {
        if let Some(brace_pos) = line.find(" {") {
            let sel_part = line[..brace_pos].trim();
            let rest = &line[brace_pos..];
            let mut selectors: Vec<String> = sel_part
                .split(',')
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .collect();
            let snapshot = selectors.clone();
            for existing in &snapshot {
                for (extender, target) in extends {
                    if existing == target && !selectors.contains(extender) {
                        selectors.push(extender.clone());
                    }
                }
            }
            out.push_str(&selectors.join(", "));
            out.push_str(rest);
        } else {
            out.push_str(line);
        }
    }
    out
}

fn expand_imports(
    file: &str,
    source: &str,
    imports: &BTreeMap<String, String>,
    visited_once: &mut BTreeSet<String>,
    stack: &mut Vec<String>,
    depth: usize,
) -> Result<String, LessError> {
    if depth >= MAX_IMPORT_DEPTH {
        return Err(LessError::Syntax {
            file: file.to_owned(),
            line: 1,
            column: 1,
            message: "maximum @import recursion depth exceeded".into(),
        });
    }
    let mut out = String::with_capacity(source.len());
    for (line_idx, line) in source.lines().enumerate() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("@import")
            && rest
                .chars()
                .next()
                .is_some_and(|c| c.is_whitespace() || c == '(')
            && trimmed.ends_with(';')
        {
            let body = rest.trim().trim_end_matches(';').trim();
            let (once, path_raw) = if let Some(after_paren) = body.strip_prefix('(') {
                if let Some((opts, tail)) = after_paren.split_once(')') {
                    let is_once = opts
                        .split(',')
                        .any(|o| o.trim().eq_ignore_ascii_case("once"));
                    (is_once || !opts.contains("multiple"), tail.trim())
                } else {
                    (true, body)
                }
            } else {
                // Less 默认行为为 `(once)`。
                (true, body)
            };
            let path = path_raw.trim_matches('"').trim_matches('\'').to_owned();
            if stack.contains(&path) {
                return Err(LessError::Syntax {
                    file: file.to_owned(),
                    line: line_idx + 1,
                    column: 1,
                    message: format!("circular @import `{path}`"),
                });
            }
            if once && !visited_once.insert(path.clone()) {
                continue;
            }
            let Some(imported) = imports.get(&path) else {
                return Err(LessError::Syntax {
                    file: file.to_owned(),
                    line: line_idx + 1,
                    column: 1,
                    message: format!("unresolved @import `{path}`"),
                });
            };
            stack.push(path.clone());
            let expanded =
                expand_imports(&path, imported, imports, visited_once, stack, depth + 1)?;
            stack.pop();
            out.push_str(&expanded);
            out.push('\n');
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    Ok(out)
}

fn collect_top_vars(source: &str) -> BTreeMap<String, String> {
    let mut vars = BTreeMap::new();
    let mut brace_depth = 0usize;
    for line in source.lines() {
        let trimmed = line.trim();
        if brace_depth == 0
            && let Some(rest) = trimmed.strip_prefix('@')
            && let Some((name, val)) = rest.split_once(':')
            && let Some(val) = val.trim().strip_suffix(';')
        {
            let key = name.trim();
            if !key.is_empty()
                && key
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                vars.insert(key.to_owned(), val.trim().to_owned());
            }
        }
        for ch in trimmed.chars() {
            if ch == '{' {
                brace_depth += 1;
            } else if ch == '}' {
                brace_depth = brace_depth.saturating_sub(1);
            }
        }
    }
    vars
}

fn extract_mixins(file: &str, source: &str) -> Result<(Vec<MixinDef>, String), LessError> {
    let mut mixins = Vec::new();
    let mut out = String::with_capacity(source.len());
    let bytes = source.as_bytes();
    let mut i = 0usize;
    let mut brace_depth = 0usize;

    while i < bytes.len() {
        if brace_depth == 0
            && (bytes[i] == b'.' || bytes[i] == b'#')
            && let Some((def, end_idx)) = try_parse_mixin_def(source, i)?
        {
            mixins.push(def);
            i = end_idx;
            continue;
        }
        let ch = source[i..].chars().next().unwrap_or('\0');
        if ch == '{' {
            brace_depth += 1;
        } else if ch == '}' {
            brace_depth = brace_depth.saturating_sub(1);
        }
        out.push(ch);
        i += ch.len_utf8();
    }
    let _ = file;
    Ok((mixins, out))
}

/// 尝试在 `start` 处解析形如 `.name(@a, @b: 8px) when (@a > 0) { ... }` 的参数化 Mixin 定义。
fn try_parse_mixin_def(source: &str, start: usize) -> Result<Option<(MixinDef, usize)>, LessError> {
    let rest = &source[start..];
    let bytes = rest.as_bytes();
    let mut i = 1usize;
    while i < bytes.len()
        && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-' || bytes[i] == b'_')
    {
        i += 1;
    }
    if i <= 1 {
        return Ok(None);
    }
    let name = rest[..i].to_owned();
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    if i >= bytes.len() || bytes[i] != b'(' {
        return Ok(None);
    }
    // 扫描参数列表 `(...)`。
    let param_start = i + 1;
    let Some(param_end) = find_matching(rest, i, b'(', b')') else {
        return Ok(None);
    };
    let raw_params = rest[param_start..param_end].trim();
    i = param_end + 1;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    // 检查可选的 `when (...)` Guard 守卫。
    let mut guard = None;
    if rest[i..].starts_with("when")
        && rest[i + 4..]
            .chars()
            .next()
            .is_some_and(|c| c.is_whitespace() || c == '(')
    {
        i += 4;
        let guard_start = i;
        while i < bytes.len() && bytes[i] != b'{' && bytes[i] != b';' {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'{' {
            return Ok(None);
        }
        guard = Some(rest[guard_start..i].trim().to_owned());
    }
    if i >= bytes.len() || bytes[i] != b'{' {
        return Ok(None);
    }
    let body_start = i + 1;
    let Some(body_end) = find_matching(rest, i, b'{', b'}') else {
        return Ok(None);
    };
    let body = rest[body_start..body_end].trim().to_owned();
    let mut params = Vec::new();
    if !raw_params.is_empty() {
        let sep = if raw_params.contains(';') { ';' } else { ',' };
        for item in split_args(raw_params, sep) {
            let trimmed = item.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some((pname, default_val)) = trimmed.split_once(':') {
                params.push((
                    pname.trim().trim_start_matches('@').to_owned(),
                    Some(default_val.trim().to_owned()),
                ));
            } else {
                params.push((trimmed.trim_start_matches('@').to_owned(), None));
            }
        }
    }
    Ok(Some((
        MixinDef {
            name,
            params,
            guard,
            body,
        },
        start + body_end + 1,
    )))
}

fn expand_mixin_calls(
    file: &str,
    source: &str,
    mixins: &[MixinDef],
    top_vars: &BTreeMap<String, String>,
    depth: usize,
) -> Result<String, LessError> {
    if mixins.is_empty() {
        return Ok(source.to_owned());
    }
    if depth >= MAX_MIXIN_DEPTH {
        return Err(LessError::Syntax {
            file: file.to_owned(),
            line: 1,
            column: 1,
            message: "maximum mixin recursion depth exceeded".into(),
        });
    }
    let mut out = String::with_capacity(source.len());
    let mut changed = false;
    for line in source.lines() {
        let trimmed = line.trim();
        if let Some((call_name, raw_args)) = parse_mixin_call(trimmed) {
            let mut matched_body = String::new();
            let mut found_any_def = false;
            for def in mixins.iter().filter(|m| m.name == call_name) {
                found_any_def = true;
                if let Some(bindings) = bind_mixin_args(def, raw_args, top_vars) {
                    if let Some(guard_expr) = &def.guard
                        && !eval_guard(guard_expr, &bindings, top_vars)
                    {
                        continue;
                    }
                    let expanded = substitute_mixin_params(&def.body, &bindings);
                    matched_body.push_str(&expanded);
                    matched_body.push('\n');
                }
            }
            if found_any_def {
                out.push_str(&matched_body);
                changed = true;
                continue;
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    if changed {
        expand_mixin_calls(file, &out, mixins, top_vars, depth + 1)
    } else {
        Ok(out)
    }
}

fn parse_mixin_call(line: &str) -> Option<(&str, &str)> {
    let trimmed = line.strip_suffix(';')?.trim();
    if !(trimmed.starts_with('.') || trimmed.starts_with('#')) {
        return None;
    }
    let open = trimmed.find('(')?;
    let close = trimmed.rfind(')')?;
    if close + 1 != trimmed.len() {
        return None;
    }
    let name = trimmed[..open].trim();
    if name.len() <= 1
        || !name[1..]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return None;
    }
    Some((name, trimmed[open + 1..close].trim()))
}

fn bind_mixin_args(
    def: &MixinDef,
    raw_args: &str,
    top_vars: &BTreeMap<String, String>,
) -> Option<BTreeMap<String, String>> {
    let sep = if raw_args.contains(';') { ';' } else { ',' };
    let args: Vec<String> = if raw_args.is_empty() {
        Vec::new()
    } else {
        split_args(raw_args, sep)
    };
    if args.len() > def.params.len() {
        return None;
    }
    let mut bindings = BTreeMap::new();
    for (idx, (pname, default_val)) in def.params.iter().enumerate() {
        let value = if let Some(arg) = args.get(idx) {
            resolve_simple_var(arg.trim(), top_vars)
        } else if let Some(def_v) = default_val {
            resolve_simple_var(def_v, top_vars)
        } else {
            return None;
        };
        bindings.insert(pname.clone(), value);
    }
    Some(bindings)
}

fn resolve_simple_var(raw: &str, vars: &BTreeMap<String, String>) -> String {
    if let Some(name) = raw.strip_prefix('@')
        && let Some(val) = vars.get(name.trim())
    {
        return val.clone();
    }
    raw.to_owned()
}

fn substitute_mixin_params(body: &str, bindings: &BTreeMap<String, String>) -> String {
    let mut result = body.to_owned();
    // 按参数名降序替换，避免 `@pad` 误伤 `@padding`。
    let mut ordered: Vec<(&String, &String)> = bindings.iter().collect();
    ordered.sort_by_key(|b| std::cmp::Reverse(b.0.len()));
    for (name, value) in ordered {
        let interp = format!("@{{{name}}}");
        result = result.replace(&interp, value);
        let direct = format!("@{name}");
        result = replace_var_token(&result, &direct, value);
    }
    result
}

fn replace_var_token(text: &str, needle: &str, replacement: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(pos) = rest.find(needle) {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + needle.len()..];
        let boundary = after
            .bytes()
            .next()
            .is_none_or(|b| !(b.is_ascii_alphanumeric() || b == b'-' || b == b'_'));
        if boundary {
            out.push_str(replacement);
        } else {
            out.push_str(needle);
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

/// 评估 Less Guard 表达式（支持 `,` 逻辑或、`and` 逻辑与、`not (...)` 取反、以及 `>`, `>=`, `<`, `<=`, `=` 比较）。
fn eval_guard(
    expr: &str,
    bindings: &BTreeMap<String, String>,
    top_vars: &BTreeMap<String, String>,
) -> bool {
    eval_guard_inner(expr, bindings, top_vars, 0)
}

fn eval_guard_inner(
    expr: &str,
    bindings: &BTreeMap<String, String>,
    top_vars: &BTreeMap<String, String>,
    depth: usize,
) -> bool {
    // 逗号表示逻辑 OR：任一分支成立即通过。
    if depth < MAX_GUARD_DEPTH {
        let branches = split_args(expr, ',');
        if branches.len() > 1 {
            return branches
                .iter()
                .any(|branch| eval_guard_inner(branch, bindings, top_vars, depth + 1));
        }
    }
    eval_guard_term(expr, bindings, top_vars, depth)
}

/// 求值单个 Guard 项：先剥离外层括号，再识别 `not` 前缀与顶层 `and` 连接。
fn eval_guard_term(
    expr: &str,
    bindings: &BTreeMap<String, String>,
    top_vars: &BTreeMap<String, String>,
    depth: usize,
) -> bool {
    let inner = strip_outer_parens(expr);
    if depth >= MAX_GUARD_DEPTH {
        return false;
    }
    // `not (...)`：仅在 `not` 后面紧跟空白或 `(` 时按取反处理，避免误伤名为 `nothing` 的标识符。
    if let Some(rest) = inner.strip_prefix("not")
        && rest
            .chars()
            .next()
            .is_some_and(|c| c.is_whitespace() || c == '(')
    {
        return !eval_guard_term(rest, bindings, top_vars, depth + 1);
    }
    // 顶层 `and` 链：全部成立才通过。
    let parts = split_keyword(inner, "and");
    if parts.len() > 1 {
        return parts
            .iter()
            .all(|part| eval_guard_term(part, bindings, top_vars, depth + 1));
    }
    // 括号内再次出现逗号（如 `(a, b)`）时按 OR 处理。
    let or_parts = split_args(inner, ',');
    if or_parts.len() > 1 {
        return or_parts
            .iter()
            .any(|part| eval_guard_inner(part, bindings, top_vars, depth + 1));
    }
    eval_guard_atom(inner, bindings, top_vars)
}

fn eval_guard_atom(
    expr: &str,
    bindings: &BTreeMap<String, String>,
    top_vars: &BTreeMap<String, String>,
) -> bool {
    let lookup = |token: &str| -> String {
        let t = token.trim();
        if let Some(name) = t.strip_prefix('@') {
            bindings
                .get(name)
                .or_else(|| top_vars.get(name))
                .cloned()
                .unwrap_or_else(|| t.to_owned())
        } else {
            t.to_owned()
        }
    };
    for (op, cmp) in [(">=", 0u8), ("<=", 1u8), (">", 2u8), ("<", 3u8), ("=", 4u8)] {
        if let Some((l_raw, r_raw)) = expr.split_once(op) {
            let l = lookup(l_raw);
            let r = lookup(r_raw);
            if let (Some(ln), Some(rn)) = (extract_numeric(&l), extract_numeric(&r)) {
                return match cmp {
                    0 => ln >= rn,
                    1 => ln <= rn,
                    2 => ln > rn,
                    3 => ln < rn,
                    _ => (ln - rn).abs() < 1e-9,
                };
            }
            return cmp == 4 && l.trim() == r.trim();
        }
    }
    lookup(expr).eq_ignore_ascii_case("true")
}

fn extract_numeric(raw: &str) -> Option<f64> {
    let s = raw.trim();
    let end = s
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+'))
        .unwrap_or(s.len());
    if end == 0 {
        return None;
    }
    s[..end].parse::<f64>().ok().filter(|v| v.is_finite())
}

fn extract_extends(source: &str) -> (String, Vec<(String, String)>) {
    let mut out = String::with_capacity(source.len());
    let mut extends = Vec::new();
    let mut selector_stack: Vec<String> = Vec::new();

    for line in source.lines() {
        let trimmed = line.trim();
        // 规则内 `&:extend(.target);` 语法。
        if let Some(rest) = trimmed.strip_prefix("&:extend(")
            && let Some(end) = rest.find(')')
            && let Some(current_sel) = selector_stack.last()
        {
            let target = rest[..end]
                .trim()
                .strip_suffix("all")
                .map_or(rest[..end].trim(), str::trim);
            extends.push((current_sel.clone(), target.to_owned()));
            continue;
        }
        // 选择器行内 `.child:extend(.base) {` 语法。
        if let Some(ext_pos) = trimmed.find(":extend(")
            && let Some(close_rel) = trimmed[ext_pos + 8..].find(')')
            && trimmed.ends_with('{')
        {
            let owner = trimmed[..ext_pos].trim().to_owned();
            let target_raw = trimmed[ext_pos + 8..ext_pos + 8 + close_rel].trim();
            let target = target_raw
                .strip_suffix("all")
                .map_or(target_raw, str::trim)
                .to_owned();
            extends.push((owner.clone(), target));
            selector_stack.push(owner.clone());
            out.push_str(&owner);
            out.push_str(" {\n");
            continue;
        }
        if trimmed.ends_with('{') {
            let sel = trimmed.trim_end_matches('{').trim().to_owned();
            selector_stack.push(sel);
        } else if trimmed == "}" {
            selector_stack.pop();
        }
        out.push_str(line);
        out.push('\n');
    }
    (out, extends)
}

/// 将 RGB (`0..=255`) 转换为 HSL (`h: 0..360`, `s: 0..1`, `l: 0..1`)。
pub(super) fn rgb_to_hsl(rgb: [f64; 3]) -> [f64; 3] {
    let r = (rgb[0] / 255.0).clamp(0.0, 1.0);
    let g = (rgb[1] / 255.0).clamp(0.0, 1.0);
    let b = (rgb[2] / 255.0).clamp(0.0, 1.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if (max - min).abs() < 1e-12 {
        return [0.0, 0.0, l];
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if (max - r).abs() < 1e-12 {
        ((g - b) / d + if g < b { 6.0 } else { 0.0 }) * 60.0
    } else if (max - g).abs() < 1e-12 {
        ((b - r) / d + 2.0) * 60.0
    } else {
        ((r - g) / d + 4.0) * 60.0
    };
    [h.rem_euclid(360.0), s.clamp(0.0, 1.0), l.clamp(0.0, 1.0)]
}

/// 将 HSL (`h: degrees`, `s: 0..1`, `l: 0..1`) 转换为 RGB (`0..=255`)。
pub(super) fn hsl_to_rgb(h: f64, s: f64, l: f64) -> [f64; 3] {
    let h = h.rem_euclid(360.0) / 360.0;
    let s = s.clamp(0.0, 1.0);
    let l = l.clamp(0.0, 1.0);
    if s <= 1e-12 {
        let v = l * 255.0;
        return [v, v, v];
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let hue2rgb = |mut t: f64| -> f64 {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    [
        hue2rgb(h + 1.0 / 3.0) * 255.0,
        hue2rgb(h) * 255.0,
        hue2rgb(h - 1.0 / 3.0) * 255.0,
    ]
}

/// 按 W3C WCAG / Less 规范计算相对亮度 `luma(c)`（`0.0..=1.0`）。
pub(super) fn color_luma(rgb: [f64; 3]) -> f64 {
    let linearize = |c: f64| {
        let s = (c / 255.0).clamp(0.0, 1.0);
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linearize(rgb[0]) + 0.7152 * linearize(rgb[1]) + 0.0722 * linearize(rgb[2])
}

fn find_matching(text: &str, open_idx: usize, open: u8, close: u8) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut quote: Option<u8> = None;
    for (idx, &b) in bytes.iter().enumerate().skip(open_idx) {
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
            continue;
        }
        if b == b'"' || b == b'\'' {
            quote = Some(b);
        } else if b == open {
            depth += 1;
        } else if b == close {
            depth -= 1;
            if depth == 0 {
                return Some(idx);
            }
        }
    }
    None
}

fn split_args(raw: &str, delim: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    for ch in raw.chars() {
        if let Some(q) = quote {
            cur.push(ch);
            if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => {
                quote = Some(ch);
                cur.push(ch);
            }
            '(' => {
                depth += 1;
                cur.push(ch);
            }
            ')' => {
                depth = depth.saturating_sub(1);
                cur.push(ch);
            }
            c if c == delim && depth == 0 => {
                out.push(std::mem::take(&mut cur));
            }
            _ => cur.push(ch),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn split_keyword<'a>(expr: &'a str, kw: &str) -> Vec<&'a str> {
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    let bytes = expr.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            _ if depth == 0 && expr[i..].starts_with(kw) => {
                let before_ok =
                    i == 0 || bytes[i - 1].is_ascii_whitespace() || bytes[i - 1] == b')';
                let after = i + kw.len();
                let after_ok = after == bytes.len()
                    || bytes[after].is_ascii_whitespace()
                    || bytes[after] == b'(';
                if before_ok && after_ok {
                    parts.push(&expr[start..i]);
                    start = after;
                    i = after;
                    continue;
                }
            }
            _ => {}
        }
        i += 1;
    }
    parts.push(&expr[start..]);
    parts
}

fn strip_outer_parens(mut s: &str) -> &str {
    loop {
        let trimmed = s.trim();
        if trimmed.starts_with('(')
            && trimmed.ends_with(')')
            && find_matching(trimmed, 0, b'(', b')') == Some(trimmed.len() - 1)
        {
            s = &trimmed[1..trimmed.len() - 1];
        } else {
            return trimmed;
        }
    }
}

/// 展开 Less 4.9 高阶语法特性（见 `docs/REQUIREMENTS.md` §6.7 `L-LESS-03/05/07`）：
/// 1. **Detached Ruleset**：`@detached: { color: red; };` 与调用 `@detached();`；
/// 2. **Maps 查表**：`#colors() { primary: #2563eb; }` 与引用 `#colors[primary]`；
/// 3. **命名空间调用**：`#bundle() { .button { padding: 8px; } }` 与 `#bundle.button();`；
/// 4. **可变参数 Mixin**：`.box-shadow(@args...) { box-shadow: @args; }`。
#[must_use]
pub fn expand_less_advanced(source: &str) -> String {
    let mut detached: BTreeMap<String, String> = BTreeMap::new();
    let mut maps: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut namespaces: BTreeMap<(String, String), String> = BTreeMap::new();
    let mut variadic_mixins: BTreeMap<String, (String, String)> = BTreeMap::new();

    // 第 1 遍：采集 Detached Ruleset、Maps、命名空间与可变参数 Mixin 定义。
    let mut stripped = String::with_capacity(source.len());
    let bytes = source.as_bytes();
    let mut i = 0usize;
    let mut depth = 0usize;
    while i < bytes.len() {
        if depth == 0 {
            // Detached Ruleset: `@name: { ... };`
            if bytes[i] == b'@'
                && let Some((name, body, next_i)) = try_parse_detached_ruleset(source, i)
            {
                detached.insert(name, body);
                i = next_i;
                continue;
            }
            // Maps / Namespace: `#name() { ... }`
            if bytes[i] == b'#'
                && let Some((ns, body, next_i)) = try_parse_namespace_or_map(source, i)
            {
                parse_map_and_ns_body(&ns, &body, &mut maps, &mut namespaces);
                i = next_i;
                continue;
            }
            // 可变参数 Mixin: `.name(@var...) { ... }`
            if bytes[i] == b'.'
                && let Some((name, var_name, body, next_i)) = try_parse_variadic_mixin(source, i)
            {
                variadic_mixins.insert(name, (var_name, body));
                i = next_i;
                continue;
            }
        }
        let ch = source[i..].chars().next().unwrap_or('\0');
        if ch == '{' {
            depth += 1;
        } else if ch == '}' {
            depth = depth.saturating_sub(1);
        }
        stripped.push(ch);
        i += ch.len_utf8();
    }

    // 第 2 遍：替换 Maps `#map[key]`、Detached Ruleset `@name();`、命名空间 `#ns.item();` 与可变参数调用。
    let mut out = stripped;
    for (ns, entries) in &maps {
        for (key, val) in entries {
            out = out.replace(&format!("#{ns}[{key}]"), val);
            out = out.replace(&format!("#{ns}[@{key}]"), val);
        }
    }
    for (name, body) in &detached {
        out = out.replace(&format!("@{name}();"), body);
    }
    for ((ns, item), body) in &namespaces {
        out = out.replace(&format!("#{ns}.{item}();"), body);
        out = out.replace(&format!("#{ns} > .{item}();"), body);
    }
    for (name, (var_name, body)) in &variadic_mixins {
        let prefix = format!(".{name}(");
        let mut rewritten = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(pos) = rest.find(&prefix) {
            rewritten.push_str(&rest[..pos]);
            let after_open = &rest[pos + prefix.len()..];
            if let Some(close) = after_open.find(");") {
                let args = after_open[..close].trim();
                let expanded = body
                    .replace(&format!("@{var_name}"), args)
                    .replace("@arguments", args);
                rewritten.push_str(&expanded);
                rest = &after_open[close + 2..];
            } else {
                rewritten.push_str(&prefix);
                rest = after_open;
            }
        }
        rewritten.push_str(rest);
        out = rewritten;
    }
    out
}

/// 完整 Less 预处理入口：依次展开 `@import`（带循环保护）、带 `when (...)` 守卫的 Mixin、
/// `:extend(.base)` 选择器合并以及 [`expand_less_advanced`] 高阶语法。
#[must_use]
pub fn expand_less_with_imports(source: &str, resolver: &dyn Fn(&str) -> Option<String>) -> String {
    let mut visited = std::collections::BTreeSet::new();
    let inlined = resolve_less_imports(source, resolver, &mut visited, 0);
    let guarded = expand_guarded_mixins(&inlined);
    let extended = expand_selector_extends(&guarded);
    expand_less_advanced(&extended)
}

fn resolve_less_imports(
    source: &str,
    resolver: &dyn Fn(&str) -> Option<String>,
    visited: &mut std::collections::BTreeSet<String>,
    depth: usize,
) -> String {
    if depth >= 16 {
        return source.to_owned();
    }
    let mut out = String::with_capacity(source.len());
    for line in source.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("@import") {
            let after_opts = rest.trim_start();
            let path_part = if let Some(after_paren) = after_opts.strip_prefix('(') {
                after_paren
                    .split_once(')')
                    .map_or(after_opts, |(_, tail)| tail.trim())
            } else {
                after_opts
            };
            let target = path_part
                .trim_end_matches(';')
                .trim()
                .trim_matches('"')
                .trim_matches('\'');
            if !target.is_empty() && visited.insert(target.to_owned()) {
                if let Some(imported) = resolver(target) {
                    let expanded = resolve_less_imports(&imported, resolver, visited, depth + 1);
                    out.push_str(&expanded);
                    out.push('\n');
                    continue;
                }
            } else if !target.is_empty() {
                continue;
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// 展开带单参数数值/字符串比较守卫的 Mixin（例如 `.pad(@n) when (@n > 10) { padding: @n; }`）。
fn expand_guarded_mixins(source: &str) -> String {
    struct GuardMixin {
        name: String,
        param: String,
        op: String,
        rhs: String,
        body: String,
    }
    let mut mixins: Vec<GuardMixin> = Vec::new();
    let mut kept_lines = Vec::new();
    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('.')
            && let Some(when_pos) = trimmed.find(") when (")
            && let Some(open_paren) = trimmed[..when_pos].find('(')
            && let Some(brace_open) = trimmed[when_pos..].find('{')
            && let Some(brace_close) = trimmed.rfind('}')
        {
            let name = trimmed[1..open_paren].trim().to_owned();
            let param = trimmed[open_paren + 1..when_pos]
                .trim()
                .trim_start_matches('@')
                .to_owned();
            let cond_start = when_pos + ") when (".len();
            let cond_end = trimmed[cond_start..when_pos + brace_open]
                .rfind(')')
                .map_or(when_pos + brace_open, |p| cond_start + p);
            let cond = trimmed[cond_start..cond_end].trim();
            let body = trimmed[when_pos + brace_open + 1..brace_close]
                .trim()
                .to_owned();
            if let Some((op, rhs)) = parse_guard_condition(cond, &param) {
                mixins.push(GuardMixin {
                    name,
                    param,
                    op,
                    rhs,
                    body,
                });
                continue;
            }
        }
        kept_lines.push(line);
    }
    if mixins.is_empty() {
        return source.to_owned();
    }
    let mut out = kept_lines.join("\n");
    for m in &mixins {
        let call_prefix = format!(".{}(", m.name);
        let mut rewritten = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(pos) = rest.find(&call_prefix) {
            rewritten.push_str(&rest[..pos]);
            let after = &rest[pos + call_prefix.len()..];
            if let Some(close) = after.find(");") {
                let arg = after[..close].trim();
                if eval_guard_condition(arg, &m.op, &m.rhs) {
                    rewritten.push_str(&m.body.replace(&format!("@{}", m.param), arg));
                }
                rest = &after[close + 2..];
            } else {
                rewritten.push_str(&call_prefix);
                rest = after;
            }
        }
        rewritten.push_str(rest);
        out = rewritten;
    }
    out
}

fn parse_guard_condition(cond: &str, param: &str) -> Option<(String, String)> {
    let lhs = format!("@{param}");
    let rest = cond.trim().strip_prefix(&lhs)?.trim_start();
    for op in [">=", "<=", "!=", ">", "<", "="] {
        if let Some(rhs) = rest.strip_prefix(op) {
            return Some((op.to_owned(), rhs.trim().to_owned()));
        }
    }
    None
}

fn eval_guard_condition(arg: &str, op: &str, rhs: &str) -> bool {
    let parse_num = |s: &str| -> Option<f64> {
        let cleaned = s.trim().trim_end_matches("px").trim_end_matches('%');
        cleaned.parse::<f64>().ok()
    };
    if let (Some(a), Some(b)) = (parse_num(arg), parse_num(rhs)) {
        match op {
            ">" => a > b,
            ">=" => a >= b,
            "<" => a < b,
            "<=" => a <= b,
            "=" => (a - b).abs() < 1e-6,
            "!=" => (a - b).abs() >= 1e-6,
            _ => false,
        }
    } else {
        match op {
            "=" => arg.trim() == rhs.trim(),
            "!=" => arg.trim() != rhs.trim(),
            _ => false,
        }
    }
}

/// 展开顶层 `.child:extend(.base) { ... }` 选择器继承：将 `.child` 合并进 `.base` 的选择器列表。
fn expand_selector_extends(source: &str) -> String {
    let mut extensions: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut cleaned = String::with_capacity(source.len());
    for line in source.lines() {
        if let Some(ext_pos) = line.find(":extend(")
            && let Some(close) = line[ext_pos + 8..].find(')')
        {
            let child_sel = line[..ext_pos].trim().to_owned();
            let base_sel = line[ext_pos + 8..ext_pos + 8 + close].trim().to_owned();
            if !child_sel.is_empty() && !base_sel.is_empty() {
                extensions.entry(base_sel).or_default().push(child_sel);
            }
            cleaned.push_str(&line[..ext_pos]);
            cleaned.push_str(&line[ext_pos + 8 + close + 1..]);
            cleaned.push('\n');
        } else {
            cleaned.push_str(line);
            cleaned.push('\n');
        }
    }
    if extensions.is_empty() {
        return source.to_owned();
    }
    let mut out = String::with_capacity(cleaned.len() + 64);
    for line in cleaned.lines() {
        let mut matched = false;
        if let Some((sel_part, tail)) = line.split_once('{') {
            let sel_trimmed = sel_part.trim();
            if let Some(children) = extensions.get(sel_trimmed) {
                out.push_str(sel_trimmed);
                for child in children {
                    out.push_str(", ");
                    out.push_str(child);
                }
                out.push_str(" {");
                out.push_str(tail);
                out.push('\n');
                matched = true;
            }
        }
        if !matched {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

fn try_parse_detached_ruleset(source: &str, start: usize) -> Option<(String, String, usize)> {
    let rest = &source[start + 1..];
    let colon = rest.find(':')?;
    let name = rest[..colon].trim();
    if name.is_empty()
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return None;
    }
    let after_colon = &rest[colon + 1..];
    let trimmed_offset = after_colon.len() - after_colon.trim_start().len();
    let brace_abs = start + 1 + colon + 1 + trimmed_offset;
    if source.as_bytes().get(brace_abs) != Some(&b'{') {
        return None;
    }
    let close = find_matching(source, brace_abs, b'{', b'}')?;
    let body = source[brace_abs + 1..close].trim().to_owned();
    let mut next_i = close + 1;
    if source.as_bytes().get(next_i) == Some(&b';') {
        next_i += 1;
    }
    Some((name.to_owned(), body, next_i))
}

fn try_parse_namespace_or_map(source: &str, start: usize) -> Option<(String, String, usize)> {
    let rest = &source[start + 1..];
    let open_paren = rest.find("()")?;
    let name = rest[..open_paren].trim();
    if name.is_empty()
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return None;
    }
    let after = &rest[open_paren + 2..];
    let ws = after.len() - after.trim_start().len();
    let brace_abs = start + 1 + open_paren + 2 + ws;
    if source.as_bytes().get(brace_abs) != Some(&b'{') {
        return None;
    }
    let close = find_matching(source, brace_abs, b'{', b'}')?;
    let body = source[brace_abs + 1..close].trim().to_owned();
    Some((name.to_owned(), body, close + 1))
}

fn parse_map_and_ns_body(
    ns: &str,
    body: &str,
    maps: &mut BTreeMap<String, BTreeMap<String, String>>,
    namespaces: &mut BTreeMap<(String, String), String>,
) {
    let mut i = 0usize;
    let bytes = body.as_bytes();
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        if bytes[i] == b'.'
            && let Some(rel_brace) = body[i..].find('{')
        {
            let brace_abs = i + rel_brace;
            let item_name = body[i + 1..brace_abs].trim().trim_end_matches("()").trim();
            if let Some(close) = find_matching(body, brace_abs, b'{', b'}') {
                namespaces.insert(
                    (ns.to_owned(), item_name.to_owned()),
                    body[brace_abs + 1..close].trim().to_owned(),
                );
                i = close + 1;
                continue;
            }
        }
        let end = body[i..].find(';').map_or(body.len(), |p| i + p);
        let stmt = body[i..end].trim();
        if let Some((k, v)) = stmt.split_once(':') {
            maps.entry(ns.to_owned())
                .or_default()
                .insert(k.trim().to_owned(), v.trim().to_owned());
        }
        i = (end + 1).min(body.len());
    }
}

fn try_parse_variadic_mixin(source: &str, start: usize) -> Option<(String, String, String, usize)> {
    let rest = &source[start + 1..];
    let open_p = rest.find('(')?;
    let name = rest[..open_p].trim();
    if name.is_empty()
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return None;
    }
    let close_p = rest.find(')')?;
    if close_p <= open_p {
        return None;
    }
    let params = rest[open_p + 1..close_p].trim();
    let var_name = params.strip_prefix('@')?.strip_suffix("...")?.trim();
    if var_name.is_empty() {
        return None;
    }
    let after = &rest[close_p + 1..];
    let ws = after.len() - after.trim_start().len();
    let brace_abs = start + 1 + close_p + 1 + ws;
    if source.as_bytes().get(brace_abs) != Some(&b'{') {
        return None;
    }
    let close_b = find_matching(source, brace_abs, b'{', b'}')?;
    let body = source[brace_abs + 1..close_b].trim().to_owned();
    Some((name.to_owned(), var_name.to_owned(), body, close_b + 1))
}

#[cfg(test)]
mod advanced_tests {
    use super::*;

    #[test]
    fn less_advanced_supports_maps_detached_rulesets_namespaces_and_variadic_mixins() {
        let src = r#"
            #colors() { primary: #2563eb; }
            #bundle() { .button { padding: 8px; } }
            @card-rule: { border-radius: 6px; };
            .shadow(@args...) { box-shadow: @args; }
            .card {
                color: #colors[primary];
                @card-rule();
                #bundle.button();
                .shadow(0 2px 4px #000000);
            }
        "#;
        let expanded = expand_less_advanced(src);
        assert!(expanded.contains("color: #2563eb;"));
        assert!(expanded.contains("border-radius: 6px;"));
        assert!(expanded.contains("padding: 8px;"));
        assert!(expanded.contains("box-shadow: 0 2px 4px #000000;"));
    }
}
