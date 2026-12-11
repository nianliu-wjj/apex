use std::sync::{Arc, Barrier};

use anyhow::{Context, bail};
use apex_scene::{Primitive, Scene};
use apex_text::TextSystem;

use super::*;
use crate::{Role, Ui};

const INPUT: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../evidence/parity/qr-code/input.tsv"
));
const MATRICES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../evidence/parity/qr-code/matrices.tsv"
));
const PIXELS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../evidence/parity/qr-code/pixels.tsv"
));

fn hex_bytes(hex: &str) -> anyhow::Result<Vec<u8>> {
    if !hex.len().is_multiple_of(2) {
        bail!("Fixture hex has an incomplete byte");
    }
    hex.as_bytes()
        .chunks_exact(2)
        .map(|pair| Ok(u8::from_str_radix(std::str::from_utf8(pair)?, 16)?))
        .collect()
}

fn encode_fixture(fields: &[&str]) -> anyhow::Result<Result<QrCodeModel, QrCodeError>> {
    if fields.len() != 8 {
        bail!("Invalid input fixture columns");
    }
    let bytes = hex_bytes(fields[2])?;
    let segments = match fields[1] {
        "text" => QrSegment::make_segments(&String::from_utf8(bytes)?),
        "binary" => vec![QrSegment::make_bytes(&bytes)],
        _ => bail!("Unknown fixture payload type"),
    };
    let correction = match fields[3] {
        "L" => QrCodeCorrection::Low,
        "M" => QrCodeCorrection::Medium,
        "Q" => QrCodeCorrection::Quartile,
        "H" => QrCodeCorrection::High,
        _ => bail!("Unknown fixture correction"),
    };
    let boost = match fields[7] {
        "0" => false,
        "1" => true,
        _ => bail!("Invalid fixture boost"),
    };
    Ok(QrCodeModel::encode_advanced(
        &segments,
        correction,
        fields[4].parse()?,
        fields[5].parse()?,
        fields[6].parse()?,
        boost,
    ))
}

fn fixture_model(id: &str) -> anyhow::Result<QrCodeModel> {
    let row = INPUT
        .lines()
        .skip(1)
        .find(|row| row.split('\t').next() == Some(id))
        .context("Missing input fixture")?;
    Ok(encode_fixture(&row.split('\t').collect::<Vec<_>>())??)
}

fn fixture_color(rgb: &str) -> anyhow::Result<Color> {
    let channels = rgb
        .split(',')
        .map(str::parse::<u8>)
        .collect::<Result<Vec<_>, _>>()?;
    if channels.len() != 3 {
        bail!("Invalid RGB fixture");
    }
    Ok(Color::rgb(channels[0], channels[1], channels[2]))
}

#[test]
fn official_105_full_matrices_and_failures() -> anyhow::Result<()> {
    let inputs = INPUT.lines().skip(1).collect::<Vec<_>>();
    let matrices = MATRICES.lines().skip(1).collect::<Vec<_>>();
    assert_eq!(inputs.len(), 105);
    assert_eq!(inputs.len(), matrices.len());
    let mut successful = 0;
    let mut capacity_errors = 0;
    let mut invalid_options = 0;
    for (input, output) in inputs.into_iter().zip(matrices) {
        let fields = input.split('\t').collect::<Vec<_>>();
        let expected = output.split('\t').collect::<Vec<_>>();
        assert_eq!(expected.len(), 9);
        assert_eq!(fields[0], expected[0]);
        let result = encode_fixture(&fields)?;
        match expected[1] {
            "ok" => {
                let model = result?;
                assert_eq!(model.size(), expected[3].parse::<usize>()?, "{}", fields[0]);
                assert_eq!((model.size() - 17) / 4, expected[2].parse::<usize>()?);
                let bits = model
                    .modules()
                    .iter()
                    .map(|dark| if *dark { '1' } else { '0' })
                    .collect::<String>();
                assert_eq!(bits, expected[8], "Full QR matrix: {}", fields[0]);
                assert_eq!(
                    model.modules().iter().filter(|dark| **dark).count(),
                    expected[6].parse::<usize>()?
                );
                successful += 1;
            }
            "too-long" => {
                assert!(
                    matches!(result, Err(QrCodeError::PayloadTooLong)),
                    "{}",
                    fields[0]
                );
                capacity_errors += 1;
            }
            "invalid-options" => {
                assert!(
                    matches!(result, Err(QrCodeError::EncodingOptions)),
                    "{}",
                    fields[0]
                );
                invalid_options += 1;
            }
            _ => bail!("Unknown fixture result"),
        }
    }
    assert_eq!((successful, capacity_errors, invalid_options), (94, 6, 5));
    Ok(())
}

