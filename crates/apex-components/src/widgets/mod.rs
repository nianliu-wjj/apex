//! Production widget catalog organized strictly into Base (state/behavior) + Recipe (visuals).

mod agenda;
pub mod shadcn_combo;
pub mod shadcn_structural;
pub use agenda::{AgendaEntry, AgendaEvent, AgendaView};
pub use shadcn_combo::{
    CommandPaletteEntry, CommandPaletteNestedState, CommandPalettePage, DropdownMenuNode,
    NavigationMenuItem, command_palette_nested, dropdown_menu_tree_view, navigation_menu_view,
};
pub(crate) mod animated_container;
pub use animated_container::AnimatedContainer;
pub(crate) mod animated_layout;
pub use animated_layout::AnimatedLayout;
mod cell_grid;
pub use cell_grid::CellGrid;
pub mod catalog_v2;
pub(crate) mod code_editor;
pub use code_editor::{CodeEditor, CodeEditorStatus};
mod date_time;
mod dock;
pub use dock::DockView;
pub mod display;
pub mod inputs;
mod large_code_editor;
pub use large_code_editor::LargeCodeEditor;
pub mod layout;
pub mod mask;
pub use mask::{
    CharClass, MaskSpec, MaskToken, MaskedInputState, masked_input_view,
    masked_input_view_interactive,
};
pub mod media;
pub use media::{
    AsyncImageState, animated_image_from_bytes, animated_image_view, async_image_view, image_view,
    image_view_cached,
};
pub mod mindmap;
pub use mindmap::{MindMapViewState, mindmap_view};
pub mod navigation;
pub(crate) mod number_animation;
pub use number_animation::NumberAnimation;
pub(crate) mod particle_system;
#[doc(hidden)]
pub use number_animation::sample_number;
pub use particle_system::{ParticleEmitter, ParticleSystem};
pub mod p0_views;
pub mod p1_layout_inputs;
pub mod p2_data_feedback_media;
pub use p0_views::{
    ChartKind, ChartViewModel, FieldsetProps, FindMatch, FindModel, InputGroupProps,
    MarkdownViewModel, MultiSelectModel, MultiSelectOption, TerminalLineSnapshot,
    TerminalViewModel, chart_view, decorator, dyn_container, dyn_stack, dyn_view, fieldset,
    find_bar_view, find_bar_view_interactive, form_view, input_group, markdown_view,
    multi_select_combobox_view, stem, terminal_view, validate_and_first_invalid_field,
    value_container,
};
pub use p1_layout_inputs::{
    AttachSide, AttachSpec, AttachmentEntry, AttachmentStatus, AutoSuggestModel, DecimalInputModel,
    ExpanderModel, FileDropZoneModel, HsvColor, HsvColorPickerModel, LayerShellLayer,
    MenuButtonItem, MenuButtonModel, NavigationRoute, NavigationStackModel, NumberFormat,
    QuestionKind, QuestionStep, QuestionnaireModel, ShortcutRecorderModel, StatusBarSlots,
    SuggestStatus, TokenFieldModel, WindowBackdropCapability, WindowResizeEdge, anchored_view,
    attach_rect, attach_view, auto_suggest_box_view, container_query_view, decimal_input_view,
    deferred_view, expander_view, file_drop_zone_view, hsv_color_picker_view, menu_button_view,
    navigation_stack_view, questionnaire_view, questionnaire_view_interactive, scroll_bar_view,
    shortcut_recorder_view, status_bar_view, token_field_view, uniform_list_view, window_drag_area,
    window_resize_area,
};
pub use p2_data_feedback_media::{
    AvatarCropState, ChatListModel, ChatMessage, DataGridToolbarState, DataListModel, DataSource,
    DialogResult, FileEntry, FileListModel, FileSortColumn, FlipViewModel, FlyoutModel,
    GifPlayerModel, HistoryControls, InfoBadgeKind, MeterSpec, OutlineItem, OutlineModel,
    PipsPagerModel, ProgressRing, PromptComposerModel, ReorderModel, ScrollAnnotation, SidebarItem,
    SidebarModel, TeachingTipModel, TeachingTipStep, ThoughtChainStep, ThoughtStepStatus,
    VideoPlayerModel, annotated_scroll_bar_view, avatar_editor_view, chat_list_view,
    command_bar_flyout_view, content_dialog_view, data_grid_toolbar_view, file_list_view,
    flip_view, flyout_view, gif_player_view, history_buttons, hover_card_view, info_badge_view,
    meter_view, outline_view, particle_view, pips_pager_view, preview_card_view,
    progress_ring_view, prompt_composer_view, reorder_list_view, shimmer_view, sidebar_view,
    spatial_view, teaching_tip_view, thought_chain_view, video_player_view,
};
pub mod primitives_v2;
mod qr_code;
pub use qr_code::{
    QrCodeCorrection, QrCodeError, QrCodeModel, QrCodeRenderOptions, qr_code_view,
    qr_code_view_with_options,
};
mod search;
pub(crate) mod shared_element;
pub use shared_element::SharedElement;
mod spatial_scene;
pub use spatial_scene::SpatialScene;
mod splash;
pub use splash::{SplashEvent, SplashScreen};
mod surface;
pub use surface::Surface;
pub mod views_v2;
pub(crate) mod watermark;
pub use watermark::{
    WatermarkSpec, WatermarkTextAlign, watermark_view, watermark_view_with_content,
};
pub mod window;

