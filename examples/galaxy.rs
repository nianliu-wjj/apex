//! Native Galaxy sample candidates with deterministic interaction and visual probes.

use std::cell::Cell;
use std::io::{BufWriter, Write as _};
use std::path::Path;
use std::rc::Rc;

use anyhow::Context as _;
use apex::components::{BoxShadow, ShadowSpec};
use apex::layout::{
    Style, style::AlignItems, style::Display, style::FlexDirection, style_helpers::length,
};
use apex::runtime::accesskit::{Action, ActionRequest, Role, TreeId};
use apex::runtime::{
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
    origin: [f32; 2],
    width: Option<f32>,
    height: Option<f32>,
    padding: [f32; 4],
    radius: f32,
    font_size: f32,
    font_family: &'static str,
    italic: bool,
    cursor: CursorStyle,
    background: Color,
    foreground: Color,
    classes: &'static str,
    raised_shadow: Option<(f32, Color)>,
    decorate: fn(Element) -> Element,
    corner_pixel: u32,
    focus_outline: Option<(Color, f32)>,
    auto_outline_offset: f32,
    // Probe colors at the top center and 4px below it.
    normal_pixels: [u32; 2],
    hover_pixels: [u32; 2],
    focus_pixels: [u32; 2],
}

/// Original by danilppzz (Uiverse.io, MIT); see evidence/parity/galaxy/LICENSE.
const WET_APE: ButtonSample = ButtonSample {
    title: "Galaxy · wet-ape-7",
    label: "Submit",
    size: PhysicalSize::new(148, 86),
    origin: [22.0, 20.0],
    width: None,
    height: None,
    padding: [25.0, 15.0, 25.0, 15.0],
    radius: 8.0,
    font_size: 16.0,
    font_family: "Arial, sans-serif",
    italic: false,
    cursor: CursorStyle::Pointer,
    background: Color::rgb(41, 41, 41),
    foreground: WHITE,
    classes: "ring-1 ring-[#3e3e3e] hover:ring-white",
    raised_shadow: None,
    decorate: std::convert::identity,
    corner_pixel: 0x00ff_ffff,
    normal_pixels: [0x003e_3e3e, 0x0029_2929],
    focus_outline: None,
    auto_outline_offset: 0.0,
    hover_pixels: [0x00ff_ffff, 0x0029_2929],
    focus_pixels: [0x0010_1010, 0x0029_2929],
};

/// Original by AhSiber (Uiverse.io, MIT); CSS padding plus the 1px border.
const GREAT_GECKO: ButtonSample = ButtonSample {
    title: "Galaxy · great-gecko-98",
    label: "Button",
    size: PhysicalSize::new(196, 86),
    origin: [8.0, 8.0],
    width: None,
    height: None,
    padding: [13.0, 11.0, 15.0, 11.0],
    radius: 5.0,
    font_size: 17.0,
    font_family: "Arial, sans-serif",
    italic: true,
    cursor: CursorStyle::Default,
    background: WHITE,
    foreground: SEA_GREEN,
    classes: "ring-1 ring-[#2e8b57] hover:bg-[#2e8b57] hover:text-white",
    raised_shadow: None,
    decorate: std::convert::identity,
    corner_pixel: 0x00ff_ffff,
    normal_pixels: [0x002e_8b57, 0x00ff_ffff],
    focus_outline: None,
    auto_outline_offset: 0.0,
    hover_pixels: [0x002e_8b57, 0x002e_8b57],
    focus_pixels: [0x0010_1010, 0x00ff_ffff],
};

/// Original by mrhyddenn (Uiverse.io, MIT).
const CUDDLY_ZEBRA: ButtonSample = ButtonSample {
    title: "Galaxy · cuddly-zebra-68",
    label: "MacOS Button",
    size: PhysicalSize::new(196, 86),
    origin: [8.0, 8.0],
    width: Some(150.0),
    height: None,
    padding: [12.0, 4.0, 12.0, 4.0],
    radius: 7.0,
    font_size: 17.0,
    // Platform sans-serif observed in the Windows Chrome reference capture.
    font_family: "Microsoft YaHei, sans-serif",
    italic: false,
    cursor: CursorStyle::Default,
    background: Color::rgb(79, 174, 252),
    foreground: WHITE,
    classes: "bg-[linear-gradient(#4faefc,#006bff)] focus:bg-[linear-gradient(#44aefc,#026bff)]",
    raised_shadow: None,
    decorate: std::convert::identity,
    corner_pixel: 0x00ff_ffff,
    focus_outline: Some((Color::rgb(79, 174, 252), 3.0)),
    auto_outline_offset: 0.0,
    normal_pixels: [0x004e_adfc, 0x0043_a4fc],
    hover_pixels: [0x004e_adfc, 0x0043_a4fc],
    focus_pixels: [0x0043_adfc, 0x003a_a4fc],
};

