//! Complete pure-Rust CSS engine for Apex: selectors & combinators, W3C specificity/cascade,
//! custom CSS properties (`--var` / `var()`), `@media` responsive/theme/reduced-motion queries,
//! `@keyframes` CSS animations, and `ComputedStyle::apply_to(Element)`.

mod animation;
mod css_in_js;
mod directives_tw;
mod filter;
mod format;
mod less;
mod less_ext;
mod media;
mod patterns;
mod preflight;
mod runtime;
mod selector;
mod stylesheet;
mod transform;
mod transition;
mod utility_engine;
mod value;
mod variables;

pub use animation::{AnimationDirection, CssAnimationSpec, KeyframeStop, KeyframesRule};
pub use css_in_js::{CssInJs, CssInJsRule};
pub use directives_tw::{DiagnosticKind, DirectiveDiagnostic, TailwindDirectives};
pub use filter::{FilterOp, FilterSpec, parse_filter_utility};
pub use format::{CssFormatOptions, format_css, format_css_with_options};
pub use less::{
    ContainerQueryRule, CssLayerOrder, LessCompileOutput, LessCompiler, LessDependencyGraph,
    LessError, SourceMapEntry, SubpartStyleRule,
};
pub use less_ext::{expand_less_advanced, expand_less_with_imports};
pub use media::{ColorScheme, MediaCondition, MediaEnv, MediaQuery};
pub use patterns::{CssPattern, GALAXY_PATTERNS, PatternFamily, find_pattern, pattern_css};
pub use preflight::{PREFLIGHT_CSS, preflight_css};
pub use runtime::{ResolvedRuntimeStyle, StyleEngine, StyleReason, compile_scss};
pub use selector::{
    AttrMatcher, AttrOp, Combinator, CompoundSelector, FunctionalPseudo, PseudoClass, Selector,
    Specificity, StyleNode,
};
pub use stylesheet::{ComputedStyle, CssError, CssValue, Declaration, StyleRule, StyleSheet};
pub use transform::{AxisShift, TransformOp, TransformSpec};
pub use transition::{
    CssTransitionState, TransitionEasing, TransitionOp, TransitionSample, TransitionSpec,
    TransitionTargets, parse_transition_utility,
};
pub use utility_engine::{
    BreakpointTable, Candidate, ContainerSizeTable, DecorationKind, DesignSystem, DisplayKind,
    EffectsTokens, ProseSize, RadiiScale, ResolvedUtilityStyle, ShadowLayer, SpacingScale,
    StyleLayer, StylePreset, StyleState, TAILWIND_COLOR_FAMILIES, TAILWIND_COLOR_SHADES,
    TextAlignKind, TextTransformKind, TypeScale, TypeScaleEntry, TypographyPreset, UtilityCompiler,
    property_order_rank, resolve_shadcn_semantic_token, resolve_shadow_preset,
    resolve_tailwind_color,
};
pub use value::{CalcExpr, CssValueExpr, ResolveContext, parse_css_calc};
pub use variables::{COMPONENT_THEME_VARS, component_css_text, component_css_variables};
