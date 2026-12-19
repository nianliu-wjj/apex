//! Four frozen QR payloads rendered through the public component in a native window.

use std::{cell::RefCell, io::Write, rc::Rc};

use anyhow::Context;
use apex::runtime::{
    Backend, Color, Element, Reactive, Ui, UiConfig, ViewHost, ViewObserver, Window, WindowOptions,
    run_view_with_observer,
    widgets::{QrCodeCorrection, QrCodeModel, QrCodeRenderOptions, qr_code_view_with_options},
};

type Failure = Rc<RefCell<Option<String>>>;

struct Geometry {
    failure: Failure,
}

impl ViewObserver for Geometry {
    fn on_view_layout(&mut self, window: &Window, ui: &Ui) {
        let Some(id) = ui.find_by_key("qr") else {
            self.failure.replace(Some("QR image is absent".into()));
            return;
        };
        let Some(bounds) = ui.bounds(id) else {
            self.failure
                .replace(Some("QR image bounds are absent".into()));
            return;
        };
        let [left, top, right, bottom] = bounds.edges();
        let role = ui
            .role(id)
            .map(|role| format!("{role:?}"))
            .unwrap_or_default();
        let label = ui.label(id).unwrap_or_default();
        if let Err(error) = writeln!(
            std::io::stdout().lock(),
            "{{\"kind\":\"geometry\",\"scale\":{},\"bounds\":[{left},{top},{right},{bottom}],\"role\":\"{role}\",\"label\":\"{label}\"}}",
            window.scale_factor(),
        ) {
            self.failure.replace(Some(error.to_string()));
        }
    }
}

fn main() -> anyhow::Result<()> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    anyhow::ensure!(args.len() == 2, "usage: qr_code --gpu|--software CASE");
    let backend = match args[0].as_str() {
        "--gpu" => Backend::Gpu,
        "--software" => Backend::Software,
        _ => anyhow::bail!("an explicit GPU or software renderer is required"),
    };
    let (payload, correction, module_size, quiet_zone, colors) = match args[1].as_str() {
        "url-M" => ("https://apex.dev", QrCodeCorrection::Medium, 4, 4, None),
        "unicode-H" => ("Apex 中文 👩‍💻", QrCodeCorrection::High, 3, 4, None),
        "empty-L" => ("", QrCodeCorrection::Low, 1, 8, None),
        "alphanumeric-Q" => (
            "APEX QR 2026",
            QrCodeCorrection::Quartile,
            2,
            4,
            Some((Color::rgb(20, 40, 70), Color::rgb(240, 250, 255))),
        ),
        _ => anyhow::bail!("unknown frozen QR case"),
    };
    // The rendered matrix always comes from the public text encoder, not fixture bits.
    let model = QrCodeModel::encode_text(payload, correction)?;
    let mut options = QrCodeRenderOptions::default()
        .with_module_size(module_size)
        .with_quiet_zone(quiet_zone);
    if let Some((dark, light)) = colors {
        options = options.with_colors(dark, light);
    }
    let config = UiConfig::new();
    let _ = qr_code_view_with_options(&model, &options, &config)?;
    let failure = Failure::default();
    let build_failure = Rc::clone(&failure);
    let background = Color::rgb(255, 255, 255);
    let host = ViewHost::new(Reactive::default(), move || {
        match qr_code_view_with_options(&model, &options, &config) {
            Ok(image) => Element::column([image.key("qr").background(background.into())])
                .padding(16.0)
                .background(background.into()),
            Err(error) => {
                build_failure.replace(Some(error.to_string()));
                // Capture and exit checks reject this empty failure view.
                Element::column([]).background(background.into())
            }
        }
    });
    let title = format!("Apex QRCode/{}/{}", std::process::id(), args[1]);
    let stats = run_view_with_observer(
        WindowOptions::new(title, 256, 256),
        backend,
        background,
        host,
        Geometry {
            failure: Rc::clone(&failure),
        },
    )
    .map_err(|error| anyhow::anyhow!("{error:#}"))?;
    anyhow::ensure!(
        failure.borrow().is_none(),
        "QR render failed: {:?}",
        failure.borrow()
    );
    anyhow::ensure!(stats.frames() > 0, "no native frame was presented");
    anyhow::ensure!(
        (backend == Backend::Gpu) == (stats.gpu_submissions() > 0),
        "the requested renderer did not present frames",
    );
    writeln!(
        std::io::stdout().lock(),
        "{{\"kind\":\"closed\",\"frames\":{},\"gpu_submissions\":{},\"backend\":\"{}\",\"render_error\":false}}",
        stats.frames(), stats.gpu_submissions(), args[0],
    ).context("write native frame counters")?;
    Ok(())
}
