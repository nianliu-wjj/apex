//! CSS selector AST, parser, specificity calculation `(a, b, c)`, and node/tree matching
//! supporting type, universal, `#id`, `.class`, `[attr]`, pseudo-classes, and ` ` / `>` / `+` combinators.

use std::collections::{BTreeMap, BTreeSet};

use apex_macros::{AllArgsConstructor, Getter, Setter};

use crate::css::stylesheet::CssError;

/// Supported CSS pseudo-classes matching interactive and structural node states.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PseudoClass {
    /// Pointer hovering over the node (`:hover`).
    Hover,
    /// Pointer pressed on the node (`:active`).
    Active,
    /// Node currently holds keyboard focus (`:focus`).
    Focus,
    /// Control is disabled (`:disabled`).
    Disabled,
    /// Checkable control is checked (`:checked`).
    Checked,
    /// Node is the first child among siblings (`:first-child`).
    FirstChild,
    /// Node is the last child among siblings (`:last-child`).
    LastChild,
}

/// Attribute comparison operator inside `[attr...]` selectors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttrOp {
    /// Attribute exists regardless of value (`[attr]`).
    Present,
    /// Exact string equality (`[attr="val"]`).
    Equals(String),
    /// Prefix match (`[attr^="val"]`).
    Prefix(String),
    /// Suffix match (`[attr$="val"]`).
    Suffix(String),
    /// Substring match (`[attr*="val"]`).
    Contains(String),
}

/// Parsed `[name op value]` attribute matcher.
#[derive(Debug, Clone, PartialEq, Eq, Getter, AllArgsConstructor)]
pub struct AttrMatcher {
    name: String,
    op: AttrOp,
}

impl AttrMatcher {
    fn matches(&self, node: &StyleNode) -> bool {
        let Some(actual) = node.attrs.get(&self.name) else {
            return false;
        };
        match &self.op {
            AttrOp::Present => true,
            AttrOp::Equals(expected) => actual == expected,
            AttrOp::Prefix(prefix) => actual.starts_with(prefix),
            AttrOp::Suffix(suffix) => actual.ends_with(suffix),
            AttrOp::Contains(sub) => actual.contains(sub),
        }
    }
}

/// Single compound selector matching one node (e.g., `button#submit.primary[data-size="lg"]:hover`).
#[derive(Debug, Default, Clone, PartialEq, Eq, Getter)]
pub struct CompoundSelector {
    tag: Option<String>,
    id: Option<String>,
    classes: Vec<String>,
    attrs: Vec<AttrMatcher>,
    pseudos: Vec<PseudoClass>,
}

impl CompoundSelector {
    fn matches(&self, node: &StyleNode) -> bool {
        if let Some(tag) = &self.tag
            && tag != "*"
            && !node.tag.eq_ignore_ascii_case(tag)
        {
            return false;
        }
        if let Some(id) = &self.id
            && node.id.as_deref() != Some(id.as_str())
        {
            return false;
        }
        for cls in &self.classes {
            if !node.classes.contains(cls) {
                return false;
            }
        }
        for attr in &self.attrs {
            if !attr.matches(node) {
                return false;
            }
        }
        for &pseudo in &self.pseudos {
            let matched = match pseudo {
                PseudoClass::Hover => node.hover,
                PseudoClass::Active => node.active,
                PseudoClass::Focus => node.focus,
                PseudoClass::Disabled => node.disabled,
                PseudoClass::Checked => node.checked,
                PseudoClass::FirstChild => node.sibling_index == 0,
                PseudoClass::LastChild => {
                    node.sibling_count > 0 && node.sibling_index + 1 == node.sibling_count
                }
            };
            if !matched {
                return false;
            }
        }
        true
    }
}

/// Combinator linking two compound selectors in a complex selector chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Combinator {
    /// Any ancestor (`A B`).
    Descendant,
    /// Direct parent (`A > B`).
    Child,
    /// Immediately preceding sibling (`A + B`).
    AdjacentSibling,
}

/// W3C Selectors Level 4 specificity tuple `(ids, classes/attrs/pseudos, tags)`.
#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Getter, Setter, AllArgsConstructor,
)]
pub struct Specificity {
    ids: u32,
    classes: u32,
    tags: u32,
}

