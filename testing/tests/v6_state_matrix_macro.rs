//! V6 test exercising `apex_test::state_matrix!` macro over all 20 core widgets.

use apex::components::CoreWidgetKind;

apex_test::state_matrix!(
    core_twenty_widgets_state_matrix_structural_audit,
    widgets: [
        CoreWidgetKind::Button,
        CoreWidgetKind::Checkbox,
        CoreWidgetKind::Switch,
        CoreWidgetKind::Radio,
        CoreWidgetKind::Slider,
        CoreWidgetKind::TextInput,
        CoreWidgetKind::Textarea,
        CoreWidgetKind::Select,
        CoreWidgetKind::Combobox,
        CoreWidgetKind::DatePicker,
        CoreWidgetKind::Tabs,
        CoreWidgetKind::Breadcrumb,
        CoreWidgetKind::Pagination,
        CoreWidgetKind::Accordion,
        CoreWidgetKind::Card,
        CoreWidgetKind::Badge,
        CoreWidgetKind::Alert,
        CoreWidgetKind::Dialog,
        CoreWidgetKind::Toast,
        CoreWidgetKind::Tooltip,
    ]
);