use apex_core::Rgba;

use crate::{ColorToken, Density, UiConfig};

/// Shared interactive state tracked by widget bases and consumed by recipes.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct BaseState {
    hovered: bool,
    pressed: bool,
    focused: bool,
    disabled: bool,
    selected: bool,
    loading: bool,
    invalid: bool,
}

impl BaseState {
    /// Creates a default idle state.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            hovered: false,
            pressed: false,
            focused: false,
            disabled: false,
            selected: false,
            loading: false,
            invalid: false,
        }
    }

    /// Sets hovered state.
    #[must_use]
    pub const fn with_hovered(mut self, hovered: bool) -> Self {
        self.hovered = hovered;
        self
    }

    /// Sets pressed state.
    #[must_use]
    pub const fn with_pressed(mut self, pressed: bool) -> Self {
        self.pressed = pressed;
        self
    }

    /// Sets focused state.
    #[must_use]
    pub const fn with_focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// Sets disabled state.
    #[must_use]
    pub const fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets selected state.
    #[must_use]
    pub const fn with_selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Sets loading state.
    #[must_use]
    pub const fn with_loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Sets invalid/error state.
    #[must_use]
    pub const fn with_invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Returns whether hovered.
    #[must_use]
    pub const fn is_hovered(self) -> bool {
        self.hovered
    }

    /// Returns whether pressed.
    #[must_use]
    pub const fn is_pressed(self) -> bool {
        self.pressed
    }

    /// Returns whether focused.
    #[must_use]
    pub const fn is_focused(self) -> bool {
        self.focused
    }

    /// Returns whether disabled.
    #[must_use]
    pub const fn is_disabled(self) -> bool {
        self.disabled
    }

    /// Returns whether selected.
    #[must_use]
    pub const fn is_selected(self) -> bool {
        self.selected
    }

    /// Returns whether loading.
    #[must_use]
    pub const fn is_loading(self) -> bool {
        self.loading
    }

    /// Returns whether invalid.
    #[must_use]
    pub const fn is_invalid(self) -> bool {
        self.invalid
    }
}

/// Visual emphasis variant shared across buttons, badges, alerts, and indicators.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    /// Primary brand emphasis.
    #[default]
    Primary,
    /// Secondary neutral surface.
    Secondary,
    /// Minimal chrome ghost style.
    Ghost,
    /// Positive / completed semantic accent.
    Success,
    /// Cautionary semantic accent.
    Warning,
    /// Destructive / error semantic accent.
    Danger,
}

/// Standard control size tiers scaled by active [`Density`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum WidgetSize {
    /// Compact small control.
    Sm,
    /// Standard medium control.
    #[default]
    Md,
    /// Prominent large control.
    Lg,
}

impl WidgetSize {
    /// Resolves control padding in logical pixels under `density`.
    #[must_use]
    pub fn padding(self, density: Density) -> f32 {
        let base = match self {
            Self::Sm => 4.0,
            Self::Md => 8.0,
            Self::Lg => 12.0,
        };
        base * density.scale()
    }