/// Complex CSS selector composed of left-to-right compound segments joined by combinators.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selector {
    segments: Vec<(CompoundSelector, Option<Combinator>)>,
    specificity: Specificity,
}

impl Selector {
    /// Parses a comma-separated selector list (`"button.primary, #submit"`).
    ///
    /// # Errors
    /// Returns [`CssError::InvalidSelector`] on empty or malformed selector syntax.
    pub fn parse_list(input: &str) -> Result<Vec<Self>, CssError> {
        let mut selectors = Vec::new();
        for part in split_top_level(input, ',') {
            let trimmed = part.trim();
            if trimmed.is_empty() {
                continue;
            }
            selectors.push(Self::parse_one(trimmed)?);
        }
        if selectors.is_empty() {
            return Err(CssError::InvalidSelector(input.to_owned()));
        }
        Ok(selectors)
    }

    fn parse_one(input: &str) -> Result<Self, CssError> {
        let tokens = tokenize_combinators(input)?;
        let mut segments = Vec::new();
        let mut ids = 0u32;
        let mut classes = 0u32;
        let mut tags = 0u32;

        for (raw_compound, comb) in tokens {
            let compound = parse_compound(&raw_compound)?;
            if compound.id.is_some() {
                ids = ids.saturating_add(1);
            }
            classes = classes.saturating_add(
                (compound.classes.len() + compound.attrs.len() + compound.pseudos.len()) as u32,
            );
            if compound.tag.as_deref().is_some_and(|t| t != "*") {
                tags = tags.saturating_add(1);
            }
            segments.push((compound, comb));
        }

        Ok(Self {
            segments,
            specificity: Specificity::with_all(ids, classes, tags),
        })
    }

    /// Returns the computed W3C specificity `(ids, classes, tags)`.
    #[must_use]
    pub const fn specificity(&self) -> Specificity {
        self.specificity
    }

    /// Evaluates whether this selector matches `node` given its ordered `ancestors` (root -> parent)
    /// and optional immediate `prev_sibling`.
    #[must_use]
    pub fn matches(
        &self,
        node: &StyleNode,
        ancestors: &[&StyleNode],
        prev_sibling: Option<&StyleNode>,
    ) -> bool {
        if self.segments.is_empty() {
            return false;
        }
        // 从最右侧主体段（subject）向左回溯匹配组合子，符合浏览器的高效右向左匹配策略。
        let last_idx = self.segments.len() - 1;
        if !self.segments[last_idx].0.matches(node) {
            return false;
        }
        match_left(&self.segments, last_idx, ancestors, prev_sibling)
    }
}

fn match_left(
    segments: &[(CompoundSelector, Option<Combinator>)],
    idx: usize,
    ancestors: &[&StyleNode],
    prev_sibling: Option<&StyleNode>,
) -> bool {
    if idx == 0 {
        return true;
    }
    let (ref prev_compound, comb) = segments[idx - 1];
    match comb {
        Some(Combinator::Child) => {
            let Some((&parent, rest)) = ancestors.split_last() else {
                return false;
            };
            prev_compound.matches(parent) && match_left(segments, idx - 1, rest, None)
        }
        Some(Combinator::Descendant) => {
            for pos in (0..ancestors.len()).rev() {
                if prev_compound.matches(ancestors[pos])
                    && match_left(segments, idx - 1, &ancestors[..pos], None)
                {
                    return true;
                }
            }
            false
        }
        Some(Combinator::AdjacentSibling) => {
            let Some(sib) = prev_sibling else {
                return false;
            };
            prev_compound.matches(sib) && match_left(segments, idx - 1, ancestors, None)
        }
        None => false,
    }
}

/// Lightweight node metadata projected from UI elements for CSS selector matching.
#[derive(Debug, Clone, PartialEq, Eq, Getter, Setter)]
pub struct StyleNode {
    tag: String,
    id: Option<String>,
    classes: BTreeSet<String>,
    attrs: BTreeMap<String, String>,
    hover: bool,
    active: bool,
    focus: bool,
    disabled: bool,
    checked: bool,
    sibling_index: usize,
    sibling_count: usize,
}

