use std::rc::Rc;

use apex::layout::style::{AlignItems, JustifyContent};
use apex::layout::style_helpers::percent;
use apex::reactive::{Reactive, Signal};

use crate::components::focus::Modal;
use crate::components::{AccessibilityState, ColorToken, Element, Role, UiConfig};

use super::display::progress;

/// The one terminal event emitted when a startup splash closes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplashEvent {
    /// The user skipped the splash without waiting for startup work.
    Skip,
    /// Startup completed or the host ended the splash (for example, at the reveal deadline).
    Finish,
}

/// A one-shot, reactive startup screen mounted over retained application content.
#[derive(Clone)]
pub struct SplashScreen {
    title: Rc<str>,
    subtitle: Rc<str>,
    progress: Signal<Option<f32>>,
    skippable: bool,
    on_event: Rc<dyn Fn(SplashEvent)>,
}

impl SplashScreen {
    /// Creates a visible splash with zero progress on the application's reactive graph.
    pub fn new(
        graph: &Reactive,
        title: impl Into<Rc<str>>,
        subtitle: impl Into<Rc<str>>,
        skippable: bool,
        on_event: impl Fn(SplashEvent) + 'static,
    ) -> Self {
        Self {
            title: title.into(),
            subtitle: subtitle.into(),
            progress: graph.signal(Some(0.0)),
            skippable,
            on_event: Rc::new(on_event),
        }
    }

    /// Returns the current fraction, or `None` once the splash closes.
    #[must_use]
    pub fn progress(&self) -> Option<f32> {
        self.progress.get()
    }

    /// Sets startup progress. Negative values clamp to zero; finite values at or above one
    /// finish the splash. Non-finite samples and updates after closure have no effect.
    pub fn set_progress(&self, progress: f32) {
        if !progress.is_finite() {
            return;
        }
        if progress >= 1.0 {
            self.finish();
        } else if self.progress().is_some() {
            self.progress.set(Some(progress.max(0.0)));
        }
    }

    /// Closes the splash and delivers `Finish` once. Returns whether it was still visible.
    pub fn finish(&self) -> bool {
        self.close(SplashEvent::Finish)
    }

    fn close(&self, event: SplashEvent) -> bool {
        if self.progress().is_none() {
            return false;
        }
        self.progress.set(None);
        (self.on_event)(event);
        true
    }

    /// Composes one startup splash above the window content. Build inside the window's
    /// reactive view; the content keeps its identity across progress updates and reveal.
    /// The modal owns focus while visible; Enter, Space and Escape skip only if permitted.
    pub fn view(&self, content: Element, config: &UiConfig) -> Element {
        let mut root = Element::stack(
            std::iter::once(content)
                .chain(self.progress().map(|fraction| self.modal(fraction, config))),
        );
        root.style.size.width = percent(1.0);
        root.style.size.height = percent(1.0);
        root
    }

    fn modal(&self, fraction: f32, config: &UiConfig) -> Element {
        let title = Element::text(Rc::clone(&self.title))
            .with_role(Role::Heading)
            .font_size(24.0);
        let subtitle =
            (!self.subtitle.is_empty()).then(|| Element::text(Rc::clone(&self.subtitle)));
        let meter = Element::column([
            Element::text(format!("Loading {:.0}%", (fraction * 100.0).floor()))
                .with_role(Role::ProgressBar)
                .accessibility_state(AccessibilityState::Range {
                    min: 0.0,
                    max: 1.0,
                    value: f64::from(fraction),
                }),
            progress(fraction, 180.0, 6.0, config),
        ])
        .gap(6.0);
        let dismiss: Option<Rc<dyn Fn() -> bool>> = self.skippable.then(|| {
            let model = self.clone();
            Rc::new(move || model.close(SplashEvent::Skip)) as Rc<dyn Fn() -> bool>
        });
        let skip = dismiss.as_ref().map(|dismiss| {
            let dismiss = Rc::clone(dismiss);
            Element::button("Skip", move || {
                dismiss();
            })
        });
        let mut modal = Element::column(
            [title]
                .into_iter()
                .chain(subtitle)
                .chain([meter])
                .chain(skip),
        )
        .gap(12.0)
        .clip(true)
        .with_role(Role::Dialog)
        .background_token(ColorToken::Canvas)
        .theme(config.theme());
        modal.style.align_items = AlignItems::CENTER;
        modal.style.justify_content = JustifyContent::CENTER;
        modal.modal = Some(Box::new(Modal {
            title: Rc::clone(&self.title),
            dismiss,
        }));
        modal
    }
}
