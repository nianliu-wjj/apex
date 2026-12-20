//! 真实图像与动图组件（打通 `apex-assets` 解码与 LRU 缓存至 `Element::bitmap` 主链路，P1-3）。

use apex::assets::{AnimatedBitmap, DecodeError, ImageCache, decode_animated, decode_bitmap};

use crate::components::{ColorToken, Element, Ui, UiConfig};

/// 将受限安全解码后的静态图像（PNG/JPEG/WebP/GIF/ICO）渲染为原生 [`Element::bitmap`]。
///
/// # Errors
/// 输入超出安全预算（>32 MiB / >4096 px）或格式损坏时返回 [`DecodeError`]。
pub fn image_view(
    accessibility_label: impl Into<String>,
    bytes: &[u8],
    config: &UiConfig,
) -> Result<Element, DecodeError> {
    let bitmap = decode_bitmap(bytes)?;
    Ok(Element::bitmap(bitmap)
        .theme(config.theme())
        .accessibility_label(accessibility_label.into()))
}

/// 带 `Ui::local` 视图级 LRU [`ImageCache`] 复用的图像组件；解码失败时返回错误占位文本。
pub fn image_view_cached(
    ui: &mut Ui,
    key: &str,
    loader: impl FnOnce() -> Result<Vec<u8>, String>,
    config: &UiConfig,
) -> Element {
    let cache = ui.local("apex.widgets.image_cache", ImageCache::default);
    match cache.get_or_decode(key, || {
        let raw = loader()?;
        decode_bitmap(&raw).map_err(|e| e.to_string())
    }) {
        Ok(bitmap) => Element::bitmap(bitmap)
            .theme(config.theme())
            .accessibility_label(key),
        Err(reason) => Element::text(format!("[image error: {reason}]"))
            .foreground(config.theme().color(ColorToken::Danger).into())
            .accessibility_label(format!("{key} failed to load"))
            .theme(config.theme()),
    }
}

/// 动图（GIF / Animated WebP）组件：按帧索引渲染当前帧，`reduced_motion == true` 时冻结首帧。
pub fn animated_image_view(
    accessibility_label: impl Into<String>,
    animated: &AnimatedBitmap,
    frame_index: usize,
    reduced_motion: bool,
    config: &UiConfig,
) -> Element {
    let frames = animated.frames();
    let idx = if reduced_motion || frames.is_empty() {
        0
    } else {
        frame_index % frames.len()
    };
    if let Some(frame) = frames.get(idx) {
        Element::bitmap(frame.bitmap().clone())
            .theme(config.theme())
            .accessibility_label(accessibility_label.into())
    } else {
        Element::text("[empty animation]")
            .theme(config.theme())
            .accessibility_label(accessibility_label.into())
    }
}

/// 一步解码动图字节并渲染指定帧。
///
/// # Errors
/// 当动图字节损坏或超限时返回 [`DecodeError`]。
pub fn animated_image_from_bytes(
    accessibility_label: impl Into<String>,
    bytes: &[u8],
    frame_index: usize,
    reduced_motion: bool,
    config: &UiConfig,
) -> Result<Element, DecodeError> {
    let animated = decode_animated(bytes)?;
    Ok(animated_image_view(
        accessibility_label,
        &animated,
        frame_index,
        reduced_motion,
        config,
    ))
}

/// 异步图像加载三态（`AsyncImage` 组件，`MISSING-FEATURES-REQUIREMENTS.md` & `CREMA-PARITY.md`）。
#[derive(Debug, Clone)]
pub enum AsyncImageState {
    /// 加载中（显示骨架/加载占位）。
    Loading,
    /// 已解码就绪，可直接渲染位图。
    Ready(apex::scene::Bitmap),
    /// 加载或解码失败，附可读错误原因。
    Failed(String),
}

/// 异步图像组件：自动渲染 Loading 占位、Ready 位图或 Failed 错误提示 + 重试按钮。
pub fn async_image_view(
    accessibility_label: impl Into<String>,
    state: &AsyncImageState,
    width: f32,
    height: f32,
    config: &UiConfig,
    on_retry: impl Fn() + 'static,
) -> Element {
    let label = accessibility_label.into();
    match state {
        AsyncImageState::Loading => {
            Element::column([Element::text(config.text_resolved("loading"))
                .foreground_token(ColorToken::TextSecondary)])
            .width(width.max(16.0))
            .height(height.max(16.0))
            .padding(8.0)
            .radius(6.0)
            .background_token(ColorToken::Subtle)
            .accessibility_label(format!("{label}: loading"))
            .theme(config.theme())
        }
        AsyncImageState::Ready(bitmap) => Element::bitmap(bitmap.clone())
            .width(width.max(1.0))
            .height(height.max(1.0))
            .accessibility_label(label)
            .theme(config.theme()),
        AsyncImageState::Failed(reason) => Element::column([
            Element::text(format!("{}: {reason}", config.text_resolved("error")))
                .foreground_token(ColorToken::Danger),
            crate::components::widgets::button_view(
                config.text_resolved("retry"),
                crate::components::widgets::Variant::Secondary,
                crate::components::widgets::WidgetSize::Sm,
                crate::components::widgets::BaseState::new(),
                config,
                on_retry,
            ),
        ])
        .width(width.max(80.0))
        .padding(8.0)
        .gap(6.0)
        .radius(6.0)
        .background_token(ColorToken::Surface)
        .accessibility_label(format!("{label}: failed"))
        .theme(config.theme()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apex::core::PhysicalSize;
    use apex::scene::{Primitive, Scene};
    use apex::text::TextSystem;

    fn tiny_png() -> Vec<u8> {
        // 最小合法 1x1 红色 PNG（手工编码通过 apex-assets 解码验证）
        vec![
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
            0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78,
            0x9C, 0x63, 0xF8, 0xCF, 0xC0, 0xF0, 0x1F, 0x00, 0x05, 0x00, 0x01, 0xFF, 0x89, 0x99,
            0x3D, 0x1D, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
        ]
    }

    #[test]
    fn image_view_decodes_png_and_emits_scene_image_quad() -> Result<(), Box<dyn std::error::Error>>
    {
        let png = tiny_png();
        let cfg = UiConfig::default();
        let elem = image_view("red-dot", &png, &cfg)?;
        let mut scene = Scene::default();
        let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
        ui.set_view(&mut scene, elem)?;
        ui.sync(&mut scene, PhysicalSize::new(32, 32), 1.0)?;
        assert!(
            scene
                .paint_items()
                .iter()
                .any(|item| matches!(item.draw(), Primitive::Image(_))),
            "image_view must emit Primitive::Image into Scene"
        );
        // 缓存复用验证：第二次调用不重新执行 loader。
        let mut loads = 0usize;
        let _ = image_view_cached(
            &mut ui,
            "logo",
            || {
                loads += 1;
                Ok(png.clone())
            },
            &cfg,
        );
        let _ = image_view_cached(
            &mut ui,
            "logo",
            || {
                loads += 1;
                Ok(png.clone())
            },
            &cfg,
        );
        assert_eq!(loads, 1);
        Ok(())
    }
}