#[test]
fn official_four_complete_rgba_images() -> anyhow::Result<()> {
    let mut checked = 0;
    for row in PIXELS.lines().skip(1) {
        let fields = row.split('\t').collect::<Vec<_>>();
        assert_eq!(fields.len(), 8);
        let model = fixture_model(fields[0])?;
        let options = QrCodeRenderOptions::default()
            .with_module_size(fields[1].parse()?)
            .with_quiet_zone(fields[2].parse()?)
            .with_colors(fixture_color(fields[3])?, fixture_color(fields[4])?);
        let bitmap = model.bitmap(&options)?;
        let width = fields[5].parse::<u32>()?;
        assert_eq!(bitmap.size(), PhysicalSize::new(width, width));
        assert_eq!(bitmap.format(), BitmapFormat::Rgba8Srgb);
        assert_eq!(
            bitmap.bytes(),
            hex_bytes(fields[7])?,
            "Complete RGBA fixture: {}",
            fields[0]
        );
        checked += 1;
    }
    assert_eq!(checked, 4);
    Ok(())
}

#[test]
fn fixed_and_automatic_public_encoding_rejects_invalid_sizes_and_capacity() -> anyhow::Result<()> {
    for count in [0, 1, 20, 22, 64, 178, usize::MAX] {
        assert!(
            matches!(QrCodeModel::encode("APEX", count), Err(QrCodeError::ModuleCount(actual)) if actual == count)
        );
    }
    for version in 1..=40 {
        let size = 17 + version * 4;
        let model = QrCodeModel::encode("APEX", size)?;
        assert_eq!(model.size(), size);
        assert_eq!(model.modules().len(), size * size);
    }
    assert!(QrCodeModel::encode(&"x".repeat(17), 21).is_ok());
    assert!(matches!(
        QrCodeModel::encode(&"x".repeat(18), 21),
        Err(QrCodeError::PayloadTooLong)
    ));
    assert!(matches!(
        QrCodeModel::encode_text(&"x".repeat(2954), QrCodeCorrection::Low),
        Err(QrCodeError::PayloadTooLong)
    ));
    for correction in [
        QrCodeCorrection::Low,
        QrCodeCorrection::Medium,
        QrCodeCorrection::Quartile,
        QrCodeCorrection::High,
    ] {
        let model = QrCodeModel::encode_text("Apex 中文 👩‍💻", correction)?;
        assert!((21..=177).contains(&model.size()));
    }
    Ok(())
}

#[test]
fn render_extent_quiet_zone_and_colors_preserve_allowed_low_contrast() -> anyhow::Result<()> {
    let model = QrCodeModel::encode("APEX", 21)?;
    let options = QrCodeRenderOptions::default();
    assert_eq!(options.module_size(), 4);
    assert_eq!(options.quiet_zone(), 4);
    assert_eq!(options.dark(), Theme::CONTRAST.color(ColorToken::Canvas));
    assert_eq!(options.light(), Theme::CONTRAST.color(ColorToken::Text));
    for invalid in [
        options.with_module_size(0),
        options.with_module_size(142),
        options.with_module_size(u32::MAX),
        options.with_quiet_zone(u32::MAX),
    ] {
        assert!(matches!(
            model.bitmap(&invalid),
            Err(QrCodeError::ImageExtent)
        ));
    }
    let normal = model.bitmap(&options)?;
    assert_eq!(normal.size(), PhysicalSize::new(116, 116));
    assert_eq!(&normal.bytes()[..4], &[255, 255, 255, 255]);
    let first_dark = ((16 * 116 + 16) * 4) as usize;
    assert_eq!(&normal.bytes()[first_dark..first_dark + 4], &[0, 0, 0, 255]);

    let grey = Color::rgb(100, 100, 100);
    let low_contrast = model.bitmap(
        &options
            .with_module_size(1)
            .with_quiet_zone(0)
            .with_colors(grey, grey),
    )?;
    assert_eq!(low_contrast.size(), PhysicalSize::new(21, 21));
    assert!(
        low_contrast
            .bytes()
            .chunks_exact(4)
            .all(|rgba| rgba == [100, 100, 100, 255])
    );
    let reversed = model.bitmap(
        &options
            .with_module_size(1)
            .with_quiet_zone(0)
            .with_colors(options.light(), options.dark()),
    )?;
    assert_eq!(&reversed.bytes()[..4], &[255, 255, 255, 255]);
    Ok(())
}

