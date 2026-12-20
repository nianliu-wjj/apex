//! AppKit 原生 FFI 桥接模块：仅在 macOS 目标上调用真实 Objective-C / AppKit API，
//! 非 macOS 平台返回显式错误或确定性安全默认值，确保跨平台编译与无头测试稳定。

use core::ffi::c_void;

use crate::platform::ScreenInfo;

use crate::macos::bridge::{BridgeError, MacCapabilities, ResolvedBackdrop};

/// 在 macOS 主线程下枚举所有物理显示器（`NSScreen::screens`）。
///
/// 返回每块屏幕的逻辑坐标 `frame`、可用工作区 `visibleFrame`、
/// `backingScaleFactor`、本地化显示名称以及菜单栏/刘海顶部安全区高度（单位 pt）。
///
/// # Errors
/// - 非 macOS 或非主线程调用：返回 [`BridgeError::UnsupportedPlatform`]；
/// - 系统返回空屏幕数组（无窗口服务器）：返回 [`BridgeError::NoScreens`]。
#[cfg(target_os = "macos")]
pub fn screens() -> Result<Vec<ScreenInfo>, BridgeError> {
    use apex_base::core::Rect;
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSScreen;

    let mtm = MainThreadMarker::new().ok_or(BridgeError::UnsupportedPlatform)?;
    let native_screens = NSScreen::screens(mtm);
    let primary_height = native_screens
        .iter()
        .next()
        .map_or(0.0, |first| first.frame().size.height);
    let mut out = Vec::with_capacity(native_screens.count());
    for (index, screen) in native_screens.iter().enumerate() {
        let frame_raw = screen.frame();
        let visible_raw = screen.visibleFrame();
        let scale = screen.backingScaleFactor();
        // AppKit 坐标原点在主屏左下角（Y 向上），`ScreenInfo` 统一约定 top-down 逻辑坐标（Y 向下）：
        // `top_down_y = primary_height - (raw.origin.y + raw.size.height)`。
        let frame_top_down_y = primary_height - (frame_raw.origin.y + frame_raw.size.height);
        let visible_top_down_y = primary_height - (visible_raw.origin.y + visible_raw.size.height);
        let (Some(frame), Some(work_area)) = (
            Rect::from_xywh(
                frame_raw.origin.x as f32,
                frame_top_down_y as f32,
                frame_raw.size.width as f32,
                frame_raw.size.height as f32,
            ),
            Rect::from_xywh(
                visible_raw.origin.x as f32,
                visible_top_down_y as f32,
                visible_raw.size.width as f32,
                visible_raw.size.height as f32,
            ),
        ) else {
            continue;
        };
        // 屏幕顶边与可见工作区顶边之差即菜单栏/刘海占用的顶部安全区高度。
        let frame_top = frame_raw.origin.y + frame_raw.size.height;
        let visible_top = visible_raw.origin.y + visible_raw.size.height;
        let safe_top = (frame_top - visible_top).max(0.0);
        out.push(ScreenInfo::new(
            index as u32,
            screen.localizedName().to_string(),
            frame,
            work_area,
            scale,
            safe_top,
            None,
            None,
        ));
    }
    if out.is_empty() {
        return Err(BridgeError::NoScreens);
    }
    Ok(out)
}

/// 非 macOS 平台的原生屏幕枚举占位实现，始终返回 [`BridgeError::UnsupportedPlatform`]。
///
/// # Errors
/// 始终返回 [`BridgeError::UnsupportedPlatform`]。
#[cfg(not(target_os = "macos"))]
pub const fn screens() -> Result<Vec<ScreenInfo>, BridgeError> {
    Err(BridgeError::UnsupportedPlatform)
}

/// 通过 `NSProcessInfo` 与 `NSWorkspace` 读取当前 macOS 系统的版本及无障碍偏好能力。
///
/// - `supports_liquid_glass`：`NSProcessInfo::operatingSystemVersion().majorVersion >= 26`；
/// - `reduce_transparency`：`NSWorkspace::accessibilityDisplayShouldReduceTransparency()`；
/// - `reduce_motion`：`NSWorkspace::accessibilityDisplayShouldReduceMotion()`。
#[cfg(target_os = "macos")]
#[must_use]
pub fn capabilities() -> MacCapabilities {
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::NSProcessInfo;

    let version = NSProcessInfo::processInfo().operatingSystemVersion();
    let workspace = NSWorkspace::sharedWorkspace();
    let reduce_transparency = workspace.accessibilityDisplayShouldReduceTransparency();
    let reduce_motion = workspace.accessibilityDisplayShouldReduceMotion();
    let supports_liquid_glass = version.majorVersion >= 26;
    #[cfg(feature = "logging")]
    apex_base::log::info!(
        target: "apex.macos",
        major = version.majorVersion,
        reduce_transparency = reduce_transparency,
        reduce_motion = reduce_motion,
        "AppKit capability probe completed"
    );
    MacCapabilities::custom(
        true,
        true,
        supports_liquid_glass,
        true,
        reduce_transparency,
        reduce_motion,
    )
}

/// 非 macOS 平台返回全关能力描述符。
#[cfg(not(target_os = "macos"))]
#[must_use]
pub const fn capabilities() -> MacCapabilities {
    MacCapabilities::custom(false, false, false, false, false, false)
}

