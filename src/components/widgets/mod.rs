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
pub mod typeahead;
pub use typeahead::{DEFAULT_TYPEAHEAD_TIMEOUT_MS, ListTypeahead};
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
mod base;
pub mod window;

pub use base::{BaseState, ResolvedRecipe, Variant, WidgetSize};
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