#[test]
fn bounded_cache_reuses_identity_and_evicts_previous_configuration() -> anyhow::Result<()> {
    let model = QrCodeModel::encode("APEX", 21)?;
    let options = QrCodeRenderOptions::default();
    let original = model.bitmap(&options)?;
    assert_eq!(original, model.bitmap(&options)?);
    assert_eq!(original, model.clone().bitmap(&options)?);
    let other = model.bitmap(&options.with_module_size(2))?;
    assert_ne!(original, other);
    let rebuilt = model.bitmap(&options)?;
    assert_ne!(original, rebuilt);
    assert_eq!(original.bytes(), rebuilt.bytes());
    assert_eq!(rebuilt, model.bitmap(&options)?);
    Ok(())
}

#[test]
fn concurrent_cache_requests_share_one_asset() -> anyhow::Result<()> {
    fn require_send_sync<T: Send + Sync>() {}
    require_send_sync::<QrCodeModel>();
    let model = Arc::new(QrCodeModel::encode("APEX", 21)?);
    let barrier = Arc::new(Barrier::new(4));
    let mut threads = Vec::new();
    for _ in 0..4 {
        let model = Arc::clone(&model);
        let barrier = Arc::clone(&barrier);
        threads.push(std::thread::spawn(move || {
            barrier.wait();
            model.bitmap(&QrCodeRenderOptions::default())
        }));
    }
    let original = model.bitmap(&QrCodeRenderOptions::default())?;
    for thread in threads {
        let frame = thread
            .join()
            .map_err(|_| anyhow::anyhow!("QR cache worker failed"))??;
        assert_eq!(original, frame);
    }
    Ok(())
}

#[test]
fn mounted_view_is_one_accessible_image_and_repeated_builds_keep_scene_stable() -> anyhow::Result<()>
{
    let model = QrCodeModel::encode_text("https://apex.dev", QrCodeCorrection::Medium)?;
    let config = UiConfig::new();
    let bitmap = model.bitmap(&QrCodeRenderOptions::default())?;
    let width = *bitmap.size().width() as f32;
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let view = || -> Result<Element, QrCodeError> {
        Ok(Element::row([qr_code_view(&model, &config)?.key("qr")]))
    };
    ui.set_view(&mut scene, view()?)?;
    ui.sync(&mut scene, PhysicalSize::new(256, 256), 1.0)?;
    let id = ui.find_by_key("qr").context("QR image was not mounted")?;
    assert_eq!(ui.role(id), Some(Role::Image));
    let label = format!("QR code, {} by {} modules", model.size(), model.size());
    assert_eq!(ui.label(id), Some(label.as_str()));
    assert_eq!(
        ui.bounds(id).context("QR image has no bounds")?.size(),
        [width, width]
    );
    let items = scene.paint_items();
    let images = items
        .iter()
        .filter_map(|item| match item.draw() {
            Primitive::Image(image) => Some(image),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(images.len(), 1);
    assert_eq!(images[0].bitmap(), &bitmap);
    assert_eq!(images[0].bounds().size(), [width, width]);
    let revision = scene.revision();
    ui.set_view(&mut scene, view()?)?;
    ui.sync(&mut scene, PhysicalSize::new(256, 256), 1.0)?;
    assert_eq!(ui.find_by_key("qr"), Some(id));
    assert_eq!(scene.revision(), revision);
    ui.sync(&mut scene, PhysicalSize::new(256, 256), 1.0)?;
    assert_eq!(scene.revision(), revision);
    assert!(
        qr_code_view_with_options(
            &model,
            &QrCodeRenderOptions::default().with_module_size(0),
            &config
        )
        .is_err()
    );
    Ok(())
}
