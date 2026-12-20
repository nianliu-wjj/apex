//! Component software snapshots. Candidates never write into the reviewed baseline tree.

use std::fs::{self, File};
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};
use apex::components::widgets::{
    BaseState, CheckboxModel, IconButtonShape, Variant, WidgetSize, button_view, checkbox_view,
    icon_button_view,
};
use apex::components::{
    ColorToken, ConfigOverrides, Element, PointerInput, ThemePreset, Ui, UiConfig,
};
use apex::core::{PhysicalSize, Point};
use apex::runtime::{HeadlessWindow, Primitive};
use apex::text::TextSystem;
use apex_test::{GoldenDiff, GoldenReport, compare_golden};
use image::{ImageEncoder, codecs::png::PngEncoder};

const SIZE: PhysicalSize = PhysicalSize::new(144, 64);
const SCALE: f32 = 1.0;
const THEMES: [(&str, ThemePreset); 4] = [
    ("fluentLight", ThemePreset::Light),
    ("fluentDark", ThemePreset::Dark),
    ("elementPlusLight", ThemePreset::ElementPlusLight),
    ("naiveUiLight", ThemePreset::NaiveUiLight),
];

#[derive(Clone, Copy)]
enum Fixture {
    Button,
    IconButton,
    CheckBox,
}

