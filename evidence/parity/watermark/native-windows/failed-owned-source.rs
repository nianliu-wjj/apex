//! Six official-browser reference inputs rendered by the public native Watermark.

use std::cell::{Cell, RefCell};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use apex_layout::{Size, style_helpers::percent};
use apex_runtime::{
    Backend, Bitmap, BitmapFormat, Color, Element, FocusRingSpec, FrameStats, Primitive, Reactive,
    Scene, Signal, Ui, UiConfig, ViewHost, ViewObserver, Window, WindowOptions,
    run_view_with_observer,
    widgets::{WatermarkSpec, watermark_view},
};

type Failure = Rc<RefCell<Option<String>>>;

fn fill(mut element: Element) -> Element {
    element.style.size = Size {
        width: percent(1.0),
        height: percent(1.0),
    };
    element
}

fn sample(name: &str) -> anyhow::Result<WatermarkSpec> {
    let spec = match name {
        "default" => WatermarkSpec::new("A", 0.0, 0.3),
        "rotated" => WatermarkSpec::new("CONFIDENTIAL\n\nA", -22.0, 0.12)
            .with_tile_size([180.0, 80.0])
            .with_gap([20.0, 16.0])
            .with_offset([24.0, 28.0]),
        "fractional" => WatermarkSpec::new("A", -22.0, 0.3)
            .with_tile_size([32.1, 33.2])
            .with_gap([2.2, 3.4])
            .with_offset([3.0, 8.0]),
        "gap-ink" => WatermarkSpec::new("AAAA", 0.0, 0.3)
            .with_gap([16.0, 16.0])
            .with_offset([28.0, 10.0]),
        "empty" => WatermarkSpec::default(),
        "alpha0" => WatermarkSpec::new("A", -22.0, 0.0),
        _ => anyhow::bail!("unknown frozen Watermark input"),
    };
    Ok(spec.with_font_family("Arial"))
}

struct Inspect {
    clicks: Signal<u32>,
    scale: Cell<f64>,
    output: PathBuf,
    exported: Vec<Bitmap>,
    failure: Failure,
}