/// Original by suda-code (Uiverse.io, MIT). Resting border box from the pinned Chrome capture.
const UNLUCKY_TIGER: ButtonSample = ButtonSample {
    title: "Galaxy · unlucky-tiger-39",
    label: "Duolingo Button",
    size: PhysicalSize::new(196, 86),
    origin: [8.0, 8.0],
    width: None,
    height: None,
    padding: [16.0, 15.0, 16.0, 15.0],
    radius: 12.0,
    font_size: 18.0,
    font_family: "Arial, sans-serif",
    italic: false,
    cursor: CursorStyle::Pointer,
    background: Color::rgb(88, 204, 2),
    foreground: WHITE,
    classes: "",
    raised_shadow: Some((4.0, Color::rgb(88, 167, 0))),
    decorate: std::convert::identity,
    corner_pixel: 0x00ff_ffff,
    focus_outline: None,
    auto_outline_offset: 1.0,
    normal_pixels: [0x0058_cc02; 2],
    hover_pixels: [0x0058_cc02; 2],
    focus_pixels: [0x0010_1010, 0x0058_cc02],
};

/// Original by amralashi (Uiverse.io, MIT); CSS angle changes while hovered.
const FAT_MULE: ButtonSample = ButtonSample {
    title: "Galaxy · fat-mule-63",
    label: "Button",
    size: PhysicalSize::new(196, 86),
    origin: [8.0, 8.0],
    width: Some(160.0),
    height: Some(48.0),
    padding: [6.0, 1.0, 6.0, 1.0],
    radius: 48.0,
    font_size: 16.0,
    font_family: "Arial, sans-serif",
    italic: false,
    cursor: CursorStyle::Default,
    background: Color::rgb(128, 0, 128),
    foreground: WHITE,
    classes: "bg-[linear-gradient(135deg,purple,pink,blue,aqua)] hover:bg-[linear-gradient(100deg,purple,pink,blue,aqua)] font-semibold",
    raised_shadow: None,
    decorate: std::convert::identity,
    corner_pixel: 0x00ff_ffff,
    focus_outline: None,
    auto_outline_offset: 1.0,
    normal_pixels: [0x00d4_a0d4, 0x00c5_95d7],
    hover_pixels: [0x0090_6ce2, 0x008d_6ae2],
    focus_pixels: [0x0010_1010, 0x00c5_95d7],
};

/// Original by Artahs (Uiverse.io, MIT); reference box includes a 3px border.
const YELLOW_SKUNK: ButtonSample = ButtonSample {
    title: "Galaxy · yellow-skunk-98",
    label: "Enter the game",
    size: PhysicalSize::new(240, 86),
    origin: [8.0, 8.0],
    width: Some(200.0),
    height: Some(50.0),
    padding: [9.0, 4.0, 9.0, 4.0],
    radius: 7.0,
    font_size: 16.0,
    font_family: "Arial, sans-serif",
    italic: false,
    cursor: CursorStyle::Pointer,
    background: Color::rgb(115, 6, 3),
    foreground: Color::rgb(255, 201, 0),
    classes: "ring-3 ring-[#5b5958] hover:bg-[#a50000] font-semibold",
    raised_shadow: None,
    decorate: |button| {
        let black = Color::rgb(0, 0, 0).into();
        button
            .box_shadows([
                BoxShadow::Inset(ShadowSpec::new([0.0; 2], 1.5, 2.0, black)),
                BoxShadow::Outset(ShadowSpec::new([0.0; 2], 15.0, 3.0, black)),
            ])
            .text_shadow([2.0, 1.0], black)
    },
    corner_pixel: 0x00b5_b5b5,
    focus_outline: None,
    auto_outline_offset: 0.0,
    normal_pixels: [0x005b_5958, 0],
    hover_pixels: [0x005b_5958, 0],
    focus_pixels: [0x0010_1010, 0],
};

