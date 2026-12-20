//! Author-facing elements and their retained scene/layout projection.

mod authoring;
mod component;
mod config;
pub mod css;
mod datagrid;
mod datagrid_edit;
mod directives;
mod dock;
mod drag;
mod edit;
mod element;
mod error;
mod focus;
mod form;
mod jalium_xaml;
pub mod locale;
mod log;
mod macros;
mod measure;
mod message;
mod node;
mod overlay;
mod paint;
mod panel;
mod pointer;
mod primitives;
mod props;
mod reconcile;
mod response;
mod rich_text;
mod scroll_anchor;
mod section_list;
mod state_matrix;
mod sticky;
mod svg_view;
mod table;
mod table_state;
mod text_input_client;
mod text_transform;
mod theme;
mod theme_dtcg;
mod theme_editor;
mod theme_import;
mod theme_transition;
mod tokens;
mod touch_select;
mod traits;
mod tree;
mod tree_view;
pub mod tw;
mod ui_event;
mod virtual_list;
mod virtual_tree;
pub mod widgets;

#[cfg(test)]
mod svg_view_tests;
#[cfg(test)]
mod tests;

pub use apex::text::{TextDecoration, TextLineHeight};
#[doc(hidden)]
pub use apex_macros::{__style, __view};
pub use apex_macros::{Props, component};
pub use authoring::{
    Binding, ContentPresenter, ControlTemplate, Property, PropertyKey, PropertySlot,
    ResourceDictionary, ResourceKey, ResourceValue, TemplatePart,
};
pub use component::{ComponentFailure, Cx, IntoView};
pub use config::{
    ComponentTextProvider, ConfigOverrides, ConfigProvider, Density, DesignTokens, Direction,
    UiConfig, UiScalePolicy,
};
pub use datagrid::{
    AggregateOp, CellDelegate, CellRoleStyle, CellSelectionRange, DataGridModel, DataGridOptions,
    DockArea, DockPanel, DockWorkspace, GroupSummary, InputMask, KeyedRow, KeystrokeValidator,
    MenuBarItem, MenuBarModel, RowSelectionMode, group_and_aggregate,
};
pub use datagrid_edit::{
    CellEditSession, DataGridKey, DataGridKeyAction, EditError, EditState, resolve_datagrid_key,
};
pub use directives::{
    ClickOutsideDirective, MousewheelDirective, NormalizedWheel, RepeatClickDirective,
    TrapFocusDirective,
};
pub use dock::{
    DockFit, DockLayoutError, DockPlacement, dock_drop_at, dock_drop_at_all_edges, dock_preview,
    layout_dock,
};
pub use drag::FileDrag;
pub use edit::TextCommand;
pub use element::{AccessibilityState, Element, Role};
pub use error::UiError;
pub use form::{
    AsyncFieldRule, FieldRule, FieldState, FormModel, FormValidationReport, ValidationIssue,
    ValidationSeverity, ValidationTrigger, form_item,
};
pub use jalium_xaml::{
    CoerceCallback, DependencyPropertyError, DependencyPropertyMetadata, ManagedPropertySlot,
    PropertyChangedCallback, PropertyInvalidation, XamlError, XamlEventBindings,
    XamlMarkupExtension, XamlNode, XamlPatchOp, apply_xaml_patch, compile_xaml_to_element,
    compile_xaml_to_element_with_events, diff_xaml_trees, parse_jalxaml,
};
pub use log::{Log, LogEntry, LogEvent, LogLevel};
pub use measure::{
    ClippedDrawList, Constraints, DrawSink, FrameLayoutIo, LayoutIo, MeasureCtx, MeasureLayoutIo,
    MeasureSize, NullDrawSink, PanelInputSnapshot, PassMeasureCache, PurityCounters,
};
pub use message::{MessageBus, MessageComponent, MessageCx, MsgButtonProps};
pub use node::{
    Dirty, NodeKind, NodeProps, NodeState, RetainedElement, RetainedNode, RetainedNodeId, StableKey,
};
pub use overlay::{
    OverlayEntry, OverlayId, OverlayKind, OverlayRequest, OverlayRoot, Placement,
    compute_overlay_rect, overlay_surface, overlay_surface_positioned,
};
pub use panel::{
    A11yBuilder, EmbeddedSlotStore, FocusMove, FocusOutcome, FocusScope, ImmediatePanel,
    PanelA11yNode, PanelCtx, PanelEvent, PanelHost, PanelImeEvent, PanelResponse, PanelUi,
    RepaintPolicy,
};
pub use pointer::{ClickTracker, PointerEvent, PointerInput, PointerSample, TouchPhase};
pub use primitives::{
    FocusRingSpec, PressOutcome, PressableState, RovingFocus, RovingOrientation, contrast_ratio,
    meets_wcag_aa, meets_wcag_aaa,
};
pub use props::{Event, Props, Slot};
pub use reconcile::{
    ReconcileError, ReconcileReport, RetainedTree, longest_increasing_subsequence,
};
pub use response::Response;
pub use rich_text::{
    ClampedTextLayout, IconDef, IconId, IconRegistry, RichTextModel, TextOverflow, TextSpan,
    ellipsis_view,
};
pub use scroll_anchor::{NodeTransform, ScrollAnchor, ScrollPhysics};
pub use section_list::{ListSection, SectionList, SectionListEvent};
pub use state_matrix::{
    CoreWidgetKind, StateMatrixAudit, StateMatrixCell, ThemePreset, WidgetStateKind,
};
pub use sticky::{StickyAxis, StickyRect, sticky_translation};
pub use svg_view::{
    ColorSourceChoice, SvgLimits, SvgOptions, VectorFrame, svg_view, svg_view_auto,
    svg_view_shared, svg_view_with_options, vector_frame_view,
};
pub use table::{ColumnResizeState, SortOrder, TableColumn, TableQuery};
pub use table_state::{HeaderSort, SelectionSource, TableSelection, TableSortState, TableState};
pub use text_input_client::{
    TextInputAdapter, TextInputClient, TextInputError, TextReplacement, Utf16Index,
};
pub use text_transform::TextTransform;
pub use theme::{
    ColorToken, Material, MaterialBackend, MaterialFidelity, MaterialTreatment, SystemPreferences,
    Theme, ThemeMetrics, ThemePriorityResolver,
};
pub use theme_dtcg::{DtcgError, ThemeRegistry};
pub use theme_editor::{ContrastIssue, PrimitiveTokens, ThemeDocument};
pub use theme_import::{AdaptiveColor, ImportedTheme, ThemeImportError, import_shadcn_theme};
pub use theme_transition::ThemeTransition;
pub use tokens::{
    BoxShadow, ControlMetrics, CubicBezier, Elevation, MotionTokens, ShadowSpec, TokenSet,
    TypeRole, TypeSpec,
};
pub use touch_select::{
    HANDLE_HIT_SLOP, HANDLE_RADIUS, TOUCH_LONG_PRESS_DELAY, TouchEditCommand, TouchHandle,
    TouchHandleGeometry, TouchSelection, touch_selection_overlay,
};
pub use traits::{
    Changeable, Disableable, ParentElement, Selectable, Sizable, WidgetSize, WidgetStateAdapter,
};
pub use tree::{ScrollStep, ScrollbarGeometry, Ui, UiStats};
pub use tree_view::{TreeView, TreeViewEvent};
pub use tw::{TailwindStyle, TwColor, scale as tw_scale};
pub use ui_event::{DispatchReport, EventCtx, EventPhase, EventSubscriptionBus, UiEvent};
pub use virtual_tree::{TreeEntry, TreeStep, VirtualTree};

pub use crate::{style, token, view};