/// 判断当前进程是否为 macOS 前台激活应用（通过 `NSWorkspace::frontmostApplication`）。
#[cfg(target_os = "macos")]
#[must_use]
pub fn is_frontmost_application() -> bool {
    use objc2_app_kit::NSWorkspace;

    let workspace = NSWorkspace::sharedWorkspace();
    let Some(frontmost) = workspace.frontmostApplication() else {
        return false;
    };
    let pid = frontmost.processIdentifier();
    pid == std::process::id() as i32
}

/// 非 macOS 平台恒返回 `false`。
#[cfg(not(target_os = "macos"))]
#[must_use]
pub const fn is_frontmost_application() -> bool {
    false
}

/// 将已解析的 [`ResolvedBackdrop`] 材质应用到指定的原生 `NSView` 指针（来自 `AppKitWindowHandle`）。
///
/// # Safety
/// 调用方须保证：
/// 1. 在 macOS 主线程调用；
/// 2. 若 `ns_view_ptr` 非空，则必须指向当前存活、有效且对齐的 AppKit `NSView` 实例。
///
/// # Errors
/// - 非 macOS、非主线程或传入空指针时返回 [`BridgeError::UnsupportedPlatform`]。
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
pub unsafe fn apply_vibrancy_to_view_ptr(
    ns_view_ptr: *mut c_void,
    resolved: ResolvedBackdrop,
) -> Result<(), BridgeError> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{
        NSAutoresizingMaskOptions, NSView, NSVisualEffectBlendingMode, NSVisualEffectMaterial,
        NSVisualEffectState, NSVisualEffectView, NSWindowOrderingMode,
    };

    let mtm = MainThreadMarker::new().ok_or(BridgeError::UnsupportedPlatform)?;
    if ns_view_ptr.is_null() {
        return Err(BridgeError::UnsupportedPlatform);
    }
    let ResolvedBackdrop::Vibrancy { dark } = resolved else {
        // SolidFallback 无需注入毛玻璃视图；LiquidGlass 由更高版本系统视图或回退层承载。
        return Ok(());
    };
    // SAFETY: 调用方已按函数 `# Safety` 契约保证 `ns_view_ptr` 指向主线程存活且对齐的 `NSView`。
    let host_view = unsafe { &*(ns_view_ptr.cast::<NSView>()) };
    let bounds = host_view.bounds();
    let effect_view = NSVisualEffectView::initWithFrame(mtm.alloc(), bounds);
    let material = if dark {
        NSVisualEffectMaterial::UnderWindowBackground
    } else {
        NSVisualEffectMaterial::WindowBackground
    };
    effect_view.setMaterial(material);
    effect_view.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
    effect_view.setState(NSVisualEffectState::Active);
    effect_view.setAutoresizingMask(
        NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable,
    );
    // 将毛玻璃视图插入到最底层（Below 所有现有子视图），避免遮挡 Apex 自绘渲染层。
    host_view.addSubview_positioned_relativeTo(&effect_view, NSWindowOrderingMode::Below, None);
    Ok(())
}

/// 更新 macOS Dock 图标徽章文本（传 `None` 或空串清除徽章；非 macOS 或非主线程返回错误）。
///
/// # Errors
/// 非 macOS 或非主线程调用时返回 [`BridgeError::UnsupportedPlatform`]。
#[cfg(target_os = "macos")]
pub fn set_dock_badge(label: Option<&str>) -> Result<(), BridgeError> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    use objc2_foundation::NSString;

    let mtm = MainThreadMarker::new().ok_or(BridgeError::UnsupportedPlatform)?;
    let app = NSApplication::sharedApplication(mtm);
    let tile = app.dockTile();
    match label.filter(|text| !text.is_empty()) {
        Some(text) => {
            let ns = NSString::from_str(text);
            tile.setBadgeLabel(Some(&ns));
        }
        None => {
            tile.setBadgeLabel(None);
        }
    }
    tile.display();
    Ok(())
}

/// 非 macOS 平台的 Dock 图标徽章占位实现。
///
/// # Errors
/// 始终返回 [`BridgeError::UnsupportedPlatform`]。
#[cfg(not(target_os = "macos"))]
pub const fn set_dock_badge(_label: Option<&str>) -> Result<(), BridgeError> {
    Err(BridgeError::UnsupportedPlatform)
}

/// 播放 macOS 系统提示音（直接调用安全绑定 `objc2_app_kit::NSBeep()`；非 macOS 平台返回 `false`）。
#[must_use]
pub fn play_alert_beep() -> bool {
    #[cfg(target_os = "macos")]
    {
        objc2_app_kit::NSBeep();
        true
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

/// 非 macOS 平台的材质注入占位实现。
///
/// # Safety
/// 与 macOS 版本保持一致的 `unsafe` 签名契约；非 macOS 平台不会解引用指针。
///
/// # Errors
/// 始终返回 [`BridgeError::UnsupportedPlatform`]。
#[cfg(not(target_os = "macos"))]
#[allow(unsafe_code)]
pub const unsafe fn apply_vibrancy_to_view_ptr(
    _ns_view_ptr: *mut c_void,
    _resolved: ResolvedBackdrop,
) -> Result<(), BridgeError> {
    Err(BridgeError::UnsupportedPlatform)
}
