//! A named native child with an Apex fallback and responsive layout.

#[cfg(windows)]
mod demo {
    use apex::runtime::{
        Backend, Color, Element, NativeView, NativeViewStatus, Reactive, Signal, Ui, ViewHost,
        ViewObserver, Window, WindowOptions, WindowsWebView, run_view_with_observer,
    };
    use std::time::Instant;

    pub fn run() -> anyhow::Result<()> {
        let fail = std::env::args().any(|arg| arg == "--fail-adapter");
        let backend = if std::env::args().any(|arg| arg == "--gpu") {
            Backend::Gpu
        } else {
            Backend::Software
        };
        let graph = Reactive::default();
        let view = NativeView::new(&graph, "preview", "Preview", [224.0, 88.0]);
        let layout = graph.signal((true, 12.0));
        let adapter = view.host(move |window| {
            if fail {
                return Err(wry::Error::UnsupportedWindowHandle);
            }
            WindowsWebView::new(
                window,
                r#"<!doctype html><meta charset="utf-8"><title>Native preview</title>
                <label>Native preview <input value="WebView2"></label>"#,
            )
        });
        let host = ViewHost::new(graph, {
            let view = view.clone();
            let layout = layout.clone();
            move || {
                let (mounted, padding) = layout.get();
                Element::column([if mounted {
                    view.view(|| Element::text("Apex preview (native child unavailable)"))
                } else {
                    Element::text("Expand window to show preview")
                }])
                .padding(padding)
            }
        });
        let observer = Preview {
            adapter,
            view,
            layout,
            phase: "pending",
        };
        let _stats = run_view_with_observer(
            WindowOptions::new(title(observer.phase), 360, 160),
            backend,
            Color::rgb(245, 248, 252),
            host,
            observer,
        )
        .map_err(|error| anyhow::anyhow!("{error:#}"))?;
        Ok(())
    }

    fn title(phase: &str) -> String {
        format!("Apex NativeView/{}/{phase}", std::process::id())
    }

    struct Preview<O> {
        adapter: O,
        view: NativeView,
        layout: Signal<(bool, f32)>,
        phase: &'static str,
    }

    impl<O: ViewObserver> ViewObserver for Preview<O> {
        fn on_window_metrics_changed(&mut self, window: &Window, _now: Instant) -> bool {
            let width = f64::from(*window.physical_size().width()) / window.scale_factor();
            self.layout
                .set((width >= 160.0, if width >= 400.0 { 24.0 } else { 12.0 }));
            true
        }

        fn on_view_layout(&mut self, window: &Window, ui: &Ui) {
            self.adapter.on_view_layout(window, ui);
            let next = if ui.find_by_key("preview").is_none() {
                "collapsed"
            } else {
                match self.view.status() {
                    NativeViewStatus::Fallback => "fallback",
                    NativeViewStatus::Native => "native",
                    NativeViewStatus::Unavailable => "unavailable",
                }
            };
            if self.phase != next {
                self.phase = next;
                window.set_title(&title(next));
            }
        }
    }
}

#[cfg(windows)]
fn main() -> anyhow::Result<()> {
    demo::run()
}

#[cfg(not(windows))]
fn main() -> anyhow::Result<()> {
    anyhow::bail!("This example requires a Windows desktop with WebView2");
}
