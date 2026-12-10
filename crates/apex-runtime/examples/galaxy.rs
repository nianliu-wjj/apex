//! Native Galaxy sample candidates with deterministic interaction and visual probes.

use std::cell::Cell;
use std::io::{BufWriter, Write as _};
use std::path::Path;
use std::rc::Rc;

use anyhow::Context as _;
use apex_layout::{
    Style, style::AlignItems, style::Display, style::FlexDirection, style_helpers::length,
};
use apex_runtime::accesskit::{Action, ActionRequest, Role, TreeId};
use apex_runtime::{
    Accessibility, Backend, Color, CursorStyle, Element, FocusRingSpec, HeadlessWindow,
    PhysicalSize, Point, PointerInput, Reactive, ViewHost, WindowOptions, run_view,
};

const WHITE: Color = Color::rgb(255, 255, 255);
const FOCUS: Color = Color::rgb(16, 16, 16);
const SEA_GREEN: Color = Color::rgb(46, 139, 87);
const BUTTON: &str = "galaxy-submit";
const OUTSIDE: Option<Point> = Some(Point::new(4.0, 4.0));

struct ButtonSample {
    title: &'static str,
    label: &'static str,
    size: PhysicalSize,
    bounds: [f32; 4],
    padding: [f32; 4],
    radius: f32,
    font_size: f32,
    italic: bool,
    cursor: CursorStyle,
    background: Color,
    foreground: Color,
    classes: &'static str,
    // Opaque reference colors at the top center and 4px below it.
    normal_pixels: [u32; 2],
    hover_pixels: [u32; 2],
}

// Original by danilppzz (Uiverse.io, MIT); see evidence/parity/galaxy/LICENSE.
const WET_APE: ButtonSample = ButtonSample {
    title: "Galaxy · wet-ape-7",
    label: "Submit",
    size: PhysicalSize::new(148, 86),
    bounds: [22.0, 20.0, 122.0, 68.0],
    padding: [25.0, 15.0, 25.0, 15.0],
    radius: 8.0,
    font_size: 16.0,
    italic: false,
    cursor: CursorStyle::Pointer,
    background: Color::rgb(41, 41, 41),
    foreground: WHITE,
    classes: "ring-1 ring-[#3e3e3e] hover:ring-white",
    normal_pixels: [0x003e_3e3e, 0x0029_2929],
    hover_pixels: [0x00ff_ffff, 0x0029_2929],
};

// Original by AhSiber (Uiverse.io, MIT); CSS padding plus the 1px border.
const GREAT_GECKO: ButtonSample = ButtonSample {
    title: "Galaxy · great-gecko-98",
    label: "Button",
    size: PhysicalSize::new(196, 86),
    bounds: [8.0, 8.0, 85.0, 50.0],
    padding: [13.0, 11.0, 15.0, 11.0],
    radius: 5.0,
    font_size: 17.0,
    italic: true,
    cursor: CursorStyle::Default,
    background: WHITE,
    foreground: SEA_GREEN,
    classes: "ring-1 ring-[#2e8b57] hover:bg-[#2e8b57] hover:text-white",
    normal_pixels: [0x002e_8b57, 0x00ff_ffff],
    hover_pixels: [0x002e_8b57, 0x002e_8b57],
};

impl ButtonSample {
    fn view(&self, activate: impl Fn() + 'static) -> Element {
        let [l, t, r, b] = self.bounds;
        let [pl, pt, pr, pb] = self.padding;
        let mut button_layout = Style::default();
        button_layout.padding.left = length(pl);
        button_layout.padding.right = length(pr);
        button_layout.padding.top = length(pt);
        button_layout.padding.bottom = length(pb);
        let button = Element::browser_button(self.label, activate)
            .key(BUTTON)
            .cursor(self.cursor)
            .layout(button_layout)
            .width(r - l)
            .height(b - t)
            .radius(self.radius)
            .focus_ring(FocusRingSpec::new(FOCUS, 2.0, 0.0, self.radius))
            .font_family("Arial")
            .font_size(self.font_size)
            .italic(self.italic)
            .background(self.background.into())
            .foreground(self.foreground.into())
            .classes(self.classes);
        let mut canvas = Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::START,
            ..Style::default()
        };
        canvas.padding.left = length(l);
        canvas.padding.top = length(t);
        Element::column([button]).layout(canvas)
    }
}

