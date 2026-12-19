//! Tab 2: Interactive component catalog and FormModel validation showcase.

use apex::components::widgets::{
    AccordionItem, AccordionModel, BaseState, CheckboxModel, NumberInputModel, SliderModel,
    SwitchModel, Variant, WidgetSize, accordion_view, alert, badge, button_view, card,
    checkbox_view, flow, kbd, number_input_view, progress, slider_view, switch_view,
};
use apex::components::{ColorToken, Element, UiConfig};

use crate::state::WorkbenchState;

/// Renders the Component Lab tab inside a bounded scrolling container.
pub fn render_component_lab(
    state: &WorkbenchState,
    config: &UiConfig,
    viewport_height: f32,
) -> Element {
    let auto_sync = state.auto_sync();
    let verbose = state.verbose_hints();
    let slider_val = state.slider_value();
    let email = state.email_input();
    let (email_valid, email_msg) = state.email_feedback();
    let open_idx = state.accordion_open();

    let state_switch = state.clone();
    let state_check = state.clone();
    let state_s_dec = state.clone();
    let state_s_inc = state.clone();
    let state_n_dec = state.clone();
    let state_n_inc = state.clone();
    let state_email_change = state.clone();
    let state_email_submit = state.clone();
    let state_acc = state.clone();

    let slider_model = SliderModel::new(0.0, 100.0, 4.0, slider_val);
    let number_model = NumberInputModel::new(0.0, 100.0, 4.0, slider_val);

    let controls_card = card(
        "交互控件套件（Base + Recipe）",
        Element::column([
            flow(
                [
                    switch_view(
                        "自动同步",
                        SwitchModel::new(auto_sync),
                        config,
                        move || state_switch.toggle_auto_sync(),
                    )
                    .key("lab-switch"),
                    checkbox_view(
                        "显示详细遥测提示",
                        CheckboxModel::new(verbose),
                        config,
                        move || state_check.toggle_verbose_hints(),
                    )
                    .key("lab-checkbox"),
                    badge(
                        if auto_sync { "已启用" } else { "已暂停" },
                        if auto_sync {
                            Variant::Success
                        } else {
                            Variant::Secondary
                        },
                        config,
                    ),
                    kbd("Tab 切换焦点", config),
                ],
                8.0,
            ),
            flow(
                [
                    slider_view(
                        "负载阈值",
                        slider_model,
                        config,
                        move || state_s_dec.adjust_slider_value(-4.0),
                        move || state_s_inc.adjust_slider_value(4.0),
                    ),
                    number_input_view(
                        "数值微调",
                        number_model,
                        config,
                        move || state_n_dec.adjust_slider_value(-4.0),
                        move || state_n_inc.adjust_slider_value(4.0),
                    ),
                ],
                12.0,
            ),
            Element::row([
                Element::text(format!("进度联动 {:.0}%", slider_val))
                    .font_size(12.0)
                    .foreground_token(ColorToken::Text),
                progress((slider_val / 100.0) as f32, 280.0, 10.0, config),
            ])
            .gap(10.0),
        ])
        .gap(10.0),
        None,
        config,
    );

    let form_card = card(
        "受控文本输入与 FormModel 实时校验",
        Element::column([
            Element::row([
                Element::text_input("通知邮箱", email, move |next| {
                    state_email_change.set_email_input(next);
                })
                .key("lab-email-input"),
                button_view(
                    "校验并提交",
                    Variant::Primary,
                    WidgetSize::Md,
                    BaseState::new(),
                    config,
                    move || state_email_submit.submit_email(),
                )
                .key("lab-email-submit"),
            ])
            .gap(8.0),
            alert(
                if email_valid {
                    "校验状态：正常"
                } else {
                    "校验状态：错误"
                },
                email_msg,
                if email_valid {
                    Variant::Success
                } else {
                    Variant::Danger
                },
                config,
            ),
        ])
        .gap(8.0),
        None,
        config,
    );

    let accordion_model = AccordionModel::new(
        vec![
            AccordionItem::new(
                "事件驱动与零空闲提交架构",
                "Apex 默认使用 ControlFlow::Wait，在无动画且无用户输入时保持 0 帧提交；切至「空闲零提交」模式可在底部栏直接验证。",
                open_idx == 0,
            ),
            AccordionItem::new(
                "120–180Hz FramePacer 无漂移帧调度",
                "持续刷新模式下由 FramePacer 按固定时间步进追赶，并结合显示器刷新率与 VSync 自动封顶，实时汇总 Avg / P50 / P95 / P99 / Max 帧耗时。",
                open_idx == 1,
            ),
            AccordionItem::new(
                "Retained Scene 与安全零 unsafe 约束",
                "整个工作区开启 unsafe_code = forbid 与零 pub 字段门禁，所有日志均通过 apex-log 结构化记录。",
                open_idx == 2,
            ),
        ],
        false,
    );

    let docs_card = card(
        "框架特性速览（Accordion）",
        accordion_view(&accordion_model, config, move |idx| {
            state_acc.set_accordion_open(idx);
        }),
        None,
        config,
    );

    let content = Element::column([controls_card, form_card, docs_card])
        .gap(10.0)
        .padding(8.0);

    Element::scroll([content])
        .height(viewport_height.max(160.0))
        .scrollbar(true)
        .keyboard_scroll(true)
        .radius(config.tokens().radius_lg())
        .background_token(ColorToken::Canvas)
}
