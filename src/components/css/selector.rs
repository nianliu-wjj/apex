//! CSS selector AST, parser, specificity calculation `(a, b, c)`, and node/tree matching
//! supporting type, universal, `#id`, `.class`, `[attr]`, pseudo-classes, and ` ` / `>` / `+` combinators.

use std::collections::{BTreeMap, BTreeSet};

use apex_macros::{AllArgsConstructor, Getter, Setter};

use crate::components::css::stylesheet::CssError;

/// Supported CSS pseudo-classes matching interactive and structural node states.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PseudoClass {
    /// Pointer hovering over the node (`:hover`).
    Hover,
    /// Pointer pressed on the node (`:active`).
    Active,
    /// Node currently holds keyboard focus (`:focus`).
    Focus,
    /// Node holds keyboard-triggered visible focus (`:focus-visible`).
    FocusVisible,
    /// Node or any descendant holds focus (`:focus-within`).
    FocusWithin,
    /// Control is disabled (`:disabled`).
    Disabled,
    /// Checkable control is checked (`:checked`).
    Checked,
    /// Node is the first child among siblings (`:first-child`).
    FirstChild,
    /// Node is the last child among siblings (`:last-child`).
    LastChild,
    /// Node is the only child of its parent (`:only-child`).
    OnlyChild,
    /// Node has no child nodes (`:empty`).
    Empty,
    /// Node is the document root (`:root`).
    Root,
}

/// Functional CSS Selectors Level 4 pseudo-classes (`:not()`, `:is()`, `:where()`, `:has()`, `:nth-child()`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FunctionalPseudo {
    /// Structural `:nth-child(An+B)` (1-based index from start).
    NthChild {
        /// Cycle step `A`.
        step: i32,
        /// Cycle offset `B`.
        offset: i32,
    },
    /// Structural `:nth-last-child(An+B)` (1-based index from end).
    NthLastChild {
        /// Cycle step `A`.
        step: i32,
        /// Cycle offset `B`.
        offset: i32,
    },
    /// Negation `:not(S1, S2, ...)` — specificity equals the maximum of its argument list.
    Not(Vec<Selector>),
    /// Matches-any `:is(S1, S2, ...)` — specificity equals the maximum of its argument list.
    Is(Vec<Selector>),
    /// Zero-specificity `:where(S1, S2, ...)` — specificity is always `(0, 0, 0)`.
    Where(Vec<Selector>),
    /// Relational `:has(S1, S2, ...)` — matches when any descendant matches any selector in the list.
    Has(Vec<Selector>),
}

impl FunctionalPseudo {
    /// 计算功能伪类在 W3C Selectors Level 4 规范下的特异性贡献。
    #[must_use]
    pub fn specificity(&self) -> Specificity {
        match self {
            Self::NthChild { .. } | Self::NthLastChild { .. } => Specificity::with_all(0, 1, 0),
            Self::Where(_) => Specificity::default(),
            Self::Not(list) | Self::Is(list) | Self::Has(list) => list
                .iter()
                .map(Selector::specificity)
                .max()
                .unwrap_or_default(),
        }
    }

    fn matches(
        &self,
        node: &StyleNode,
        ancestors: &[&StyleNode],
        prev_sibling: Option<&StyleNode>,
    ) -> bool {
        match self {
            Self::NthChild { step, offset } => {
                matches_an_plus_b(node.sibling_index + 1, *step, *offset)
            }
            Self::NthLastChild { step, offset } => {
                if node.sibling_count == 0 || node.sibling_index >= node.sibling_count {
                    return false;
                }
                let from_end = node.sibling_count - node.sibling_index;
                matches_an_plus_b(from_end, *step, *offset)
            }
            Self::Not(list) => !list
                .iter()
                .any(|sel| sel.matches(node, ancestors, prev_sibling)),
            Self::Is(list) | Self::Where(list) => list
                .iter()
                .any(|sel| sel.matches(node, ancestors, prev_sibling)),
            Self::Has(list) => list
                .iter()
                .any(|sel| has_matching_descendant(node, sel, ancestors)),
        }
    }
}