fn capture(sample: &'static ButtonSample, output: Option<&Path>) -> anyhow::Result<()> {
    let size = sample.size;
    let [l, t, r, b] = sample.bounds;
    let [x, y] = [(l + r) * 0.5, (t + b) * 0.5];
    let inside = Some(Point::new(f64::from(x), f64::from(y)));
    let [x, top] = [x as usize, t as usize];
    let count = Rc::new(Cell::new(0));
    let mut host = ViewHost::new(Reactive::default(), {
        let count = count.clone();
        move || {
            let count = count.clone();
            sample.view(move || count.set(count.get() + 1))
        }
    });
    let mut window = HeadlessWindow::new(size, WHITE);
    let frame = |host: &mut ViewHost, window: &mut HeadlessWindow, state: &str| {
        window.update_scene(|scene| host.sync(scene, size, 1.0))?;
        window.render()?;
        if let Some(dir) = output {
            let mut file = BufWriter::new(std::fs::File::create(
                dir.join(format!("apex-{state}.ppm")),
            )?);
            writeln!(file, "P6\n{} {}\n255", size.width(), size.height())?;
            for &pixel in window.pixels() {
                file.write_all(&pixel.to_be_bytes()[1..])?;
            }
            file.flush()?;
        }
        Ok::<_, anyhow::Error>(())
    };
    let pixel = |window: &HeadlessWindow, x: usize, y: usize| {
        window.pixels()[y * *size.width() as usize + x] & 0x00ff_ffff
    };
    frame(&mut host, &mut window, "default")?;
    let colors = |window: &HeadlessWindow| [pixel(window, x, top), pixel(window, x, top + 4)];
    assert_eq!(colors(&window), sample.normal_pixels);
    assert_eq!(pixel(&window, l as usize, top), 0x00ff_ffff);
    assert_eq!(pixel(&window, 4, 4), 0x00ff_ffff);
    assert!(!window.render()?);
    let ui = host.ui_mut().context("mounted view")?;
    let button = ui.find_by_key(BUTTON).context("sample button")?;
    assert_eq!(
        ui.visible_bounds(button)
            .context("button geometry")?
            .edges(),
        sample.bounds
    );
    let mut access = Accessibility::default();
    let tree = access
        .update(ui, sample.title, 1.0)
        .context("accessibility tree")?;
    let (accessible, _) = tree
        .nodes
        .iter()
        .find(|(_, node)| {
            node.role() == Role::Button
                && node.label() == Some(sample.label)
                && node.supports_action(Action::Click)
        })
        .context("accessible named button")?;
    assert_eq!(ui.cursor_style(), CursorStyle::Default);
    ui.pointer_input(PointerInput::Move, inside)?;
    assert_eq!(ui.cursor_style(), sample.cursor);
    frame(&mut host, &mut window, "hover")?;
    assert_eq!(colors(&window), sample.hover_pixels);
    host.ui_mut()
        .context("mounted view")?
        .pointer_input(PointerInput::Down { extend: false }, inside)?;
    frame(&mut host, &mut window, "pressed")?;
    assert_eq!(colors(&window), sample.hover_pixels);
    assert_eq!(count.get(), 0);
    let ui = host.ui_mut().context("mounted view")?;
    ui.pointer_input(PointerInput::Up, inside)?;
    assert_eq!(count.get(), 1);
    ui.pointer_input(PointerInput::Down { extend: false }, inside)?;
    ui.pointer_input(PointerInput::Move, OUTSIDE)?;
    assert_eq!(ui.cursor_style(), CursorStyle::Default);
    ui.pointer_input(PointerInput::Up, OUTSIDE)?;
    assert_eq!(count.get(), 1);
    assert!(ui.focus(None));
    assert!(ui.focus_next(false));
    assert_eq!(ui.focused(), Some(button));
    frame(&mut host, &mut window, "focus")?;
    assert_eq!(pixel(&window, x, top), 0x0010_1010);
    assert_eq!(pixel(&window, x, top + 1), 0x0010_1010);
    assert_eq!(pixel(&window, l as usize, top), 0x00ff_ffff);
    assert!(
        host.ui_mut()
            .context("mounted view")?
            .hold_browser_button_space(button)
    );
    frame(&mut host, &mut window, "space")?;
    assert_eq!(count.get(), 1);
    assert!(
        host.ui_mut()
            .context("mounted view")?
            .release_browser_button_space()
    );
    assert_eq!(count.get(), 2);
    assert!(access.perform(
        host.ui_mut().context("mounted view")?,
        ActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: *accessible,
            data: None,
        }
    ));
    assert_eq!(count.get(), 3);
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let mut command = args.next();
    let sample = if command.as_deref() == Some(std::ffi::OsStr::new("--sample")) {
        let sample = match args.next().as_deref().and_then(std::ffi::OsStr::to_str) {
            Some("wet-ape-7") => &WET_APE,
            Some("great-gecko-98") => &GREAT_GECKO,
            _ => anyhow::bail!("expected --sample wet-ape-7 or great-gecko-98"),
        };
        command = args.next();
        sample
    } else {
        &WET_APE
    };
    let size = sample.size;
    match command.as_deref().and_then(std::ffi::OsStr::to_str) {
        Some("--headless") => capture(sample, None),
        Some("--capture") => capture(
            sample,
            Some(Path::new(&args.next().context("capture directory")?)),
        ),
        None | Some("--probe") => run_view(
            WindowOptions::new(sample.title, *size.width(), *size.height()).with_accessibility(),
            Backend::Auto,
            WHITE,
            ViewHost::new(Reactive::default(), {
                let probe = command.as_deref() == Some(std::ffi::OsStr::new("--probe"));
                move || {
                    sample.view(move || {
                        #[expect(clippy::print_stdout, reason = "native probe protocol")]
                        if probe {
                            println!("activate");
                        }
                    })
                }
            }),
        )
        .map(|_| ())
        .map_err(|error| anyhow::anyhow!("{error:#}")),
        Some(command) => anyhow::bail!("unknown Galaxy command: {command}"),
    }
}

#[test]
fn submit_sample() -> anyhow::Result<()> {
    capture(&WET_APE, None)
}

#[test]
fn great_gecko_sample() -> anyhow::Result<()> {
    capture(&GREAT_GECKO, None)
}