impl ButtonSample {
    fn view(&self, activate: impl Fn() + 'static) -> Element {
        let [l, t] = self.origin;
        let [pl, pt, pr, pb] = self.padding;
        let mut button_layout = Style::default();
        button_layout.padding.left = length(pl);
        button_layout.padding.right = length(pr);
        button_layout.padding.top = length(pt);
        button_layout.padding.bottom = length(pb);
        if let Some(width) = self.width {
            button_layout.size.width = length(width);
        }
        if let Some(height) = self.height {
            button_layout.size.height = length(height);
        }
        let button = Element::browser_button(self.label, activate)
            .key(BUTTON)
            .cursor(self.cursor)
            .layout(button_layout)
            .radius(self.radius)
            .font_family(self.font_family)
            .font_size(self.font_size)
            .italic(self.italic)
            .background(self.background.into())
            .foreground(self.foreground.into())
            .classes(self.classes);
        let button = (self.decorate)(button);
        let button = if let Some((depth, shade)) = self.raised_shadow {
            button
                .shadow(ShadowSpec::new([0.0, depth], 0.0, 0.0, shade.into()))
                .press_travel([0.0, depth])
        } else {
            button
        };
        let button = if let Some((color, width)) = self.focus_outline {
            button.focus_outline(FocusRingSpec::new(color, width, width, self.radius + width))
        } else {
            let offset = self.auto_outline_offset;
            button.focus_ring(
                FocusRingSpec::new(FOCUS, 2.0, offset, self.radius + offset).with_halo(WHITE, 1.0),
            )
        };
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
    let ui = host.ui_mut().context("mounted view")?;
    let button = ui.find_by_key(BUTTON).context("sample button")?;
    let [l, t, r, b] = ui.bounds(button).context("button geometry")?.edges();
    assert_eq!([l, t], sample.origin);
    assert_eq!(ui.visible_bounds(button), ui.bounds(button));
    if let Some(width) = sample.width {
        assert_eq!(r - l, width);
    }
    if let Some(height) = sample.height {
        assert_eq!(b - t, height);
    }
    if let Some(dir) = output {
        std::fs::write(
            dir.join("apex-box.json"),
            format!("{:?}\n", [l, t, r - l, b - t]),
        )?;
    }
    let [x, y] = [(l + r) * 0.5, (t + b) * 0.5];
    let inside = Some(Point::new(f64::from(x), f64::from(y)));
    let [x, top] = [x as usize, t as usize];
    let depth = sample.raised_shadow.map_or(0.0, |(depth, _)| depth);
    let active_top = (t + depth) as usize;
    let colors = |window: &HeadlessWindow, y| [pixel(window, x, y), pixel(window, x, y + 4)];
    let assert_colors_close = |actual: [u32; 2], expected: [u32; 2], tol: u8| {
        for (a, e) in actual.into_iter().zip(expected) {
            for shift in [16, 8, 0] {
                let ca = ((a >> shift) & 0xff) as u8;
                let ce = ((e >> shift) & 0xff) as u8;
                assert!(
                    ca.abs_diff(ce) <= tol,
                    "color mismatch: actual={a:#08x} expected={e:#08x} (tol={tol})"
                );
            }
        }
    };
    // 固定高度按钮逐位比对；自适应字体高度按钮（height == None）在不同 OS 系统字体下
    // 线性渐变垂直跨度会有 1~2px 高度差异，允许微小渐变采样容差。
    let color_tol = if sample.height.is_none() && sample.classes.contains("linear-gradient") {
        8
    } else {
        0
    };
    assert_colors_close(colors(&window, top), sample.normal_pixels, color_tol);
    let resting_exterior = pixel(&window, x, top - 1);
    if let Some((_, shade)) = sample.raised_shadow {
        assert_eq!(pixel(&window, x, b as usize + 1), shade.rgb32());
    }
    assert_eq!(pixel(&window, l as usize, top), sample.corner_pixel);
    assert_eq!(
        pixel(
            &window,
            *size.width() as usize - 1,
            *size.height() as usize - 1
        ),
        0x00ff_ffff
    );
    assert!(!window.render()?);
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
    assert_colors_close(colors(&window, top), sample.hover_pixels, color_tol);
    host.ui_mut()
        .context("mounted view")?
        .pointer_input(PointerInput::Down { extend: false }, inside)?;
    let check_outline = |window: &HeadlessWindow, top: usize, keyboard: bool| {
        if let Some((color, width)) = sample.focus_outline {
            assert_eq!(pixel(window, x, top - width as usize), color.rgb32());
            assert_eq!(pixel(window, x, top - 1), color.rgb32());
            assert_eq!(pixel(window, x, top - width as usize - 1), WHITE.rgb32());
        } else if keyboard {
            let edge = top - sample.auto_outline_offset as usize;
            let bottom = edge + (b - t) as usize + 2 * sample.auto_outline_offset as usize;
            for y in [edge, edge + 1, bottom - 2, bottom - 1] {
                assert_eq!(pixel(window, x, y), FOCUS.rgb32());
            }
            for y in [edge - 1, bottom] {
                assert_eq!(pixel(window, x, y), WHITE.rgb32());
            }
        } else {
            let expected = if depth > 0.0 && top == active_top {
                WHITE.rgb32()
            } else {
                resting_exterior
            };
            assert_eq!(pixel(window, x, top - 1), expected);
        }
    };
    frame(&mut host, &mut window, "pressed")?;
    assert_colors_close(
        colors(&window, active_top),
        if sample.focus_outline.is_some() {
            sample.focus_pixels
        } else {
            sample.hover_pixels
        },
        color_tol,
    );
    check_outline(&window, active_top, false);
    assert_eq!(count.get(), 0);
    let ui = host.ui_mut().context("mounted view")?;
    if depth != 0.0 {
        assert_eq!(pixel(&window, x, b as usize + 1), sample.background.rgb32());
        assert_eq!(pixel(&window, x, (b + depth) as usize + 1), WHITE.rgb32());
        let pressed = access
            .update(ui, sample.title, 1.0)
            .context("changed accessible bounds")?;
        let bounds = pressed
            .nodes
            .iter()
            .find(|(id, _)| id == accessible)
            .and_then(|(_, n)| n.bounds())
            .context("button bounds")?;
        assert_eq!(
            [bounds.y0, bounds.y1],
            [f64::from(t + depth), f64::from(b + depth)]
        );
    }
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
    assert_colors_close(colors(&window, top), sample.focus_pixels, color_tol);
    check_outline(&window, top, true);
    assert!(
        host.ui_mut()
            .context("mounted view")?
            .hold_browser_button_space(button)
    );
    frame(&mut host, &mut window, "space")?;
    assert_colors_close(colors(&window, active_top), sample.focus_pixels, color_tol);
    check_outline(&window, active_top, true);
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
    if depth != 0.0 {
        // Chrome checks pointer-up against the translated box, not the pre-press box.
        let top_edge = Some(Point::new(x as f64, f64::from(t + depth * 0.5)));
        let bottom_edge = Some(Point::new(x as f64, f64::from(b + depth * 0.5)));
        for (down, up, expected) in [(top_edge, top_edge, 3), (inside, bottom_edge, 4)] {
            window.update_scene(|scene| host.sync(scene, size, 1.0))?;
            host.ui_mut()
                .context("mounted view")?
                .pointer_input(PointerInput::Down { extend: false }, down)?;
            window.update_scene(|scene| host.sync(scene, size, 1.0))?;
            host.ui_mut()
                .context("mounted view")?
                .pointer_input(PointerInput::Up, up)?;
            assert_eq!(count.get(), expected);
        }
    }
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let mut command = args.next();
    let sample = if command.as_deref() == Some(std::ffi::OsStr::new("--sample")) {
        let sample = match args.next().as_deref().and_then(std::ffi::OsStr::to_str) {
            Some("wet-ape-7") => &WET_APE,
            Some("great-gecko-98") => &GREAT_GECKO,
            Some("cuddly-zebra-68") => &CUDDLY_ZEBRA,
            Some("unlucky-tiger-39") => &UNLUCKY_TIGER,
            Some("fat-mule-63") => &FAT_MULE,
            Some("yellow-skunk-98") => &YELLOW_SKUNK,
            _ => anyhow::bail!(
                "expected --sample wet-ape-7, great-gecko-98, cuddly-zebra-68, unlucky-tiger-39, fat-mule-63, or yellow-skunk-98"
            ),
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
                        if probe {
                            use std::io::Write as _;
                            let _ = writeln!(std::io::stdout().lock(), "activate");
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
fn intrinsic_button_sizes_follow_the_font_size() -> anyhow::Result<()> {
    let bounds = |sample: ButtonSample| -> anyhow::Result<[f32; 4]> {
        let mut host = ViewHost::new(Reactive::default(), move || sample.view(|| {}));
        let mut window = HeadlessWindow::new(WET_APE.size, WHITE);
        window.update_scene(|scene| host.sync(scene, WET_APE.size, 1.0))?;
        let ui = host.ui().context("mounted view")?;
        let button = ui.find_by_key(BUTTON).context("sample button")?;
        Ok(ui.bounds(button).context("button geometry")?.edges())
    };
    let normal = bounds(WET_APE)?;
    let smaller = bounds(ButtonSample {
        font_size: 10.0,
        ..WET_APE
    })?;
    assert_eq!(normal[..2], smaller[..2]);
    assert!(
        normal[2] > smaller[2] && normal[3] > smaller[3],
        "{normal:?} vs {smaller:?}"
    );
    Ok(())
}

#[test]
fn submit_sample() -> anyhow::Result<()> {
    capture(&WET_APE, None)
}

#[test]
fn great_gecko_sample() -> anyhow::Result<()> {
    capture(&GREAT_GECKO, None)
}

#[test]
fn cuddly_zebra_sample() -> anyhow::Result<()> {
    capture(&CUDDLY_ZEBRA, None)
}

#[test]
fn unlucky_tiger_sample() -> anyhow::Result<()> {
    capture(&UNLUCKY_TIGER, None)
}

#[test]
fn fat_mule_sample() -> anyhow::Result<()> {
    capture(&FAT_MULE, None)
}

#[test]
fn yellow_skunk_sample() -> anyhow::Result<()> {
    capture(&YELLOW_SKUNK, None)
}