    /// Resolves typography size in logical pixels.
    #[must_use]
    pub const fn font_size(self) -> f32 {
        match self {
            Self::Sm => 13.0,
            Self::Md => 15.0,
            Self::Lg => 18.0,
        }
    }
}

/// Resolved visual recipe colors for a widget instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedRecipe {
    background: Rgba,
    foreground: Rgba,
    radius: u16,
}

impl ResolvedRecipe {
    /// Resolves surface and ink colors from `config`, `variant`, and interactive `state`.
    #[must_use]
    pub fn resolve(config: &UiConfig, variant: Variant, state: BaseState) -> Self {
        let theme = config.theme();
        let (bg, fg) = Self::palette(variant, state);
        Self {
            background: theme.color(bg).into(),
            foreground: theme.color(fg).into(),
            radius: config.tokens().radius_md() as u16,
        }
    }

    pub(crate) fn palette(variant: Variant, state: BaseState) -> (ColorToken, ColorToken) {
        use ColorToken::*;
        if state.is_disabled() || state.is_loading() {
            return (Disabled, OnDisabled);
        }
        if state.is_invalid() {
            return (Danger, DestructiveForeground);
        }
        let interaction = match variant {
            Variant::Primary => (Action, Hover, Pressed, OnAction),
            Variant::Secondary => (Subtle, SubtleHover, SubtlePressed, SecondaryForeground),
            Variant::Ghost => (Canvas, SubtleHover, SubtlePressed, Text),
            Variant::Success => return (Success, OnAction),
            Variant::Warning => return (Warning, OnAction),
            Variant::Danger => return (Danger, DestructiveForeground),
        };
        let (rest, hover, pressed, ink) = interaction;
        if state.is_pressed() {
            (pressed, ink)
        } else if state.is_hovered() {
            (hover, ink)
        } else if state.is_selected() {
            (Selected, OnSelected)
        } else {
            (rest, ink)
        }
    }

    /// Returns the resolved background RGBA color.
    #[must_use]
    pub const fn background(self) -> Rgba {
        self.background
    }

    /// Returns the resolved foreground RGBA color.
    #[must_use]
    pub const fn foreground(self) -> Rgba {
        self.foreground
    }

    /// Returns the resolved corner radius in logical pixels.
    #[must_use]
    pub const fn radius(self) -> f32 {
        self.radius as f32
    }
}

pub use date_time::{DateTimeFormat, DateTimePickerModel, DateTimeValue, date_time_picker_view};
pub use display::{
    Shimmer, Thing, alert, avatar, badge, chip, empty_state, icon, image_box, kbd, key_value,
    list_item, progress, skeleton, spinner, text_view,
};
pub use inputs::{
    AccordionItem, AccordionModel, CalendarDate, CalendarModel, CheckboxModel, ColorPickerModel,
    ComboboxModel, DatePickerModel, IconButtonLabelError, IconButtonShape, NumberInputModel,
    PasswordBoxModel, RadioGroupModel, RangeSliderModel, SelectModel, SelectOption, SliderModel,
    SwitchModel, TabItem, TabsModel, TextareaModel, ToggleModel, accordion_view, button_view,
    calendar_view, checkbox_view, collapsible_view, color_picker_view, combobox_view,
    date_picker_view, icon_button_view, number_input_view, password_box_view, radio_group_view,
    range_slider_view, select_view, slider_view, switch_view, tabs_view, textarea_view,
    toggle_view,
};
pub use layout::{
    PanelModel, ResizableModel, ToastItem, ToastState, alert_dialog_view, available_width,
    backdrop, breadcrumb, card, container, context_menu_view, custom_view, dialog_view, divider,
    drawer_view, dropdown_menu_view, flow, grid, list_view, menu_bar_view, pagination, panel_view,
    popover_view, resizable_view, separator, sheet_view, spacer, toast_host, toast_view, toolbar,
    tooltip_view,
};
pub use search::{SearchBoxEvent, SearchBoxModel, search_box_view};

pub use shadcn_structural::{
    ToggleGroupMode, ToggleItem, apply_toggle, aspect_ratio_view, label_section_view, label_view,
    toggle_group_view,
};