impl Fixture {
    fn name(self) -> &'static str {
        match self {
            Self::Button => "Button",
            Self::IconButton => "IconButton",
            Self::CheckBox => "CheckBox",
        }
    }

    fn states(self) -> &'static [(&'static str, VisualState)] {
        match self {
            Self::Button | Self::IconButton => &BUTTON_STATES,
            Self::CheckBox => &CHECK_BOX_STATES,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum VisualState {
    Default,
    Hover,
    Active,
    Focus,
    Disabled,
    Loading,
    Error,
    Selected,
    Indeterminate,
    SelectedDisabled,
}

const BUTTON_STATES: [(&str, VisualState); 8] = {
    use VisualState::*;
    [
        ("default", Default),
        ("hover", Hover),
        ("active", Active),
        ("focus", Focus),
        ("disabled", Disabled),
        ("loading", Loading),
        ("error", Error),
        ("selected", Selected),
    ]
};

const CHECK_BOX_STATES: [(&str, VisualState); 8] = {
    use VisualState::*;
    [
        ("default", Default),
        ("hover", Hover),
        ("active", Active),
        ("focus", Focus),
        ("disabled", Disabled),
        ("selected", Selected),
        ("indeterminate", Indeterminate),
        ("selected-disabled", SelectedDisabled),
    ]
};

fn text_system(font: &[u8]) -> Result<(TextSystem, String)> {
    let mut text = TextSystem::without_system_fonts();
    let face = text.register_font_with_alias(font.to_vec(), "sans-serif")?;
    assert_eq!(text.resolve_font_alias("sans-serif"), Some(face.as_str()));
    Ok((text, face))
}

fn render_component(
    fixture: Fixture,
    preset: ThemePreset,
    state: VisualState,
    font: &[u8],
) -> Result<Vec<u32>> {
    let config = UiConfig::merge(
        &UiConfig::new(),
        &ConfigOverrides::new().theme_preset(preset),
    );
    let canvas = config.theme().color(ColorToken::Canvas);
    let mut window = HeadlessWindow::new(SIZE, canvas);
    window.set_scale_factor(SCALE)?;
    let mut ui = Ui::new(window.scene_mut(), text_system(font)?.0)?;
    use VisualState::*;
    let model = BaseState::new()
        .with_disabled(matches!(state, Disabled))
        .with_loading(matches!(state, Loading))
        .with_invalid(matches!(state, Error))
        .with_selected(matches!(state, Selected));
    let component = match fixture {
        Fixture::Button => button_view(
            "Save",
            Variant::Primary,
            WidgetSize::Md,
            model,
            &config,
            || {},
        ),
        Fixture::IconButton => icon_button_view(
            "É",
            "Accents",
            WidgetSize::Md,
            IconButtonShape::Circle,
            model,
            &config,
            || {},
        )?,
        Fixture::CheckBox => checkbox_view(
            "Sync",
            CheckboxModel::new(matches!(state, Selected | SelectedDisabled))
                .indeterminate(matches!(state, Indeterminate))
                .disabled(matches!(state, Disabled | SelectedDisabled)),
            &config,
            || {},
        ),
    };
    let key = fixture.name();
    ui.set_view(
        window.scene_mut(),
        Element::column([component.key(key)])
            .padding(12.0)
            .theme(config.theme()),
    )?;
    ui.sync(window.scene_mut(), SIZE, f64::from(SCALE))?;
    let id = ui.find_by_key(key).context("component not mounted")?;
    let bounds = ui.bounds(id).context("component did not lay out")?;
    let [left, top, right, bottom] = bounds.edges().map(f64::from);
    let center = Point::new(left.midpoint(right), top.midpoint(bottom));
    match state {
        Hover | Active => {
            assert_eq!(ui.hit_test(center), Some(id));
            assert!(ui.pointer_input(PointerInput::Move, Some(center))?);
            if matches!(state, Active) {
                assert!(ui.pointer_input(PointerInput::Down { extend: false }, Some(center))?);
            }
        }
        Focus => {
            assert!(ui.focus_next(false));
            assert_eq!(ui.focused(), Some(id));
        }
        _ => {}
    }
    ui.sync(window.scene_mut(), SIZE, f64::from(SCALE))?;
    assert!(
        window
            .scene()
            .paint_items()
            .iter()
            .any(|item| matches!(item.draw(),
                Primitive::Image(glyph) if glyph.bounds().intersect(bounds).is_some()
            )),
        "{preset:?}: {key} glyph did not paint"
    );
    assert!(window.render()?);
    assert!(!window.render()?);
    let (rest, over, down) = match fixture {
        Fixture::Button => (ColorToken::Action, ColorToken::Hover, ColorToken::Pressed),
        Fixture::IconButton | Fixture::CheckBox => (
            ColorToken::Subtle,
            ColorToken::SubtleHover,
            ColorToken::SubtlePressed,
        ),
    };
    let fill = config.theme().color(match state {
        Default | Focus | Indeterminate => rest,
        Hover => over,
        Active => down,
        Disabled | Loading | SelectedDisabled => ColorToken::Disabled,
        Error => ColorToken::Danger,
        Selected => ColorToken::Selected,
    });
    let pixel = |x: f64, y: f64| window.pixels()[y as usize * *SIZE.width() as usize + x as usize];
    if matches!(fixture, Fixture::IconButton) {
        assert_eq!((right - left, bottom - top), (32.0, 32.0));
        assert_eq!(
            pixel(left + 3.0, top + 3.0),
            canvas.rgb32(),
            "{preset:?}/{state:?}: circle corner inside the focus border"
        );
    }
    let fill_pixel = match fixture {
        // The compact glyph raster can touch the top sample; use its side padding.
        Fixture::CheckBox => pixel(left + 3.0, *center.y()),
        _ => pixel(*center.x(), top + 3.0),
    };
    assert_eq!(
        fill_pixel,
        fill.rgb32(),
        "{preset:?}/{state:?}: {key} fill outside the glyphs"
    );
    if matches!(state, Focus) {
        assert_eq!(
            pixel(*center.x(), top + 1.0),
            config.theme().color(ColorToken::Focus).rgb32(),
            "focus ring"
        );
    }
    Ok(window.pixels().to_vec())
}

fn fingerprint(font: &[u8], face: &str) -> Result<(String, String)> {
    let output = if cfg!(target_os = "windows") {
        Command::new("cmd.exe").args(["/d", "/c", "ver"]).output()?
    } else if cfg!(target_os = "macos") {
        Command::new("sw_vers").arg("-productVersion").output()?
    } else {
        Command::new("uname").args(["-s", "-r"]).output()?
    };
    ensure!(
        output.status.success(),
        "OS version query failed: {:?}",
        output.status
    );
    let version = String::from_utf8_lossy(&output.stdout);
    ensure!(!version.trim().is_empty(), "empty OS version");
    let font_digest = font.iter().fold(0xcbf29ce484222325_u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
    });
    let dpi = 96.0 * SCALE;
    let os = std::env::consts::OS;
    let arch = std::env::consts::ARCH;
    let identity = format!(
        "{os}-{}-{arch}-{dpi}dpi-{face}-{font_digest:016x}-apex-software",
        version.trim()
    );
    let id: String = identity
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let manifest = format!(
        "fingerprint: {id}\nOS: {os} {}\narch: {arch}\nDPI: {dpi} (headless scale {SCALE})\nfont: sans-serif => {face} (fixture FNV-1a {font_digest:016x}; no system fonts)\nbackend: apex-software\n",
        version.trim()
    );
    Ok((id, manifest))
}

/// Compare exact RGB (no channel tolerance or masks), and enforce the ratio per state image.
fn within_budget(report: &GoldenReport) -> bool {
    report.compared_pixels() > 0
        && report.compared_pixels() == report.total_pixels()
        && report.mismatch_pixels() <= report.compared_pixels() / 200
}

fn write_candidate(path: &Path, pixels: &[u32]) -> Result<()> {
    let rgb: Vec<_> = pixels
        .iter()
        .flat_map(|pixel| [(pixel >> 16) as u8, (pixel >> 8) as u8, *pixel as u8])
        .collect();
    PngEncoder::new(File::create_new(path)?).write_image(
        &rgb,
        *SIZE.width(),
        *SIZE.height(),
        image::ExtendedColorType::Rgb8,
    )?;
    Ok(())
}

#[expect(
    clippy::print_stderr,
    reason = "provides exact PNG, fingerprint and diff evidence when explicitly requested"
)]
fn check_reviewed(path: &Path, pixels: &[u32]) -> Result<()> {
    let expected = image::open(path)
        .with_context(|| {
            format!(
                "missing or unreadable reviewed baseline: {}",
                path.display()
            )
        })?
        .to_rgb8();
    ensure!(
        expected.dimensions() == (*SIZE.width(), *SIZE.height()),
        "{}: dimensions {:?}",
        path.display(),
        expected.dimensions()
    );
    let expected: Vec<_> = expected
        .pixels()
        .map(|rgb| u32::from_be_bytes([0, rgb[0], rgb[1], rgb[2]]))
        .collect();
    let report = compare_golden(SIZE, pixels, &expected, &GoldenDiff::new(0));
    let ratio = report.mismatch_pixels() as f64 / report.total_pixels() as f64;
    eprintln!(
        "reviewed {}: diffRatio={ratio:.8} {report:?}",
        path.display()
    );
    ensure!(
        within_budget(&report),
        "{}: diffRatio={ratio:.8} exceeds 0.005 or pixels missing",
        path.display()
    );
    Ok(())
}

