//! ProseMirror-inspired rich document schema validation (`create_checked`), immutable shared tree
//! nodes, reversible JSON-serializable Steps, `StepMap`/`Mapping`, collaborative `rebase_steps`,
//! and decoration position mapping.

use std::collections::HashMap;
use std::sync::Arc;

use thiserror::Error;

/// Structural validation failure returned when constructing or mutating rich document nodes.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SchemaError {
    /// Referenced node type does not exist in the schema.
    #[error("Unknown rich-document node type `{0}`.")]
    UnknownNodeType(String),
    /// Parent node rejected a child whose type is not permitted by its content expression.
    #[error("Node `{parent}` does not allow child `{child}`.")]
    InvalidChild {
        /// Enclosing parent node type.
        parent: String,
        /// Rejected child node type.
        child: String,
    },
    /// Parent node requires at least one child (`content = "block+"`).
    #[error("Node `{parent}` requires at least one child.")]
    EmptyRequiredContent {
        /// Parent node type requiring non-empty content.
        parent: String,
    },
    /// Malformed serialized JSON step payload.
    #[error("Malformed serialized step JSON: {0}.")]
    InvalidStepJson(String),
}

/// Content-expression specification for one node type inside a [`RichSchema`].
#[derive(Debug, Clone)]
pub struct NodeSpec {
    name: String,
    allowed_children: Vec<String>,
    require_non_empty: bool,
}

impl NodeSpec {
    /// Defines node type `name` permitting `allowed_children` (and optionally requiring ≥1 child).
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        allowed_children: &[&str],
        require_non_empty: bool,
    ) -> Self {
        Self {
            name: name.into(),
            allowed_children: allowed_children.iter().map(|s| (*s).to_string()).collect(),
            require_non_empty,
        }
    }
}

/// Declarative rich-document schema validating node hierarchy invariants on creation.
#[derive(Debug, Default, Clone)]
pub struct RichSchema {
    specs: HashMap<String, NodeSpec>,
}

impl RichSchema {
    /// Creates an empty rich-document schema.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a [`NodeSpec`].
    pub fn define_node(&mut self, spec: NodeSpec) {
        self.specs.insert(spec.name.clone(), spec);
    }

    /// Validates that `kind` may contain `children` under this schema.
    ///
    /// # Errors
    /// Returns [`SchemaError`] on unknown node types, disallowed children, or empty required content.
    pub fn validate(&self, kind: &str, children: &[Arc<RichNode>]) -> Result<(), SchemaError> {
        let spec = self
            .specs
            .get(kind)
            .ok_or_else(|| SchemaError::UnknownNodeType(kind.to_string()))?;
        if spec.require_non_empty && children.is_empty() {
            return Err(SchemaError::EmptyRequiredContent {
                parent: kind.to_string(),
            });
        }
        for child in children {
            if !spec.allowed_children.iter().any(|c| c == &child.kind) {
                return Err(SchemaError::InvalidChild {
                    parent: kind.to_string(),
                    child: child.kind.clone(),
                });
            }
        }
        Ok(())
    }
}

/// Immutable structurally shared rich-document tree node (`Arc<RichNode>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RichNode {
    kind: String,
    text: Option<String>,
    children: Vec<Arc<RichNode>>,
}

impl RichNode {
    /// Creates a leaf text node (`kind = "text"`).
    #[must_use]
    pub fn text(content: impl Into<String>) -> Arc<Self> {
        Arc::new(Self {
            kind: String::from("text"),
            text: Some(content.into()),
            children: Vec::new(),
        })
    }

    /// Constructs a validated node checked immediately against `schema`.
    ///
    /// # Errors
    /// Returns [`SchemaError`] if `kind` or any child violates `schema`.
    pub fn create_checked(
        schema: &RichSchema,
        kind: impl Into<String>,
        children: Vec<Arc<Self>>,
    ) -> Result<Arc<Self>, SchemaError> {
        let kind = kind.into();
        schema.validate(&kind, &children)?;
        Ok(Arc::new(Self {
            kind,
            text: None,
            children,
        }))
    }

    /// Declared schema node type name.
    #[must_use]
    pub fn kind(&self) -> &str {
        &self.kind
    }

    /// Leaf text content, if this is a text node.
    #[must_use]
    pub fn text_content(&self) -> Option<&str> {
        self.text.as_deref()
    }

    /// Structurally shared child nodes.
    #[must_use]
    pub fn children(&self) -> &[Arc<Self>] {
        &self.children
    }
}

/// Position transform produced by a single [`RichStep`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepMap {
    from: usize,
    old_size: usize,
    new_size: usize,
}

impl StepMap {
    /// Maps a document position `pos` forward through this step.
    #[must_use]
    pub fn map_pos(self, pos: usize) -> usize {
        if pos < self.from {
            pos
        } else if pos <= self.from + self.old_size {
            self.from + self.new_size
        } else {
            pos - self.old_size + self.new_size
        }
    }
}