/// 判定 1-based 位置 `pos` 是否满足 `An + B`（存在非负整数 `n >= 0` 使 `A*n + B == pos`）。
const fn matches_an_plus_b(pos: usize, step: i32, offset: i32) -> bool {
    let p = pos as i32;
    if step == 0 {
        return p == offset;
    }
    let diff = p - offset;
    if step > 0 {
        diff >= 0 && diff % step == 0
    } else {
        diff <= 0 && diff % step == 0
    }
}

/// 在 `root` 的后代树中递归检查是否存在满足 `:has(sel)` 的节点。
fn has_matching_descendant(
    root: &StyleNode,
    selector: &Selector,
    outer_ancestors: &[&StyleNode],
) -> bool {
    let mut chain: Vec<&StyleNode> = Vec::with_capacity(outer_ancestors.len() + 1);
    chain.extend_from_slice(outer_ancestors);
    chain.push(root);
    for (idx, child) in root.children.iter().enumerate() {
        let prev = idx.checked_sub(1).and_then(|i| root.children.get(i));
        if selector.matches(child, &chain, prev) {
            return true;
        }
        if has_matching_descendant(child, selector, &chain) {
            return true;
        }
    }
    false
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
    functional_pseudos: Vec<FunctionalPseudo>,
}

impl CompoundSelector {
    fn matches(
        &self,
        node: &StyleNode,
        ancestors: &[&StyleNode],
        prev_sibling: Option<&StyleNode>,
    ) -> bool {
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
                PseudoClass::FocusVisible => node.focus_visible,
                PseudoClass::FocusWithin => {
                    node.focus_within || node.focus || node.children.iter().any(subtree_has_focus)
                }
                PseudoClass::Disabled => node.disabled,
                PseudoClass::Checked => node.checked,
                PseudoClass::FirstChild => node.sibling_index == 0,
                PseudoClass::LastChild => {
                    node.sibling_count > 0 && node.sibling_index + 1 == node.sibling_count
                }
                PseudoClass::OnlyChild => node.sibling_count == 1 && node.sibling_index == 0,
                PseudoClass::Empty => node.empty && node.children.is_empty(),
                PseudoClass::Root => node.is_root && ancestors.is_empty(),
            };
            if !matched {
                return false;
            }
        }
        for func in &self.functional_pseudos {
            if !func.matches(node, ancestors, prev_sibling) {
                return false;
            }
        }
        true
    }
}

