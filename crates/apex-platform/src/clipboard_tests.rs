use super::*;
use std::borrow::Cow;

struct TextHost;

impl Clipboard for TextHost {
    fn read_text(&mut self) -> Result<String, ClipboardError> {
        Err(ClipboardError::ContentNotAvailable)
    }

    fn write_text(&mut self, _: &str) -> Result<(), ClipboardError> {
        Ok(())
    }

    fn write_html(&mut self, _: &str, _: Option<&str>) -> Result<(), ClipboardError> {
        Ok(())
    }

    fn read_files(&mut self) -> Result<Vec<PathBuf>, ClipboardError> {
        Err(ClipboardError::ContentNotAvailable)
    }
}

#[test]
fn image_dimensions_and_rgba_length_are_checked_before_native_write() {
    for (width, height, length) in [
        (0, 2, 0),
        (2, 0, 0),
        (usize::MAX, 2, 0),
        (usize::MAX / 2, 1, 0),
        (2, 2, 15),
        (2, 2, 17),
    ] {
        let image = ClipboardImage {
            width,
            height,
            bytes: vec![0; length].into(),
        };
        assert!(matches!(
            validate_image(&image),
            Err(ClipboardError::ConversionFailure)
        ));
    }
    let pixels = [255, 0, 0, 128, 0, 255, 0, 255];
    let image = ClipboardImage {
        width: 2,
        height: 1,
        bytes: Cow::Borrowed(&pixels),
    };
    assert!(validate_image(&image).is_ok());
    assert!(validate_image(&image.to_owned_img()).is_ok());
}

#[test]
fn existing_text_hosts_report_images_as_unsupported() {
    let mut host = TextHost;
    assert!(matches!(
        host.read_image(),
        Err(ClipboardError::ClipboardNotSupported)
    ));
    assert!(matches!(
        host.write_image(ClipboardImage {
            width: 1,
            height: 1,
            bytes: vec![0; 4].into()
        }),
        Err(ClipboardError::ClipboardNotSupported)
    ));
    assert!(host.write_text("text host still works").is_ok());
}

#[cfg(target_os = "windows")]
#[test]
#[ignore = "Set APEX_CLIPBOARD_NATIVE_TEST=1 and run with --ignored to test native clipboard image roundtrip"]
fn windows_native_image_roundtrip_preserves_rgba_and_rejects_bad_pixels()
-> Result<(), ClipboardError> {
    assert_eq!(
        std::env::var("APEX_CLIPBOARD_NATIVE_TEST").as_deref(),
        Ok("1")
    );
    let pixels = [
        255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 0, 17, 34, 51, 200,
    ];
    let mut writer = SystemClipboard::new()?;
    writer.write_image(ClipboardImage {
        width: 2,
        height: 2,
        bytes: Cow::Borrowed(&pixels),
    })?;
    let mut reader = SystemClipboard::new()?;
    let image = reader.read_image()?;
    assert_eq!((image.width, image.height), (2, 2));
    assert_eq!(image.bytes.as_ref(), pixels);
    assert!(matches!(image.bytes, Cow::Owned(_)));

    assert!(matches!(
        writer.write_image(ClipboardImage {
            width: 2,
            height: 2,
            bytes: vec![1; 15].into()
        }),
        Err(ClipboardError::ConversionFailure)
    ));
    let image = reader.read_image()?;
    assert_eq!((image.width, image.height), (2, 2));
    assert_eq!(image.bytes.as_ref(), pixels);
    Ok(())
}
