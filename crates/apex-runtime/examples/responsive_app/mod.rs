use anyhow::{Context, Result, bail, ensure};
use apex_layout::style::Display;
use apex_layout::style_helpers::{fr, length};
use apex_layout::{AvailableSpace, LayoutTree, Size, Style};
use apex_runtime::{
    AppEvent, Backend, Color, Event, Fill, HeadlessWindow, Node, NodeId, PhysicalSize, Quad, Scene,
    WindowOptions,
};

const BACKGROUND: Color = Color {
    red: 23,
    green: 30,
    blue: 48,
};
const COLORS: [Color; 2] = [
    Color {
        red: 88,
        green: 164,
        blue: 245,
    },
    Color {
        red: 245,
        green: 181,
        blue: 79,
    },
];

pub(crate) fn run(argument: Option<&str>) -> Result<()> {
    let backend = match argument {
        None => Backend::Auto,
        Some("--software") => Backend::Software,
        Some("--headless") => return headless(),
        Some(arg) => bail!("Unknown responsive argument: {arg}"),
    };
    let mut grid = None;
    let mut failure = None;
    apex_runtime::run(
        WindowOptions::new("Apex · Resize across 400 logical pixels", 640, 360),
        backend,
        BACKGROUND,
        |context, event| {
            if !matches!(
                event,
                AppEvent::Ready
                    | AppEvent::Window(Event::Resized(_) | Event::ScaleFactorChanged(_))
            ) {
                return;
            }
            let size = context.window().physical_size();
            let scale = context.window().scale_factor() as f32;
            if !size.is_drawable() {
                return;
            }
            let result = (|| {
                let scene = context.scene_mut();
                if grid.is_none() {
                    grid = Some(Grid::new(scene)?);
                }
                grid.as_mut()
                    .context("Initialize responsive grid")?
                    .resize(scene, size, scale)
            })();
            if let Err(error) = result {
                failure = Some(error);
                if let Err(error) = context.dispatcher().request_close() {
                    apex_log::error!(
                        target: "apex.example.responsive",
                        error = %error,
                        "Close invalid responsive example"
                    );
                }
            }
        },
    )
    .map_err(|error| anyhow::anyhow!("Run responsive grid: {error:?}"))?;
    failure.map_or(Ok(()), Err)
}

struct Grid {
    root: NodeId,
    cards: [NodeId; 2],
    layout: LayoutTree,
}

impl Grid {
    fn new(scene: &mut Scene) -> Result<Self> {
        let root = scene.insert(None, Node::default())?;
        let cards = [
            scene.insert(Some(root), Node::default())?,
            scene.insert(Some(root), Node::default())?,
        ];
        let mut layout = LayoutTree::new(root, Style::default())?;
        for card in cards {
            layout.append(root, card, Style::default())?;
        }
        Ok(Self {
            root,
            cards,
            layout,
        })
    }

    fn resize(&mut self, scene: &mut Scene, size: PhysicalSize, scale: f32) -> Result<()> {
        let (width, height) = (size.width as f32 / scale, size.height as f32 / scale);
        let columns = if width < 400.0 { 1 } else { 2 };
        self.layout.set_style(
            self.root,
            Style {
                display: Display::Grid,
                size: Size {
                    width: length(width),
                    height: length(height),
                },
                padding: length(12.0),
                gap: length(8.0),
                grid_template_columns: vec![fr(1.0); columns],
                grid_template_rows: vec![fr(1.0); 3 - columns],
                ..Style::default()
            },
        )?;
        self.layout.compute(
            Size {
                width: AvailableSpace::Definite(width),
                height: AvailableSpace::Definite(height),
            },
            |_, _, _| None,
        )?;
        for (card, color) in self.cards.into_iter().zip(COLORS) {
            let quad = self
                .layout
                .snapped_rect(card, scale)
                .map(|rect| Quad::new(rect, Fill::Solid(color.into())).rounded(8.0));
            scene.update(
                card,
                Node {
                    draw: quad.map(Into::into),
                    ..Node::default()
                },
            )?;
        }
        Ok(())
    }
}

fn headless() -> Result<()> {
    let wide = PhysicalSize {
        width: 480,
        height: 200,
    };
    let narrow = PhysicalSize {
        width: 320,
        height: 200,
    };
    let mut window = HeadlessWindow::new(wide, BACKGROUND);
    let mut grid = Grid::new(window.scene_mut())?;
    grid.resize(window.scene_mut(), wide, 1.0)?;
    ensure!(window.render()?, "Expected a two-column frame");
    ensure!(
        window.pixels()[100 * 480 + 360] == COLORS[1].rgb32(),
        "Second card must be on the right"
    );
    window.resize(narrow);
    grid.resize(window.scene_mut(), narrow, 1.0)?;
    ensure!(window.render()?, "Expected a one-column frame");
    ensure!(
        window.pixels()[150 * 320 + 100] == COLORS[1].rgb32(),
        "Second card must be below the first"
    );
    ensure!(
        !window.render()?,
        "Idle responsive layout requested an extra frame"
    );
    Ok(())
}
