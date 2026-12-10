//! Native replica of the Galaxy `Buttons/danilppzz_wet-ape-7.html` sample.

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

const SIZE: PhysicalSize = PhysicalSize::new(148, 86);
const WHITE: Color = Color::rgb(255, 255, 255);
const TITLE: &str = "Galaxy · wet-ape-7";
const BUTTON: &str = "galaxy-submit";
const INSIDE: Option<Point> = Some(Point::new(72.0, 44.0));
const OUTSIDE: Option<Point> = Some(Point::new(4.0, 4.0));

// Original by danilppzz (Uiverse.io, MIT); see evidence/parity/galaxy/LICENSE.
fn sample(activate: impl Fn() + 'static) -> Element {
    let mut button_layout = Style::default();
    button_layout.padding.left = length(25.0);
    button_layout.padding.right = length(25.0);
    button_layout.padding.top = length(15.0);
    button_layout.padding.bottom = length(15.0);
    let button = Element::browser_button("Submit", activate)
        .key(BUTTON)
        .cursor(CursorStyle::Pointer)
        .layout(button_layout)
        .width(100.0)
        .height(48.0)
        .radius(8.0)
        .focus_ring(FocusRingSpec::new(Color::rgb(16, 16, 16), 2.0, 0.0, 8.0))
        .font_family("Arial")
        .font_size(16.0)
        .background(Color::rgb(41, 41, 41).into())
        .foreground(WHITE.into())
        .classes("ring-1 ring-[#3e3e3e] hover:ring-white");
    let mut canvas = Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::START,
        ..Style::default()
    };
    canvas.padding.left = length(22.0);
    canvas.padding.top = length(20.0);
    Element::column([button]).layout(canvas)
}

fn capture(output: Option<&Path>) -> anyhow::Result<()> {
    let count = Rc::new(Cell::new(0));
    let mut host = ViewHost::new(Reactive::default(), {
        let count = count.clone();
        move || {
            let count = count.clone();
            sample(move || count.set(count.get() + 1))
        }
    });
    let mut window = HeadlessWindow::new(SIZE, WHITE);
    let frame = |host: &mut ViewHost, window: &mut HeadlessWindow, state: &str| {
        window.update_scene(|scene| host.sync(scene, SIZE, 1.0))?;
        window.render()?;
        if let Some(dir) = output {
            let mut file = BufWriter::new(std::fs::File::create(
                dir.join(format!("apex-{state}.ppm")),
            )?);
            writeln!(file, "P6\n{} {}\n255", SIZE.width(), SIZE.height())?;
            for &pixel in window.pixels() {
                file.write_all(&pixel.to_be_bytes()[1..])?;
            }
            file.flush()?;
        }
        Ok::<_, anyhow::Error>(())
    };
    let pixel = |window: &HeadlessWindow, x: usize, y: usize| {
        window.pixels()[y * *SIZE.width() as usize + x] & 0x00ff_ffff
    };
    frame(&mut host, &mut window, "default")?;
    assert_eq!(pixel(&window, 72, 20), 0x003e_3e3e);
    assert_eq!(pixel(&window, 72, 24), 0x0029_2929);
    assert_eq!(pixel(&window, 22, 20), 0x00ff_ffff);
    assert_eq!(pixel(&window, 4, 4), 0x00ff_ffff);
    assert!(!window.render()?);
    let ui = host.ui_mut().context("mounted view")?;
    let button = ui.find_by_key(BUTTON).context("sample button")?;
    assert_eq!(
        ui.visible_bounds(button)
            .context("button geometry")?
            .edges(),
        [22.0, 20.0, 122.0, 68.0]
    );
    let mut access = Accessibility::default();
    let tree = access
        .update(ui, TITLE, 1.0)
        .context("accessibility tree")?;
    let (accessible, _) = tree
        .nodes
        .iter()
        .find(|(_, node)| {
            node.role() == Role::Button
                && node.label() == Some("Submit")
                && node.supports_action(Action::Click)
        })
        .context("accessible submit button")?;
    assert_eq!(ui.cursor_style(), CursorStyle::Default);
    ui.pointer_input(PointerInput::Move, INSIDE)?;
    assert_eq!(ui.cursor_style(), CursorStyle::Pointer);
    frame(&mut host, &mut window, "hover")?;
    assert_eq!(pixel(&window, 72, 20), 0x00ff_ffff);
    host.ui_mut()
        .context("mounted view")?
        .pointer_input(PointerInput::Down { extend: false }, INSIDE)?;
    frame(&mut host, &mut window, "pressed")?;
    assert_eq!(pixel(&window, 72, 20), 0x00ff_ffff);
    assert_eq!(count.get(), 0);
    let ui = host.ui_mut().context("mounted view")?;
    ui.pointer_input(PointerInput::Up, INSIDE)?;
    assert_eq!(count.get(), 1);
    ui.pointer_input(PointerInput::Down { extend: false }, INSIDE)?;
    ui.pointer_input(PointerInput::Move, OUTSIDE)?;
    assert_eq!(ui.cursor_style(), CursorStyle::Default);
    ui.pointer_input(PointerInput::Up, OUTSIDE)?;
    assert_eq!(count.get(), 1);
    assert!(ui.focus(None));
    assert!(ui.focus_next(false));
    assert_eq!(ui.focused(), Some(button));
    frame(&mut host, &mut window, "focus")?;
    assert_eq!(pixel(&window, 72, 20), 0x0010_1010);
    assert_eq!(pixel(&window, 72, 21), 0x0010_1010);
    assert_eq!(pixel(&window, 22, 20), 0x00ff_ffff);
    assert!(access.perform(
        host.ui_mut().context("mounted view")?,
        ActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: *accessible,
            data: None,
        }
    ));
    assert_eq!(count.get(), 2);
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let command = args.next();
    match command.as_deref().and_then(std::ffi::OsStr::to_str) {
        Some("--headless") => capture(None),
        Some("--capture") => capture(Some(Path::new(&args.next().context("capture directory")?))),
        _ => run_view(
            WindowOptions::new(TITLE, *SIZE.width(), *SIZE.height()).with_accessibility(),
            Backend::Auto,
            WHITE,
            ViewHost::new(Reactive::default(), {
                let probe = command.as_deref() == Some(std::ffi::OsStr::new("--probe"));
                move || {
                    sample(move || {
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
    }
}

#[test]
fn submit_sample() -> anyhow::Result<()> {
    capture(None)
}
