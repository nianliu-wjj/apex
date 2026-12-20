//! Native Dock geometry and true routed input probe. The collector owns input and closure.

use std::cell::{Cell, RefCell};
use std::io::Write;
use std::rc::Rc;
use std::time::Instant;

use apex::components::{DockArea, DockFit, DockPanel, DockWorkspace, widgets::DockView};
use apex::layout::{Style, style::Position, style_helpers::length};
use apex::runtime::{
    Backend, Color, Element, Fill, FrameStats, PointerInput, Primitive, Reactive, Rect, Scene,
    Signal, Ui, UiConfig, ViewHost, ViewObserver, Window, WindowOptions, run_view_with_observer,
};

struct Spec {
    name: String,
    bounds: Rect,
    minimum: [f32; 2],
    workspace: DockWorkspace,
}

fn panel(id: &str, area: DockArea, extent: f32, fit: DockFit) -> DockPanel {
    DockPanel::new(id, format!("Panel {id}"), area, extent).with_fit(fit)
}

fn spec(name: &str) -> anyhow::Result<Spec> {
    let default = DockFit::default();
    let (xywh, minimum, panels) = match name {
        "full-height-sides-center-column" => (
            [40.0, 30.0, 1000.0, 600.0],
            [200.0, 100.0],
            vec![
                panel("p0", DockArea::Left, 200.0, default),
                panel("p1", DockArea::Right, 300.0, default),
                panel("p2", DockArea::Right, 100.0, default),
                panel(
                    "p3",
                    DockArea::Bottom,
                    150.0,
                    DockFit::new(0.0, 100.0, 0.0, 0),
                ),
            ],
        ),
        "rank-shrink-248" => (
            [0.0, 0.0, 900.0, 500.0],
            [400.0, 100.0],
            vec![
                panel(
                    "p0",
                    DockArea::Right,
                    300.0,
                    DockFit::new(150.0, 0.0, 0.0, 1),
                ),
                panel("p1", DockArea::Left, 250.0, default),
            ],
        ),
        "rank-drop-below-150" => (
            [0.0, 0.0, 800.0, 500.0],
            [400.0, 100.0],
            vec![
                panel(
                    "p0",
                    DockArea::Right,
                    300.0,
                    DockFit::new(150.0, 0.0, 0.0, 1),
                ),
                panel("p1", DockArea::Left, 250.0, default),
            ],
        ),
        "bottom-band-span-admission" => (
            [0.0, 0.0, 900.0, 600.0],
            [100.0, 100.0],
            vec![
                panel(
                    "p0",
                    DockArea::Bottom,
                    200.0,
                    DockFit::new(0.0, 300.0, 0.0, 0),
                ),
                panel(
                    "p1",
                    DockArea::Bottom,
                    120.0,
                    DockFit::new(0.0, 300.0, 0.0, 0),
                ),
                panel(
                    "p2",
                    DockArea::Bottom,
                    160.0,
                    DockFit::new(0.0, 300.0, 0.0, 1),
                ),
            ],
        ),
        "keep-reserve-600" => (
            [0.0, 0.0, 800.0, 500.0],
            [200.0, 100.0],
            vec![
                panel(
                    "p0",
                    DockArea::Right,
                    300.0,
                    DockFit::new(0.0, 0.0, 600.0, 0),
                ),
                panel("p1", DockArea::Left, 300.0, DockFit::new(0.0, 0.0, 0.0, 1)),
            ],
        ),
        _ => anyhow::bail!("unknown frozen Viva Dock case"),
    };
    let mut workspace = DockWorkspace::new();
    for panel in panels {
        workspace.add_panel(panel);
    }
    let bounds = Rect::from_xywh(xywh[0], xywh[1], xywh[2], xywh[3])
        .ok_or_else(|| anyhow::anyhow!("invalid frozen bounds"))?;
    Ok(Spec {
        name: name.into(),
        bounds,
        minimum,
        workspace,
    })
}

fn quote(value: &str) -> String {
    let mut output = String::from("\"");
    for character in value.chars() {
        match character {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            character if character <= '\u{1f}' => {
                output.push_str(&format!("\\u{:04x}", u32::from(character)));
            }
            character => output.push(character),
        }
    }
    output.push('"');
    output
}

struct State {
    workspace: RefCell<DockWorkspace>,
    revision: Signal<u32>,
    visible: Signal<bool>,
    input: Signal<String>,
    body_clicks: Cell<u32>,
    center_clicks: Cell<u32>,
    drops: RefCell<Vec<(String, DockArea)>>,
    input_events: Cell<u64>,
    component_mounts: Cell<u32>,
    component_cleanups: Cell<u32>,
    body_mounts: Cell<u32>,
    body_cleanups: Cell<u32>,
    failure: RefCell<Option<String>>,
}