impl StyleNode {
    /// Creates a styleable node descriptor with element `tag` (e.g., `"button"`, `"div"`, `"text"`).
    #[must_use]
    pub fn new(tag: impl Into<String>) -> Self {
        Self {
            tag: tag.into(),
            id: None,
            classes: BTreeSet::new(),
            attrs: BTreeMap::new(),
            hover: false,
            active: false,
            focus: false,
            disabled: false,
            checked: false,
            sibling_index: 0,
            sibling_count: 1,
        }
    }

    /// Assigns an element `#id`.
    #[must_use]
    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Adds a `.class` name.
    #[must_use]
    pub fn with_class(mut self, class: impl Into<String>) -> Self {
        self.classes.insert(class.into());
        self
    }

    /// Inserts an attribute key/value pair (`[name="value"]`).
    #[must_use]
    pub fn with_attr(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.attrs.insert(name.into(), value.into());
        self
    }

    /// Sets `:hover` state.
    #[must_use]
    pub const fn with_hover(mut self, hover: bool) -> Self {
        self.hover = hover;
        self
    }

    /// Sets `:active` state.
    #[must_use]
    pub const fn with_active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Sets `:focus` state.
    #[must_use]
    pub const fn with_focus(mut self, focus: bool) -> Self {
        self.focus = focus;
        self
    }

    /// Sets `:disabled` state.
    #[must_use]
    pub const fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets `:checked` state.
    #[must_use]
    pub const fn with_checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Sets structural sibling position (`index` out of `count`) for `:first-child`/`:last-child`.
    #[must_use]
    pub const fn with_sibling_position(mut self, index: usize, count: usize) -> Self {
        self.sibling_index = index;
        self.sibling_count = count;
        self
    }
}