impl Inspect {
    fn presented(&mut self, ui: &Ui, scene: &Scene, stats: FrameStats) -> anyhow::Result<()> {
        let mark = ui
            .find_by_key("watermark")
            .ok_or_else(|| anyhow::anyhow!("Watermark node absent"))?;
        let bounds = ui
            .bounds(mark)
            .ok_or_else(|| anyhow::anyhow!("Watermark bounds absent"))?;
        let under = ui
            .find_by_key("under")
            .ok_or_else(|| anyhow::anyhow!("underlying button absent"))?;
        let under_bounds = ui
            .bounds(under)
            .ok_or_else(|| anyhow::anyhow!("underlying button bounds absent"))?;
        let draws = scene.paint_items();
        let images: Vec<_> = draws
            .iter()
            .filter_map(|item| match item.draw() {
                Primitive::Image(image) if *item.clip() == Some(bounds) => Some(image),
                _ => None,
            })
            .collect();
        let mut atlas = String::from("null");
        if let Some(first) = images.first() {
            let bitmap = first.bitmap();
            anyhow::ensure!(
                bitmap.format() == BitmapFormat::Rgba8Srgb,
                "unexpected Watermark bitmap encoding"
            );
            // Identity is used only to avoid exporting one immutable native allocation twice.
            // The Python comparison checks actual bytes, never allocation identity.
            let index = if let Some(index) = self.exported.iter().position(|old| old == bitmap) {
                index
            } else {
                let index = self.exported.len();
                let mut file = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(self.output.join(format!("atlas-{index}.rgba")))?;
                file.write_all(bitmap.bytes())?;
                self.exported.push(bitmap.clone());
                index
            };
            let size = bitmap.size();
            atlas = format!(
                "{{\"file\":\"atlas-{index}.rgba\",\"pixels\":[{},{}],\"bytes\":{},\"format\":\"Rgba8Srgb\",\"same_native_allocation\":{}}}",
                size.width(),
                size.height(),
                bitmap.bytes().len(),
                images.iter().all(|image| image.bitmap() == bitmap),
            );
        }
        let commands = images
            .iter()
            .map(|image| {
                let tint = image.tint();
                let color = tint.color();
                format!(
                    "{{\"source\":{:?},\"destination\":{:?},\"clip\":{:?},\"tint\":[{},{},{},{}]}}",
                    image.source(),
                    image.bounds().edges(),
                    bounds.edges(),
                    color.red(),
                    color.green(),
                    color.blue(),
                    tint.alpha(),
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        writeln!(
            std::io::stdout().lock(),
            "{{\"kind\":\"presented-view\",\"scale\":{},\"bounds\":{:?},\"under_bounds\":{:?},\"role\":\"{:?}\",\"under_role\":\"{:?}\",\"atlas\":{atlas},\"commands\":[{commands}],\"clicks\":{},\"frames\":{}}}",
            self.scale.get(),
            bounds.edges(),
            under_bounds.edges(),
            ui.role(mark),
            ui.role(under),
            self.clicks.get(),
            stats.frames(),
        )?;
        Ok(())
    }
}

impl ViewObserver for Inspect {
    fn on_ready(&mut self, window: &Window) {
        self.scale.set(window.scale_factor());
    }

    fn on_window_metrics_changed(&mut self, window: &Window, _now: Instant) -> bool {
        self.scale.set(window.scale_factor());
        false
    }

    fn inspect_presented_view(&mut self, ui: &Ui, scene: &Scene, stats: FrameStats, _now: Instant) {
        if let Err(error) = self.presented(ui, scene, stats) {
            self.failure.replace(Some(format!("{error:#}")));
        }
    }
}

fn main() -> anyhow::Result<()> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    anyhow::ensure!(
        args.len() == 3,
        "usage: watermark --gpu|--software CASE EXISTING_EMPTY_ATLAS_DIR"
    );
    let backend = match args[0].as_str() {
        "--gpu" => Backend::Gpu,
        "--software" => Backend::Software,
        _ => anyhow::bail!("an explicit native renderer is required"),
    };
    let output = PathBuf::from(&args[2]);
    anyhow::ensure!(
        output.is_absolute() && output.is_dir(),
        "an existing absolute atlas directory is required"
    );
    anyhow::ensure!(
        std::fs::read_dir(&output)?.next().is_none(),
        "atlas directory must be empty"
    );
    let spec = sample(&args[1])?;
    let graph = Reactive::default();
    let clicks = graph.signal(0u32);
    let build_clicks = clicks.clone();
    let host = ViewHost::new(graph, move || {
        let button_clicks = build_clicks.clone();
        let background = if build_clicks.get() == 0 {
            Color::rgb(255, 255, 255)
        } else {
            Color::rgb(235, 245, 255)
        };
        let button = fill(Element::button("", move || {
            button_clicks.set(button_clicks.get() + 1);
        }))
        .key("under")
        .padding(0.0)
        .radius(0.0)
        .focus_ring(FocusRingSpec::default())
        .background(background.into());
        fill(Element::stack([
            button,
            watermark_view(&spec, &UiConfig::new()).key("watermark"),
        ]))
    });
    let failure = Failure::default();
    let title = format!("Apex Watermark/{}/{}", std::process::id(), args[1]);
    let stats = run_view_with_observer(
        WindowOptions::new(title, 320, 192),
        backend,
        Color::rgb(255, 255, 255),
        host,
        Inspect {
            clicks,
            scale: Cell::new(1.0),
            output,
            exported: Vec::new(),
            failure: Rc::clone(&failure),
        },
    )
    .map_err(|error| anyhow::anyhow!("{error:#}"))?;
    anyhow::ensure!(
        failure.borrow().is_none(),
        "native metadata/export failed: {:?}",
        failure.borrow()
    );
    anyhow::ensure!(stats.frames() > 0, "no native frame was presented");
    anyhow::ensure!(
        (backend == Backend::Gpu) == (stats.gpu_submissions() > 0),
        "wrong renderer"
    );
    writeln!(
        std::io::stdout().lock(),
        "{{\"kind\":\"closed\",\"frames\":{},\"gpu_submissions\":{},\"backend\":\"{}\",\"render_error\":false}}",
        stats.frames(),
        stats.gpu_submissions(),
        args[0],
    )?;
    Ok(())
}