fn subtree_has_focus(node: &StyleNode) -> bool {
    node.focus || node.focus_within || node.children.iter().any(subtree_has_focus)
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
    /// Any preceding sibling (`A ~ B`).
    GeneralSibling,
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
            // 按 W3C Selectors Level 4 合并功能伪类的特异性贡献。
            for func in &compound.functional_pseudos {
                let s = func.specificity();
                ids = ids.saturating_add(*s.ids());
                classes = classes.saturating_add(*s.classes());
                tags = tags.saturating_add(*s.tags());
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

    /// 该选择器是否依赖结构信息（组合子、`:has()`、`:nth-child()`、`:is()`、`:where()`、
    /// `:not()` 等功能伪类，或 `:focus-within`/`:empty`/`:only-child` 这类需要子节点的伪类）。
    ///
    /// 结构选择器无法用扁平的 tag/class 索引快速判定，调用方必须提供完整 [`StyleNode`]
    /// 与祖先链。
    #[must_use]
    pub fn is_structural(&self) -> bool {
        self.segments.iter().any(|(compound, combinator)| {
            combinator.is_some()
                || !compound.functional_pseudos.is_empty()
                || compound.pseudos.iter().any(|pseudo| {
                    matches!(
                        pseudo,
                        PseudoClass::FocusWithin | PseudoClass::Empty | PseudoClass::OnlyChild
                    )
                })
        })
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
        if !self.segments[last_idx]
            .0
            .matches(node, ancestors, prev_sibling)
        {
            return false;
        }
        match_left(&self.segments, last_idx, node, ancestors, prev_sibling)
    }
}

fn match_left(
    segments: &[(CompoundSelector, Option<Combinator>)],
    idx: usize,
    current_node: &StyleNode,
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
            prev_compound.matches(parent, rest, None)
                && match_left(segments, idx - 1, parent, rest, None)
        }
        Some(Combinator::Descendant) => {
            for pos in (0..ancestors.len()).rev() {
                let candidate = ancestors[pos];
                let rest = &ancestors[..pos];
                if prev_compound.matches(candidate, rest, None)
                    && match_left(segments, idx - 1, candidate, rest, None)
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
            prev_compound.matches(sib, ancestors, None)
                && match_left(segments, idx - 1, sib, ancestors, None)
        }
        Some(Combinator::GeneralSibling) => {
            // 优先匹配节点自身记录的完整前置兄弟链，若为空则回退到单一 prev_sibling。
            if !current_node.prev_siblings.is_empty() {
                for (i, sib) in current_node.prev_siblings.iter().enumerate().rev() {
                    let earlier = i
                        .checked_sub(1)
                        .and_then(|j| current_node.prev_siblings.get(j));
                    if prev_compound.matches(sib, ancestors, earlier)
                        && match_left(segments, idx - 1, sib, ancestors, earlier)
                    {
                        return true;
                    }
                }
                return false;
            }
            let Some(sib) = prev_sibling else {
                return false;
            };
            prev_compound.matches(sib, ancestors, None)
                && match_left(segments, idx - 1, sib, ancestors, None)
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
    focus_visible: bool,
    focus_within: bool,
    disabled: bool,
    checked: bool,
    empty: bool,
    is_root: bool,
    sibling_index: usize,
    sibling_count: usize,
    children: Vec<StyleNode>,
    prev_siblings: Vec<StyleNode>,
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
            focus_visible: false,
            focus_within: false,
            disabled: false,
            checked: false,
            empty: true,
            is_root: false,
            sibling_index: 0,
            sibling_count: 1,
            children: Vec::new(),
            prev_siblings: Vec::new(),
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

    /// Sets `:focus-visible` state.
    #[must_use]
    pub const fn with_focus_visible(mut self, visible: bool) -> Self {
        self.focus_visible = visible;
        self
    }

    /// Sets `:focus-within` state.
    #[must_use]
    pub const fn with_focus_within(mut self, within: bool) -> Self {
        self.focus_within = within;
        self
    }

    /// Marks whether this node is the document root (`:root`).
    #[must_use]
    pub const fn with_root(mut self, is_root: bool) -> Self {
        self.is_root = is_root;
        self
    }

    /// Attaches child nodes for `:has(...)`, `:empty`, and `:focus-within` evaluation.
    #[must_use]
    pub fn with_children(mut self, children: Vec<Self>) -> Self {
        self.empty = children.is_empty();
        self.children = children;
        self
    }

    /// Attaches preceding siblings (in document order) for general sibling combinator `A ~ B`.
    #[must_use]
    pub fn with_prev_siblings(mut self, prev_siblings: Vec<Self>) -> Self {
        self.prev_siblings = prev_siblings;
        self
    }
}

fn split_top_level(input: &str, delim: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut bracket_depth = 0usize;
    let mut paren_depth = 0usize;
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
            '(' => {
                paren_depth += 1;
                cur.push(ch);
            }
            ')' => {
                paren_depth = paren_depth.saturating_sub(1);
                cur.push(ch);
            }
            c if c == delim && bracket_depth == 0 && paren_depth == 0 => {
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
    let mut paren_depth = 0usize;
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
            '(' => {
                paren_depth += 1;
                cur.push(ch);
            }
            ')' => {
                paren_depth = paren_depth.saturating_sub(1);
                cur.push(ch);
            }
            '>' if bracket_depth == 0 && paren_depth == 0 => {
                if !cur.is_empty() {
                    segments.push((std::mem::take(&mut cur), None));
                }
                pending_comb = Some(Combinator::Child);
            }
            '+' if bracket_depth == 0 && paren_depth == 0 => {
                if !cur.is_empty() {
                    segments.push((std::mem::take(&mut cur), None));
                }
                pending_comb = Some(Combinator::AdjacentSibling);
            }
            '~' if bracket_depth == 0 && paren_depth == 0 => {
                if !cur.is_empty() {
                    segments.push((std::mem::take(&mut cur), None));
                }
                pending_comb = Some(Combinator::GeneralSibling);
            }
            c if c.is_ascii_whitespace() && bracket_depth == 0 && paren_depth == 0 => {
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
    if segments.is_empty() || bracket_depth != 0 || paren_depth != 0 {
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
                let name = &raw[start..i];
                if i < bytes.len() && bytes[i] == b'(' {
                    // 解析带括号参数的功能伪类（支持嵌套括号）。
                    i += 1;
                    let arg_start = i;
                    let mut depth = 1usize;
                    while i < bytes.len() && depth > 0 {
                        if bytes[i] == b'(' {
                            depth += 1;
                        } else if bytes[i] == b')' {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        i += 1;
                    }
                    if depth != 0 || i >= bytes.len() {
                        return Err(CssError::InvalidSelector(raw.to_owned()));
                    }
                    let arg = raw[arg_start..i].trim();
                    i += 1;
                    let func = match name {
                        "nth-child" => {
                            let (step, offset) = parse_an_plus_b(arg)
                                .ok_or_else(|| CssError::InvalidSelector(raw.to_owned()))?;
                            FunctionalPseudo::NthChild { step, offset }
                        }
                        "nth-last-child" => {
                            let (step, offset) = parse_an_plus_b(arg)
                                .ok_or_else(|| CssError::InvalidSelector(raw.to_owned()))?;
                            FunctionalPseudo::NthLastChild { step, offset }
                        }
                        "not" => FunctionalPseudo::Not(Selector::parse_list(arg)?),
                        "is" => FunctionalPseudo::Is(Selector::parse_list(arg)?),
                        "where" => FunctionalPseudo::Where(Selector::parse_list(arg)?),
                        "has" => FunctionalPseudo::Has(Selector::parse_list(arg)?),
                        _ => return Err(CssError::InvalidSelector(raw.to_owned())),
                    };
                    comp.functional_pseudos.push(func);
                } else {
                    let pseudo = match name {
                        "hover" => PseudoClass::Hover,
                        "active" => PseudoClass::Active,
                        "focus" => PseudoClass::Focus,
                        "focus-visible" => PseudoClass::FocusVisible,
                        "focus-within" => PseudoClass::FocusWithin,
                        "disabled" => PseudoClass::Disabled,
                        "checked" => PseudoClass::Checked,
                        "first-child" => PseudoClass::FirstChild,
                        "last-child" => PseudoClass::LastChild,
                        "only-child" => PseudoClass::OnlyChild,
                        "empty" => PseudoClass::Empty,
                        "root" => PseudoClass::Root,
                        _ => return Err(CssError::InvalidSelector(raw.to_owned())),
                    };
                    comp.pseudos.push(pseudo);
                }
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

/// 解析 W3C `An+B` 微语法（支持 `odd`/`even`/`5`/`2n`/`2n+1`/`-n+3`/`3n - 1` 等形式）。
fn parse_an_plus_b(raw: &str) -> Option<(i32, i32)> {
    let compact: String = raw
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if compact.is_empty() {
        return None;
    }
    if compact == "odd" {
        return Some((2, 1));
    }
    if compact == "even" {
        return Some((2, 0));
    }
    if let Some((a_part, b_part)) = compact.split_once('n') {
        let step = match a_part {
            "" | "+" => 1,
            "-" => -1,
            other => other.parse::<i32>().ok()?,
        };
        let offset = if b_part.is_empty() {
            0
        } else {
            b_part.parse::<i32>().ok()?
        };
        return Some((step, offset));
    }
    let exact = compact.parse::<i32>().ok()?;
    Some((0, exact))
}