fn split_top_level(input: &str, delim: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut bracket_depth = 0usize;
    let mut in_quote: Option<char> = None;

    for ch in input.chars() {
        if let Some(q) = in_quote {
            cur.push(ch);
            if ch == q {
                in_quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => {
                in_quote = Some(ch);
                cur.push(ch);
            }
            '[' => {
                bracket_depth += 1;
                cur.push(ch);
            }
            ']' => {
                bracket_depth = bracket_depth.saturating_sub(1);
                cur.push(ch);
            }
            c if c == delim && bracket_depth == 0 => {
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

fn tokenize_combinators(input: &str) -> Result<Vec<(String, Option<Combinator>)>, CssError> {
    let mut segments: Vec<(String, Option<Combinator>)> = Vec::new();
    let mut cur = String::new();
    let mut bracket_depth = 0usize;
    let mut in_quote: Option<char> = None;
    let mut pending_comb: Option<Combinator> = None;

    for ch in input.chars() {
        if let Some(q) = in_quote {
            cur.push(ch);
            if ch == q {
                in_quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => {
                if let Some(comb) = pending_comb.take()
                    && let Some(last) = segments.last_mut()
                {
                    last.1 = Some(comb);
                }
                in_quote = Some(ch);
                cur.push(ch);
            }
            '[' => {
                if let Some(comb) = pending_comb.take()
                    && let Some(last) = segments.last_mut()
                {
                    last.1 = Some(comb);
                }
                bracket_depth += 1;
                cur.push(ch);
            }
            ']' => {
                bracket_depth = bracket_depth.saturating_sub(1);
                cur.push(ch);
            }
            '>' if bracket_depth == 0 => {
                if !cur.is_empty() {
                    segments.push((std::mem::take(&mut cur), None));
                }
                pending_comb = Some(Combinator::Child);
            }
            '+' if bracket_depth == 0 => {
                if !cur.is_empty() {
                    segments.push((std::mem::take(&mut cur), None));
                }
                pending_comb = Some(Combinator::AdjacentSibling);
            }
            c if c.is_ascii_whitespace() && bracket_depth == 0 => {
                if !cur.is_empty() {
                    segments.push((std::mem::take(&mut cur), None));
                    if pending_comb.is_none() {
                        pending_comb = Some(Combinator::Descendant);
                    }
                }
            }
            _ => {
                if let Some(comb) = pending_comb.take()
                    && let Some(last) = segments.last_mut()
                {
                    last.1 = Some(comb);
                }
                cur.push(ch);
            }
        }
    }
    if !cur.is_empty() {
        segments.push((cur, None));
    }
    if segments.is_empty() {
        return Err(CssError::InvalidSelector(input.to_owned()));
    }
    Ok(segments)
}

fn parse_compound(raw: &str) -> Result<CompoundSelector, CssError> {
    let mut comp = CompoundSelector::default();
    let bytes = raw.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        match bytes[i] {
            b'#' => {
                i += 1;
                let start = i;
                while i < bytes.len() && is_ident_byte(bytes[i]) {
                    i += 1;
                }
                if start == i {
                    return Err(CssError::InvalidSelector(raw.to_owned()));
                }
                comp.id = Some(raw[start..i].to_owned());
            }
            b'.' => {
                i += 1;
                let start = i;
                while i < bytes.len() && is_ident_byte(bytes[i]) {
                    i += 1;
                }
                if start == i {
                    return Err(CssError::InvalidSelector(raw.to_owned()));
                }
                comp.classes.push(raw[start..i].to_owned());
            }
            b':' => {
                i += 1;
                if i < bytes.len() && bytes[i] == b':' {
                    i += 1;
                }
                let start = i;
                while i < bytes.len() && is_ident_byte(bytes[i]) {
                    i += 1;
                }
                let pseudo = match &raw[start..i] {
                    "hover" => PseudoClass::Hover,
                    "active" => PseudoClass::Active,
                    "focus" => PseudoClass::Focus,
                    "disabled" => PseudoClass::Disabled,
                    "checked" => PseudoClass::Checked,
                    "first-child" => PseudoClass::FirstChild,
                    "last-child" => PseudoClass::LastChild,
                    _ => return Err(CssError::InvalidSelector(raw.to_owned())),
                };
                comp.pseudos.push(pseudo);
            }
            b'[' => {
                i += 1;
                let start = i;
                while i < bytes.len() && bytes[i] != b']' {
                    i += 1;
                }
                if i >= bytes.len() {
                    return Err(CssError::InvalidSelector(raw.to_owned()));
                }
                let expr = raw[start..i].trim();
                i += 1;
                comp.attrs.push(parse_attr(expr)?);
            }
            b'*' => {
                comp.tag = Some("*".to_owned());
                i += 1;
            }
            _ => {
                let start = i;
                while i < bytes.len() && is_ident_byte(bytes[i]) {
                    i += 1;
                }
                if start == i {
                    return Err(CssError::InvalidSelector(raw.to_owned()));
                }
                comp.tag = Some(raw[start..i].to_owned());
            }
        }
    }
    Ok(comp)
}

fn parse_attr(expr: &str) -> Result<AttrMatcher, CssError> {
    let strip_quotes = |v: &str| v.trim().trim_matches('"').trim_matches('\'').to_owned();
    if let Some((name, val)) = expr.split_once("^=") {
        return Ok(AttrMatcher::with_all(
            name.trim().to_owned(),
            AttrOp::Prefix(strip_quotes(val)),
        ));
    }
    if let Some((name, val)) = expr.split_once("$=") {
        return Ok(AttrMatcher::with_all(
            name.trim().to_owned(),
            AttrOp::Suffix(strip_quotes(val)),
        ));
    }
    if let Some((name, val)) = expr.split_once("*=") {
        return Ok(AttrMatcher::with_all(
            name.trim().to_owned(),
            AttrOp::Contains(strip_quotes(val)),
        ));
    }
    if let Some((name, val)) = expr.split_once('=') {
        return Ok(AttrMatcher::with_all(
            name.trim().to_owned(),
            AttrOp::Equals(strip_quotes(val)),
        ));
    }
    if expr.is_empty() {
        return Err(CssError::InvalidSelector("[]".to_owned()));
    }
    Ok(AttrMatcher::with_all(expr.to_owned(), AttrOp::Present))
}

const fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-' || b == b'_'
}