#[test]
fn button_four_themes_eight_states() -> Result<()> {
    check_component(Fixture::Button)
}

#[test]
fn icon_button_four_themes_eight_states() -> Result<()> {
    check_component(Fixture::IconButton)
}

#[test]
fn check_box_four_themes_eight_states() -> Result<()> {
    check_component(Fixture::CheckBox)
}

#[expect(
    clippy::print_stderr,
    reason = "reports candidate paths separately from reviewed pixel comparisons"
)]
fn check_component(fixture: Fixture) -> Result<()> {
    let component = fixture.name();
    let mode = match std::env::var("APEX_COMPONENT_GOLDEN") {
        Err(std::env::VarError::NotPresent) => None,
        value => Some(value?),
    };
    let explicit_font;
    let font = if let Some("candidate" | "check") = mode.as_deref() {
        let path = std::env::var_os("APEX_COMPONENT_GOLDEN_FONT")
            .context("set APEX_COMPONENT_GOLDEN_FONT to the font file used for the golden run")?;
        explicit_font = fs::read(&path).with_context(|| format!("reading font {path:?}"))?;
        explicit_font.as_slice()
    } else {
        // Synthetic glyphs are sufficient for the CI smoke test, but never used as review art.
        font_test_data::AHEM
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let directory = match mode.as_deref() {
        None => None,
        Some("candidate" | "check") => {
            let (id, manifest) = fingerprint(font, &text_system(font)?.1)?;
            eprintln!("{manifest}");
            let directory = if mode.as_deref() == Some("candidate") {
                let staging = root.join("target/component-golden-candidates");
                fs::create_dir_all(&staging)?;
                let run = staging.join(format!(
                    "{}-{}-{}",
                    component.to_ascii_lowercase(),
                    std::process::id(),
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)?
                        .as_secs()
                ));
                fs::create_dir(&run)?;
                let directory = run.join(id);
                fs::create_dir(&directory)?;
                fs::write(directory.join("fingerprint.txt"), manifest)?;
                directory
            } else {
                let path = root.join("tests/goldens/components").join(id);
                ensure!(
                    path.is_dir(),
                    "no reviewed baseline for this fingerprint: {}; use candidate mode to build new PNGs for review",
                    path.display()
                );
                ensure!(
                    fs::read_to_string(path.join("fingerprint.txt"))? == manifest,
                    "reviewed baseline fingerprint mismatch: {}",
                    path.display()
                );
                path
            };
            Some(directory)
        }
        Some(other) => bail!("unknown APEX_COMPONENT_GOLDEN mode: {other}"),
    };
    let mut failed = Vec::new();
    for (name, preset) in THEMES {
        let directory = directory
            .as_ref()
            .map(|base| base.join(name).join(component));
        let candidate = mode.as_deref() == Some("candidate");
        if let Some(directory) = directory.as_ref().filter(|_| candidate) {
            fs::create_dir_all(directory)?;
        }
        let mut states = Vec::new();
        for &(label, state) in fixture.states() {
            let actual = render_component(fixture, preset, state, font)
                .with_context(|| format!("{name}/{component}/{label}"))?;
            let repeat = render_component(fixture, preset, state, font)?;
            let report = compare_golden(SIZE, &actual, &repeat, &GoldenDiff::new(0));
            assert!(
                report.passed() && within_budget(&report),
                "{name}/{component}/{label}: repeat {report:?}"
            );
            assert!(
                !states.contains(&actual),
                "{name}/{component}/{label} duplicates another state"
            );
            if let Some(directory) = &directory {
                let path = directory.join(format!("{label}.png"));
                if candidate {
                    write_candidate(&path, &actual)?;
                    eprintln!(
                        "UNREVIEWED {}: identical fresh software renders ({}/{} mismatches); not a baseline comparison",
                        path.display(),
                        report.mismatch_pixels(),
                        report.compared_pixels()
                    );
                } else if let Err(error) = check_reviewed(&path, &actual) {
                    failed.push(error.to_string());
                }
            }
            states.push(actual);
        }
    }
    ensure!(
        failed.is_empty(),
        "reviewed golden check failed:\n{}",
        failed.join("\n")
    );
    Ok(())
}

#[test]
fn pixel_budget_rejects_a_larger_ratio_and_incomplete_comparisons() {
    let size = PhysicalSize::new(200, 1);
    let expected = [0; 200];
    let mut actual = expected;
    let diff = GoldenDiff::new(0);
    actual[0] = 1;
    assert!(within_budget(&compare_golden(
        size, &actual, &expected, &diff
    )));
    actual[1] = 1;
    assert!(!within_budget(&compare_golden(
        size, &actual, &expected, &diff
    )));
    assert!(!within_budget(&compare_golden(size, &[], &expected, &diff)));
    assert!(!within_budget(&compare_golden(
        PhysicalSize::new(0, 0),
        &[],
        &[],
        &diff
    )));
}
