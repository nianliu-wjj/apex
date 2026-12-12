//! Complete pure-Rust CSS engine for Apex: selectors & combinators, W3C specificity/cascade,
//! custom CSS properties (`--var` / `var()`), `@media` responsive/theme/reduced-motion queries,
//! `@keyframes` CSS animations, and `ComputedStyle::apply_to(Element)`.

mod animation;
mod less;
mod less_ext;
mod media;
mod runtime;
mod selector;
mod stylesheet;
mod utility_engine;

pub use animation::{AnimationDirection, CssAnimationSpec, KeyframeStop, KeyframesRule};
pub use less::{
    ContainerQueryRule, CssLayerOrder, LessCompileOutput, LessCompiler, LessDependencyGraph,
    LessError, SourceMapEntry, SubpartStyleRule,
};
pub use media::{ColorScheme, MediaCondition, MediaEnv, MediaQuery};
pub use runtime::{ResolvedRuntimeStyle, StyleEngine, StyleReason, compile_scss};
pub use selector::{
    AttrMatcher, AttrOp, Combinator, CompoundSelector, FunctionalPseudo, PseudoClass, Selector,
    Specificity, StyleNode,
};
pub use stylesheet::{ComputedStyle, CssError, CssValue, Declaration, StyleRule, StyleSheet};
pub use utility_engine::{
    BreakpointTable, Candidate, ContainerSizeTable, DesignSystem, EffectsTokens, ProseSize,
    RadiiScale, ResolvedUtilityStyle, ShadowLayer, SpacingScale, StyleLayer, StylePreset,
    StyleState, TAILWIND_COLOR_FAMILIES, TAILWIND_COLOR_SHADES, TypeScale, TypeScaleEntry,
    TypographyPreset, UtilityCompiler, property_order_rank, resolve_shadow_preset,
    resolve_tailwind_color,
};
