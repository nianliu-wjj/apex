//! Platform smoke example (`docs/PLATFORM_SMOKE.md`): Settings panel with controlled email
//! input, real-time validation error feedback, and live light/dark theme toggle.

use apex::components::{
    ColorToken, Element, FieldRule, FieldState, FormModel, Theme, ValidationIssue,
    ValidationTrigger,
};
use apex::core::{Color, PhysicalSize};
use apex::reactive::Reactive;
use apex::runtime::{Backend, HeadlessWindow, ViewHost, WindowOptions, run_view};

fn validate_email(email: &str) -> Option<String> {
    let reactive = Reactive::default();
    let mut form = FormModel::new();
    let mut field = FieldState::new(&reactive, "email", email);
    field.add_rule(FieldRule::new(ValidationTrigger::Submit, |value| {
        if value.trim().is_empty() {
            Err(ValidationIssue::error("Email is required"))
        } else {
            Ok(())
        }
    }));
    field.add_rule(FieldRule::new(ValidationTrigger::Submit, |value| {
        if value.contains('@') && value.contains('.') {
            Ok(())
        } else {
            Err(ValidationIssue::error("Must be a valid email address"))
        }
    }));
    form.register(field);
    let report = form.validate_all();
    report
        .errors()
        .get("email")
        .and_then(|errs| errs.first().cloned())
}

fn main() -> anyhow::Result<()> {
    let headless = std::env::args().any(|a| a == "--headless");
    let software = std::env::args().any(|a| a == "--software");

    let graph = Reactive::default();
    let email = graph.signal(String::from("invalid-email"));
    let dark_mode = graph.signal(true);
    let message = graph.signal(String::from("Edit preferences and click Save"));

    let host = ViewHost::new(graph, move || {
        let current_email = email.get();
        let is_dark = dark_mode.get();
        let feedback = message.get();
        let theme = if is_dark { Theme::DARK } else { Theme::LIGHT };

        let email_for_input = email.clone();
        let dark_for_toggle = dark_mode.clone();
        let email_for_save = email.clone();
        let msg_for_save = message.clone();

        Element::column([
            Element::text("Apex Settings Panel")
                .font_size(20.0)
                .foreground_token(ColorToken::Action),
            Element::text("Notification Email").foreground_token(ColorToken::Text),
            Element::text_input("Notification Email", current_email, move |next| {
                email_for_input.set(next);
            })
            .key("email-field"),
            Element::row([
                Element::button(
                    if is_dark {
                        "Theme: Dark (Switch)"
                    } else {
                        "Theme: Light (Switch)"
                    },
                    move || {
                        dark_for_toggle.set(!is_dark);
                    },
                )
                .key("theme-toggle"),
                Element::button("Save Settings", move || {
                    let value = email_for_save.get();
                    let next_msg = match validate_email(&value) {
                        Some(err) => format!("Error: {err}"),
                        None => format!("Saved settings for {value}"),
                    };
                    msg_for_save.set(next_msg);
                })
                .key("save-settings"),
            ])
            .gap(10.0),
            Element::text(feedback).foreground_token(ColorToken::Text),
        ])
        .padding(20.0)
        .gap(12.0)
        .background_token(ColorToken::Canvas)
        .theme(theme)
    });

    if headless {
        assert!(validate_email("bad-email").is_some());
        assert!(validate_email("dev@apex.local").is_none());
        let size = PhysicalSize::new(640, 400);
        let mut host = host;
        let mut win = HeadlessWindow::new(size, Color::rgb(18, 20, 26));
        win.update_scene(|scene| host.sync(scene, size, 1.0))?;
        assert!(win.render()?);
        let summary = format!(
            "{{\"example\":\"settings_panel\",\"size\":\"{}x{}\",\"frames\":1,\"status\":\"ok\"}}\n",
            size.width(),
            size.height()
        );
        let _ = std::io::Write::write_all(&mut std::io::stdout(), summary.as_bytes());
        return Ok(());
    }

    let backend = if software {
        Backend::Software
    } else if std::env::args().any(|a| a == "--gpu") {
        Backend::Gpu
    } else {
        Backend::Auto
    };
    run_view(
        WindowOptions::new("Apex Settings Panel", 640, 400),
        backend,
        Color::rgb(18, 20, 26),
        host,
    )
    .map_err(|e| anyhow::anyhow!("{e:#}"))?;
    Ok(())
}
