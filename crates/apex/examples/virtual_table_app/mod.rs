//! 十万行虚拟表示例：验证虚拟化窗口、滚动与无障碍树的协同工作。

use std::hint::black_box;
use std::time::Instant;

use anyhow::{Context as _, ensure};
use apex::runtime::{
    Accessibility, Backend, Color, ColorToken, Element, PhysicalSize, Reactive, Scene, TableColumn,
    UiError, ViewHost, WindowOptions, run_view,
};

const COUNT: usize = 100_000;
const ROW_HEIGHT: f32 = 24.0;
const SCALE: f64 = 1.5;
const SIZE: PhysicalSize = PhysicalSize::new(960, 540);

pub fn run(backend: Backend) -> anyhow::Result<()> {
    let host = ViewHost::new(Reactive::default(), || {
        Element::component(|mut cx| {
            let wide = cx.use_signal(false)?;
            let width = if wide.get() { 160.0 } else { 85.0 };
            Ok(Element::column([
                Element::button("Toggle ID column width", move || wide.set(!wide.get())),
                table(width)?,
            ])
            .gap(8.0)
            .padding(10.0))
        })
    });
    run_view(
        WindowOptions::new("Apex virtual table", 640, 395),
        backend,
        Color::rgb(235, 241, 248),
        host,
    )
    .map_err(|error| anyhow::anyhow!("{error:#}"))?;
    Ok(())
}

pub fn measure() -> anyhow::Result<()> {
    let mut host = ViewHost::new(Reactive::default(), || Element::component(|_| table(85.0)));
    let mut scene = Scene::default();
    let mut bridge = Accessibility::default();
    host.sync(&mut scene, SIZE, SCALE)?;
    let ui = host.ui().context("table UI")?;
    let table = *ui
        .children(ui.view().context("root")?)
        .context("table scope")?
        .first()
        .context("table")?;
    let body = *ui
        .children(table)
        .context("table viewport")?
        .get(1)
        .context("body")?;
    let _ = bridge.update(ui, "Apex virtual table", SCALE);
    scene.take_changes();
    for (name, stride) in [("adjacent", 1), ("distant", 211)] {
        let mut samples = Vec::with_capacity(240);
        for step in 1..=300 {
            let start = Instant::now();
            let offset = f64::from(step * stride) * f64::from(ROW_HEIGHT);
            ensure!(host.ui_mut().context("scroll UI")?.scroll_to(body, offset));
            host.sync(&mut scene, SIZE, SCALE)?;
            black_box(bridge.update(
                host.ui().context("updated UI")?,
                "Apex virtual table",
                SCALE,
            ));
            black_box(scene.paint_items());
            scene.take_changes();
            if step > 60 {
                samples.push(start.elapsed().as_secs_f64() * 1000.0);
            }
        }
        samples.sort_unstable_by(f64::total_cmp);
        apex::log::info!(
            target: "apex.example.virtual_table",
            case = name,
            rows = COUNT,
            columns = 6,
            samples = samples.len(),
            p50_ms = samples[119],
            p95_ms = samples[227],
            p99_ms = samples[237],
            max_ms = samples[239],
            "scroll-to-paint-list wall time (no raster or OS presentation)"
        );
    }
    Ok(())
}

fn table(first_width: f32) -> Result<Element, UiError> {
    let columns = [
        TableColumn::new("ID", first_width),
        TableColumn::new("Task", 160.0),
        TableColumn::new("Status", 80.0),
        TableColumn::new("Owner", 70.0),
        TableColumn::new("Retries", 60.0),
        TableColumn::new("Region", 70.0),
    ];
    Ok(
        Element::virtual_table(COUNT, ROW_HEIGHT, &columns, |row, column| {
            let label = match column {
                0 => format!("{:06}", row + 1),
                1 => format!("Task {:06}", row + 1),
                2 => ["Queued", "Running", "Done"][row % 3].to_owned(),
                3 => format!("Team {}", row % 10),
                4 => (row % 4).to_string(),
                _ => ["East", "West"][row % 2].to_owned(),
            };
            Element::text(label)
                .padding(3.0)
                .background_token(if row % 2 == 0 {
                    ColorToken::Surface
                } else {
                    ColorToken::Canvas
                })
        })?
        .height(360.0),
    )
}