impl State {
    fn emit(&self, row: &str) {
        if let Err(error) = writeln!(std::io::stdout().lock(), "{row}") {
            self.failure.replace(Some(error.to_string()));
        }
    }

    fn bump(&self) {
        self.revision.update(|value| *value += 1);
    }

    fn counters(&self) -> String {
        let drops = self
            .drops
            .borrow()
            .iter()
            .map(|(id, area)| {
                format!(
                    "{{\"id\":{},\"area\":{}}}",
                    quote(id),
                    quote(&format!("{area:?}"))
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        format!(
            "\"visible\":{},\"revision\":{},\"input_text\":{},\"body_clicks\":{},\"center_clicks\":{},\"drops\":[{drops}],\"input_events\":{},\"component_mounts\":{},\"component_cleanups\":{},\"body_mounts\":{},\"body_cleanups\":{}",
            self.visible.get(),
            self.revision.get(),
            quote(&self.input.get()),
            self.body_clicks.get(),
            self.center_clicks.get(),
            self.input_events.get(),
            self.component_mounts.get(),
            self.component_cleanups.get(),
            self.body_mounts.get(),
            self.body_cleanups.get(),
        )
    }
}

fn placed(element: Element, bounds: Rect) -> Element {
    let [left, top, ..] = bounds.edges();
    let [width, height] = bounds.size();
    let mut style = Style {
        position: Position::Absolute,
        ..Style::default()
    };
    style.inset.left = length(left);
    style.inset.top = length(top);
    element
        .layout(style)
        .width(width)
        .height(height)
        .flex_shrink(0.0)
}

fn node(ui: &Ui, key: &str) -> String {
    let Some(id) = ui.find_by_key(key) else {
        return String::from("null");
    };
    let bounds = ui.bounds(id).map_or_else(
        || String::from("null"),
        |rect| format!("{:?}", rect.edges()),
    );
    let role = ui
        .role(id)
        .map_or_else(|| String::from("null"), |role| quote(&format!("{role:?}")));
    let label = ui.label(id).map_or_else(|| String::from("null"), quote);
    format!(
        "{{\"id\":{},\"bounds\":{bounds},\"role\":{role},\"label\":{label}}}",
        quote(&format!("{id:?}"))
    )
}

struct Inspect {
    state: Rc<State>,
    spec: Rc<Spec>,
    backend: Backend,
    scale: Cell<f64>,
    layout_sequence: Cell<u64>,
}

impl Inspect {
    fn snapshot(&self, kind: &str, ui: &Ui, scene: Option<&Scene>, stats: Option<FrameStats>) {
        let workspace = self.state.workspace.borrow().clone();
        let panels = workspace.panels().iter().map(|panel| {
            let id = panel.id();
            format!(
                "{{\"panel_id\":{},\"area\":{},\"panel\":{},\"header\":{},\"divider\":{},\"body\":{},\"body_button\":{},\"body_input\":{}}}",
                quote(id), quote(&format!("{:?}", panel.area())),
                node(ui, &format!("dock-panel:{id}")), node(ui, &format!("dock-header:{id}")),
                node(ui, &format!("dock-divider:{id}")), node(ui, &format!("body:{id}")),
                node(ui, &format!("body-button:{id}")), node(ui, &format!("body-input:{id}")),
            )
        }).collect::<Vec<_>>().join(",");
        let viewport = ui
            .viewport_bounds()
            .map_or_else(|| "null".into(), |rect| format!("{:?}", rect.edges()));
        let frame = stats.map_or_else(
            || String::from("null"),
            |stats| format!("{}", stats.frames()),
        );
        let gpu = stats.map_or_else(
            || String::from("null"),
            |stats| format!("{}", stats.gpu_submissions()),
        );
        let mut preview_commands = Vec::new();
        if let Some(scene) = scene
            && let Some(id) = ui.find_by_key("dock-drop-preview")
        {
            for item in scene.paint_items().iter().filter(|item| *item.id() == id) {
                if let Primitive::Quad(quad) = item.draw()
                    && let Fill::Solid(color) = quad.fill()
                {
                    let rgb = color.color();
                    preview_commands.push(format!(
                        "{{\"bounds\":{:?},\"clip\":{},\"rgba\":[{},{},{},{}],\"stroke\":{},\"radius\":{},\"feather\":{}}}",
                        quad.bounds().edges(), item.clip().map_or_else(|| "null".into(), |rect| format!("{:?}", rect.edges())),
                        rgb.red(), rgb.green(), rgb.blue(), color.alpha(), quad.stroke(), quad.radius(), quad.feather(),
                    ));
                }
            }
        }
        let preview_commands = preview_commands.join(",");
        self.state.emit(&format!(
            "{{\"kind\":{},\"pid\":{},\"case\":{},\"backend\":{},\"scale\":{},\"viewport\":{viewport},\"layout_sequence\":{},\"frames\":{frame},\"gpu_submissions\":{gpu},\"workbench_bounds\":{:?},\"workspace\":{},\"component\":{},\"content\":{},\"preview\":{},\"preview_commands\":[{preview_commands}],\"content_action\":{},\"remove_action\":{},\"input_echo\":{},\"removed\":{},\"panels\":[{panels}],{}}}",
            quote(kind), std::process::id(), quote(&self.spec.name), quote(&format!("{:?}", self.backend)),
            self.scale.get(), self.layout_sequence.get(), self.spec.bounds.edges(), quote(&workspace.serialize_layout()),
            node(ui, "dock-component"), node(ui, "dock-content"), node(ui, "dock-drop-preview"),
            node(ui, "content-action"), node(ui, "remove-dock"), node(ui, "input-echo"), node(ui, "removed"),
            self.state.counters(),
        ));
    }
}

impl ViewObserver for Inspect {
    fn on_ready(&mut self, window: &Window) {
        self.scale.set(window.scale_factor());
        self.state.emit(&format!(
            "{{\"kind\":\"ready\",\"pid\":{},\"case\":{},\"scale\":{}}}",
            std::process::id(),
            quote(&self.spec.name),
            window.scale_factor()
        ));
    }
    fn on_window_metrics_changed(&mut self, window: &Window, _now: Instant) -> bool {
        self.scale.set(window.scale_factor());
        false
    }
    fn on_view_layout(&mut self, window: &Window, ui: &Ui) {
        self.scale.set(window.scale_factor());
        self.layout_sequence.set(self.layout_sequence.get() + 1);
        self.snapshot("layout", ui, None, None);
    }
    fn inspect_presented_view(&mut self, ui: &Ui, scene: &Scene, stats: FrameStats, _now: Instant) {
        self.snapshot("presented-view", ui, Some(scene), Some(stats));
    }
}

fn main() -> anyhow::Result<()> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    anyhow::ensure!(args.len() == 2, "usage: viva_dock --gpu|--software CASE");
    let backend = match args[0].as_str() {
        "--gpu" => Backend::Gpu,
        "--software" => Backend::Software,
        _ => anyhow::bail!("explicit GPU or software renderer required"),
    };
    let spec = Rc::new(spec(&args[1])?);
    let graph = Reactive::default();
    let state = Rc::new(State {
        workspace: RefCell::new(spec.workspace.clone()),
        revision: graph.signal(0),
        visible: graph.signal(true),
        input: graph.signal(String::from("seed")),
        body_clicks: Cell::new(0),
        center_clicks: Cell::new(0),
        drops: RefCell::default(),
        input_events: Cell::new(0),
        component_mounts: Cell::new(0),
        component_cleanups: Cell::new(0),
        body_mounts: Cell::new(0),
        body_cleanups: Cell::new(0),
        failure: RefCell::default(),
    });
    let build_state = Rc::clone(&state);
    let build_spec = Rc::clone(&spec);
    let config = UiConfig::new();
    let background = Color::rgb(224, 232, 240);
    let host = ViewHost::new(graph, move || {
        let _ = build_state.revision.get();
        let view = if build_state.visible.get() {
            let workspace = build_state.workspace.borrow().clone();
            let center_state = Rc::clone(&build_state);
            let panel_state = Rc::clone(&build_state);
            let drop_state = Rc::clone(&build_state);
            let dock = DockView::new(workspace)
                .with_layout(build_spec.minimum, 1.0, 40.0)
                .view_in(
                    build_spec.bounds,
                    &config,
                    move || {
                        let click_state = Rc::clone(&center_state);
                        let remove_state = Rc::clone(&center_state);
                        Element::column([
                            Element::button(
                                format!("Content clicks {}", center_state.center_clicks.get()),
                                move || {
                                    click_state
                                        .center_clicks
                                        .set(click_state.center_clicks.get() + 1);
                                    click_state.bump();
                                },
                            )
                            .key("content-action")
                            .width(160.0)
                            .height(36.0),
                            Element::button("Remove workbench", move || {
                                remove_state.visible.set(false);
                            })
                            .key("remove-dock")
                            .width(160.0)
                            .height(36.0),
                            Element::text(center_state.input.get()).key("input-echo"),
                        ])
                        .padding(12.0)
                        .gap(8.0)
                        .background(Color::rgb(244, 248, 252).into())
                    },
                    move |panel| {
                        let click_state = Rc::clone(&panel_state);
                        let input_state = Rc::clone(&panel_state);
                        let mount_state = Rc::clone(&panel_state);
                        let id = panel.id();
                        let mut children = vec![
                            Element::button(
                                format!("Body clicks {}", panel_state.body_clicks.get()),
                                move || {
                                    click_state
                                        .body_clicks
                                        .set(click_state.body_clicks.get() + 1);
                                    click_state.bump();
                                },
                            )
                            .key(format!("body-button:{id}"))
                            .width(120.0)
                            .height(36.0),
                        ];
                        if id == "p0" {
                            children.push(
                                Element::text_input(
                                    "Dock body input",
                                    panel_state.input.get(),
                                    move |value| {
                                        input_state.input.set(value);
                                    },
                                )
                                .key(format!("body-input:{id}"))
                                .width(140.0)
                                .height(36.0),
                            );
                        }
                        Element::column(children)
                            .key(format!("body:{id}"))
                            .padding(8.0)
                            .gap(8.0)
                            .background(Color::rgb(230, 240, 248).into())
                            .on_mount(move |owner| {
                                mount_state
                                    .body_mounts
                                    .set(mount_state.body_mounts.get() + 1);
                                owner.on_cleanup(move || {
                                    mount_state
                                        .body_cleanups
                                        .set(mount_state.body_cleanups.get() + 1);
                                    mount_state.emit(&format!(
                                        "{{\"kind\":\"body-cleanup\",{}}}",
                                        mount_state.counters()
                                    ));
                                });
                            })
                    },
                    move |id, area| {
                        let moved = drop_state.workspace.borrow_mut().move_panel(id, area);
                        if !moved {
                            drop_state
                                .failure
                                .replace(Some("drop referenced an absent panel".into()));
                            return;
                        }
                        drop_state.drops.borrow_mut().push((id.into(), area));
                        drop_state.bump();
                        drop_state
                            .emit(&format!("{{\"kind\":\"drop\",{}}}", drop_state.counters()));
                    },
                );
            match dock {
                Ok(dock) => {
                    let mount_state = Rc::clone(&build_state);
                    placed(
                        dock.key("dock-component").on_mount(move |owner| {
                            mount_state
                                .component_mounts
                                .set(mount_state.component_mounts.get() + 1);
                            owner.on_cleanup(move || {
                                mount_state
                                    .component_cleanups
                                    .set(mount_state.component_cleanups.get() + 1);
                                mount_state.emit(&format!(
                                    "{{\"kind\":\"component-cleanup\",{}}}",
                                    mount_state.counters()
                                ));
                            });
                        }),
                        build_spec.bounds,
                    )
                }
                Err(error) => {
                    build_state.failure.replace(Some(error.to_string()));
                    Element::column([])
                }
            }
        } else {
            placed(
                Element::text("Workbench removed")
                    .key("removed")
                    .background(Color::rgb(208, 232, 216).into()),
                build_spec.bounds,
            )
        };
        let input_state = Rc::clone(&build_state);
        Element::stack([view])
            .key("root")
            .width(1060.0)
            .height(640.0)
            .background(background.into())
            .on_bubble(move |event| {
                input_state
                    .input_events
                    .set(input_state.input_events.get() + 1);
                let input = match event.input() {
                    PointerInput::Move => "Move",
                    PointerInput::Down { .. } => "Down",
                    PointerInput::Up => "Up",
                    PointerInput::Cancel => "Cancel",
                    _ => "Other",
                };
                let position = event.position().map_or_else(
                    || "null".into(),
                    |point| format!("[{},{}]", point.x(), point.y()),
                );
                input_state.emit(&format!(
                    "{{\"kind\":\"input\",\"input\":{},\"position\":{position},{}}}",
                    quote(input),
                    input_state.counters()
                ));
            })
    });
    let title = format!("Apex VivaDock/{}/{}", std::process::id(), spec.name);
    let stats = run_view_with_observer(
        WindowOptions::new(title, 1060, 640),
        backend,
        background,
        host,
        Inspect {
            state: Rc::clone(&state),
            spec,
            backend,
            scale: Cell::new(0.0),
            layout_sequence: Cell::new(0),
        },
    )
    .map_err(|error| anyhow::anyhow!("{error:#}"))?;
    anyhow::ensure!(
        state.failure.borrow().is_none(),
        "Dock probe failure: {:?}",
        state.failure.borrow()
    );
    anyhow::ensure!(stats.frames() > 0, "no native presentation");
    anyhow::ensure!(
        stats.gpu_submissions()
            == if backend == Backend::Gpu {
                stats.frames()
            } else {
                0
            },
        "requested backend mismatch"
    );
    state.emit(&format!("{{\"kind\":\"closed\",\"pid\":{},\"backend\":{},\"frames\":{},\"gpu_submissions\":{},\"render_error\":false,{}}}",
        std::process::id(), quote(&format!("{backend:?}")), stats.frames(), stats.gpu_submissions(), state.counters()));
    anyhow::ensure!(
        state.failure.borrow().is_none(),
        "close metadata write failed"
    );
    Ok(())
}