/// Reversible, JSON-serializable structural/text edit step supporting undo, mapping, and rebase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RichStep {
    from: usize,
    to: usize,
    inserted: String,
}

impl RichStep {
    /// Creates a replace-text step covering `[from, to)` with `inserted`.
    #[must_use]
    pub fn replace_text(from: usize, to: usize, inserted: impl Into<String>) -> Self {
        let (a, b) = if from <= to { (from, to) } else { (to, from) };
        Self {
            from: a,
            to: b,
            inserted: inserted.into(),
        }
    }

    /// Start offset.
    #[must_use]
    pub const fn from(&self) -> usize {
        self.from
    }

    /// End offset.
    #[must_use]
    pub const fn to(&self) -> usize {
        self.to
    }

    /// Inserted text payload.
    #[must_use]
    pub fn inserted(&self) -> &str {
        &self.inserted
    }

    /// Produces the [`StepMap`] describing how this step shifts subsequent positions.
    #[must_use]
    pub fn step_map(&self) -> StepMap {
        StepMap {
            from: self.from,
            old_size: self.to.saturating_sub(self.from),
            new_size: self.inserted.len(),
        }
    }

    /// Computes the exact inverse step given the replaced `deleted_slice`.
    #[must_use]
    pub fn invert(&self, deleted_slice: &str) -> Self {
        Self {
            from: self.from,
            to: self.from + self.inserted.len(),
            inserted: deleted_slice.to_string(),
        }
    }

    /// Serializes this step into a compact JSON protocol object.
    #[must_use]
    pub fn to_json(&self) -> String {
        let escaped = self
            .inserted
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n");
        format!(
            "{{\"stepType\":\"replace\",\"from\":{},\"to\":{},\"inserted\":\"{}\"}}",
            self.from, self.to, escaped
        )
    }

    /// Parses a JSON step payload created by [`Self::to_json`].
    ///
    /// # Errors
    /// Returns [`SchemaError::InvalidStepJson`] if required fields are absent or malformed.
    pub fn from_json(json: &str) -> Result<Self, SchemaError> {
        let from = extract_usize_field(json, "\"from\":")
            .ok_or_else(|| SchemaError::InvalidStepJson(String::from("missing `from`")))?;
        let to = extract_usize_field(json, "\"to\":")
            .ok_or_else(|| SchemaError::InvalidStepJson(String::from("missing `to`")))?;
        let inserted = extract_string_field(json, "\"inserted\":\"")
            .ok_or_else(|| SchemaError::InvalidStepJson(String::from("missing `inserted`")))?;
        Ok(Self::replace_text(from, to, inserted))
    }
}

/// Maps local unconfirmed steps over remote confirmed steps for collaborative OT/rebase.
#[must_use]
pub fn rebase_steps(local_steps: &[RichStep], remote_steps: &[RichStep]) -> Vec<RichStep> {
    let maps: Vec<StepMap> = remote_steps.iter().map(RichStep::step_map).collect();
    local_steps
        .iter()
        .map(|step| {
            let mut from = step.from;
            let mut to = step.to;
            for m in &maps {
                from = m.map_pos(from);
                to = m.map_pos(to);
            }
            RichStep::replace_text(from, to, step.inserted.clone())
        })
        .collect()
}

/// Non-document decoration range (collab cursor, search hit, widget anchor) that maps across edits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RichDecoration {
    from: usize,
    to: usize,
    tag: String,
}

impl RichDecoration {
    /// Creates a decoration covering `[from, to)`.
    #[must_use]
    pub fn new(from: usize, to: usize, tag: impl Into<String>) -> Self {
        Self {
            from,
            to,
            tag: tag.into(),
        }
    }

    /// Maps this decoration forward through `map`.
    #[must_use]
    pub fn map(&self, map: &StepMap) -> Self {
        Self {
            from: map.map_pos(self.from),
            to: map.map_pos(self.to),
            tag: self.tag.clone(),
        }
    }

    /// Start offset.
    #[must_use]
    pub const fn from(&self) -> usize {
        self.from
    }

    /// End offset.
    #[must_use]
    pub const fn to(&self) -> usize {
        self.to
    }

    /// Decoration semantic tag.
    #[must_use]
    pub fn tag(&self) -> &str {
        &self.tag
    }
}

fn extract_usize_field(json: &str, key: &str) -> Option<usize> {
    let start = json.find(key)? + key.len();
    let rest = &json[start..];
    let digits: String = rest
        .chars()
        .skip_while(|c| c.is_whitespace())
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

fn extract_string_field(json: &str, key: &str) -> Option<String> {
    let start = json.find(key)? + key.len();
    let mut out = String::new();
    let mut chars = json[start..].chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                other => out.push(other),
            },
            '"' => return Some(out),
            other => out.push(other),
        }
    }
    None
}
