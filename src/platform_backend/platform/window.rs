use std::sync::Arc;

use apex_base::core::{CursorStyle, PhysicalSize, Rect};
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::window::{WindowAttributes, WindowLevel as WinitWindowLevel};

use crate::platform::surface_ext::{ScreenInfo, WindowLevel, WindowStyle};

const fn winit_cursor(cursor: CursorStyle) -> winit::window::CursorIcon {
    use winit::window::CursorIcon;
    match cursor {
        CursorStyle::Default => CursorIcon::Default,
        CursorStyle::Pointer => CursorIcon::Pointer,
        CursorStyle::Text => CursorIcon::Text,
        CursorStyle::Crosshair => CursorIcon::Crosshair,
        CursorStyle::Move => CursorIcon::Move,
        CursorStyle::NotAllowed => CursorIcon::NotAllowed,
        CursorStyle::Wait => CursorIcon::Wait,
        CursorStyle::Grab => CursorIcon::Grab,
        CursorStyle::Grabbing => CursorIcon::Grabbing,
        CursorStyle::ResizeHorizontal => CursorIcon::EwResize,
        CursorStyle::ResizeVertical => CursorIcon::NsResize,
        CursorStyle::ResizeNwse => CursorIcon::NwseResize,
        CursorStyle::ResizeNesw => CursorIcon::NeswResize,
    }
}

/// Initial window configuration. Dimensions are expressed in logical pixels.
#[derive(Debug, Clone)]
pub struct WindowOptions {
    title: String,
    size: LogicalSize<u32>,
    position: Option<(f64, f64)>,
    style: WindowStyle,
    vsync: bool,
    overlay_titlebar: bool,
    pub(crate) accessibility: bool,
    services: Option<Arc<crate::platform::services::NativeServices>>,
}

impl WindowOptions {
    /// Sets the initial title and size, with normal platform decorations and vsync enabled.
    #[must_use]
    pub fn new(title: impl Into<String>, width: u32, height: u32) -> Self {
        Self {
            title: title.into(),
            size: LogicalSize::new(width.max(1), height.max(1)),
            position: None,
            style: WindowStyle::standard(),
            vsync: true,
            overlay_titlebar: false,
            accessibility: false,
            services: None,
        }
    }

    /// 覆盖窗口逻辑尺寸（用于持久化窗口状态恢复）。
    #[must_use]
    pub fn with_size(mut self, width: u32, height: u32) -> Self {
        self.size = LogicalSize::new(width.max(1), height.max(1));
        self
    }

    /// 为窗口运行时注入 [`crate::platform::NativeServices`] 实例（对齐路线图 §8.3）。
    #[must_use]
    pub fn with_services(
        mut self,
        services: Arc<crate::platform::services::NativeServices>,
    ) -> Self {
        self.services = Some(services);
        self
    }

    /// 读取已注入的原生平台服务句柄。
    #[must_use]
    pub fn services(&self) -> Option<&Arc<crate::platform::services::NativeServices>> {
        self.services.as_ref()
    }

    /// Enables or disables vertical sync (`Fifo` vs `AutoNoVsync`) for 120–180 Hz rendering.
    #[must_use]
    pub const fn with_vsync(mut self, vsync: bool) -> Self {
        self.vsync = vsync;
        self
    }

    /// Returns whether vertical sync is enabled for this window.
    #[must_use]
    pub const fn vsync(&self) -> bool {
        self.vsync
    }

    /// Enables or disables the system title bar and border.
    #[must_use]
    pub const fn with_decorations(mut self, decorated: bool) -> Self {
        self.style = self.style.with_decorations(decorated);
        self
    }

    /// Extends content into the decorated macOS title bar while keeping the native
    /// traffic lights. Reserve space for them in the top-left of your content.
    /// Has no effect on other platforms or undecorated windows.
    #[must_use]
    pub const fn with_overlay_titlebar(mut self, overlay: bool) -> Self {
        self.overlay_titlebar = overlay;
        self
    }

    /// Replaces the full [`WindowStyle`] descriptor (transparent, level, non-activating, etc.).
    #[must_use]
    pub const fn with_style(mut self, style: WindowStyle) -> Self {
        self.style = style;
        self
    }

    /// Sets the initial outer window position in logical desktop coordinates.
    #[must_use]
    pub const fn with_position(mut self, x: f64, y: f64) -> Self {
        self.position = Some((x, y));
        self
    }

    /// The authored window title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The configured [`WindowStyle`].
    #[must_use]
    pub const fn style(&self) -> WindowStyle {
        self.style
    }

    /// The configured logical window size `(width, height)`.
    #[must_use]
    pub const fn logical_size(&self) -> (u32, u32) {
        (self.size.width, self.size.height)
    }

    /// The configured initial outer logical window position, if set.
    #[must_use]
    pub const fn position(&self) -> Option<(f64, f64)> {
        self.position
    }

    /// Enables the native accessibility bridge for hosts that provide tree updates.
    #[must_use]
    pub const fn with_accessibility(mut self) -> Self {
        self.accessibility = true;
        self
    }

    pub(crate) fn attributes(&self) -> WindowAttributes {
        let mut attrs = winit::window::Window::default_attributes()
            .with_title(&self.title)
            .with_inner_size(self.size)
            .with_decorations(self.style.decorations())
            .with_transparent(self.style.transparent())
            .with_resizable(self.style.resizable())
            .with_window_level(to_winit_level(self.style.level()))
            .with_visible(!self.accessibility);
        #[cfg(target_os = "macos")]
        if self.overlay_titlebar && self.style.decorations() {
            use winit::platform::macos::WindowAttributesExtMacOS;
            attrs = attrs
                .with_fullsize_content_view(true)
                .with_titlebar_transparent(true)
                .with_title_hidden(true);
        }
        if let Some((x, y)) = self.position {
            attrs = attrs.with_position(LogicalPosition::new(x, y));
        }
        attrs
    }
}

const fn to_winit_level(level: WindowLevel) -> WinitWindowLevel {
    match level {
        WindowLevel::Normal => WinitWindowLevel::Normal,
        WindowLevel::Floating | WindowLevel::Status | WindowLevel::Modal => {
            WinitWindowLevel::AlwaysOnTop
        }
    }
}

#[cfg(test)]
#[path = "window_tests.rs"]
mod tests;

/// 窗口分屏吸附目标区域（`SUPPLEMENT_AND_OPTIMIZATION.md` §3.3 / #80）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapRegion {
    /// 左半屏。
    LeftHalf,
    /// 右半屏。
    RightHalf,
    /// 上半屏。
    TopHalf,
    /// 下半屏。
    BottomHalf,
    /// 左上四分之一屏。
    TopLeftQuarter,
    /// 右上四分之一屏。
    TopRightQuarter,
    /// 左下四分之一屏。
    BottomLeftQuarter,
    /// 右下四分之一屏。
    BottomRightQuarter,
    /// 填满整个工作区（最大化）。
    Maximize,
}

/// 在给定显示器逻辑工作区内确定性计算 [`SnapRegion`] 对应的窗口逻辑矩形（跨三平台一致）。
#[must_use]
pub fn compute_snap_rect(work_area: Rect, region: SnapRegion) -> Option<Rect> {
    let [l, t, r, b] = work_area.edges();
    let w = r - l;
    let h = b - t;
    if w <= 1.0 || h <= 1.0 {
        return None;
    }
    let hw = (w * 0.5).floor().max(1.0);
    let hh = (h * 0.5).floor().max(1.0);
    match region {
        SnapRegion::LeftHalf => Rect::from_xywh(l, t, hw, h),
        SnapRegion::RightHalf => Rect::from_xywh(l + hw, t, w - hw, h),
        SnapRegion::TopHalf => Rect::from_xywh(l, t, w, hh),
        SnapRegion::BottomHalf => Rect::from_xywh(l, t + hh, w, h - hh),
        SnapRegion::TopLeftQuarter => Rect::from_xywh(l, t, hw, hh),
        SnapRegion::TopRightQuarter => Rect::from_xywh(l + hw, t, w - hw, hh),
        SnapRegion::BottomLeftQuarter => Rect::from_xywh(l, t + hh, hw, h - hh),
        SnapRegion::BottomRightQuarter => Rect::from_xywh(l + hw, t + hh, w - hw, h - hh),
        SnapRegion::Maximize => Some(work_area),
    }
}

/// 窗口请求用户注意力的严重等级（CPUI `focus-attention` 对标）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttentionKind {
    /// 温和提示（例如任务栏闪烁一次或 Dock 弹跳一次）。
    Informational,
    /// 紧急提示（持续请求注意力直到窗口获焦）。
    Critical,
}

/// 窗口几何与显示状态快照（用于关闭前持久化与重启恢复，§12.2）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowStateSnapshot {
    logical_size: (u32, u32),
    position: Option<(f64, f64)>,
    maximized: bool,
    fullscreen: bool,
    scale_factor: f64,
}

impl WindowStateSnapshot {
    /// 构造窗口状态快照。
    #[must_use]
    pub const fn new(
        logical_size: (u32, u32),
        position: Option<(f64, f64)>,
        maximized: bool,
        fullscreen: bool,
        scale_factor: f64,
    ) -> Self {
        Self {
            logical_size,
            position,
            maximized,
            fullscreen,
            scale_factor,
        }
    }

    /// 窗口逻辑尺寸 `(width, height)`。
    #[must_use]
    pub const fn logical_size(&self) -> (u32, u32) {
        self.logical_size
    }

    /// 窗口逻辑坐标位置 `(x, y)`。
    #[must_use]
    pub const fn position(&self) -> Option<(f64, f64)> {
        self.position
    }

    /// 是否处于最大化状态。
    #[must_use]
    pub const fn is_maximized(&self) -> bool {
        self.maximized
    }

    /// 是否处于全屏状态。
    #[must_use]
    pub const fn is_fullscreen(&self) -> bool {
        self.fullscreen
    }

    /// 采集时的 DPI 缩放因子。
    #[must_use]
    pub const fn scale_factor(&self) -> f64 {
        self.scale_factor
    }
}

/// An owned native window handle. Keep rendering and state changes on the UI thread.
#[derive(Debug, Clone)]
pub struct Window(pub(crate) Arc<winit::window::Window>);

impl Window {
    /// Returns the current framebuffer extent, including a zero extent when minimized.
    #[must_use]
    pub fn physical_size(&self) -> PhysicalSize {
        let size = self.0.inner_size();
        PhysicalSize::new(size.width, size.height)
    }

    /// Returns the current number of physical pixels per logical pixel.
    #[must_use]
    pub fn scale_factor(&self) -> f64 {
        self.0.scale_factor()
    }

    /// Returns the current monitor refresh rate in Hertz, if reported by the OS.
    #[must_use]
    pub fn refresh_rate_hz(&self) -> Option<u32> {
        self.0
            .current_monitor()
            .and_then(|m| m.refresh_rate_millihertz())
            .map(|mhz| mhz.div_ceil(1000))
    }

    /// Asks the window system for a redraw. Repeated requests may coalesce.
    pub fn request_redraw(&self) {
        self.0.request_redraw();
    }

    /// Notifies the compositor immediately before presenting a frame.
    pub fn pre_present_notify(&self) {
        self.0.pre_present_notify();
    }

    /// Updates the native window title.
    pub fn set_title(&self, title: &str) {
        self.0.set_title(title);
    }

    /// Minimizes the native window.
    pub fn minimize(&self) {
        self.0.set_minimized(true);
    }

    /// Toggles the native maximized state.
    pub fn toggle_maximize(&self) {
        self.0.set_maximized(!self.0.is_maximized());
    }

    /// 切换原生无边框全屏模式（§12.2）。
    pub fn set_fullscreen(&self, on: bool) {
        let mode = on.then_some(winit::window::Fullscreen::Borderless(None));
        self.0.set_fullscreen(mode);
    }

    /// 查询窗口当前逻辑坐标位置（物理外框除以缩放因子）。
    #[must_use]
    pub fn logical_position(&self) -> Option<(f64, f64)> {
        let scale = self.0.scale_factor().max(0.1);
        self.0
            .outer_position()
            .ok()
            .map(|p| (f64::from(p.x) / scale, f64::from(p.y) / scale))
    }

    /// 采集窗口当前状态快照（用于应用退出前持久化与跨会话恢复）。
    #[must_use]
    pub fn state_snapshot(&self) -> WindowStateSnapshot {
        let scale = self.0.scale_factor().max(0.1);
        let phys = self.0.inner_size();
        let logical_w = (f64::from(phys.width) / scale).round().max(1.0) as u32;
        let logical_h = (f64::from(phys.height) / scale).round().max(1.0) as u32;
        WindowStateSnapshot::new(
            (logical_w, logical_h),
            self.logical_position(),
            self.0.is_maximized(),
            self.0.fullscreen().is_some(),
            scale,
        )
    }

    /// Requests a native drag. Call during the initiating left-pointer press.
    pub fn drag_window(&self) -> bool {
        self.0.drag_window().is_ok()
    }

    /// 将当前窗口吸附到所在显示器工作区的半屏、四分之一屏或全工作区（§3.3 / #80）。
    pub fn snap_to(&self, region: SnapRegion) -> bool {
        if region == SnapRegion::Maximize {
            self.0.set_maximized(true);
            return true;
        }
        let Some(monitor) = self
            .0
            .current_monitor()
            .or_else(|| self.0.primary_monitor())
        else {
            return false;
        };
        let scale = monitor.scale_factor().max(0.1);
        let pos = monitor.position();
        let size = monitor.size();
        let Some(work) = Rect::from_xywh(
            (f64::from(pos.x) / scale) as f32,
            (f64::from(pos.y) / scale) as f32,
            (f64::from(size.width) / scale) as f32,
            (f64::from(size.height) / scale) as f32,
        ) else {
            return false;
        };
        let Some(target) = compute_snap_rect(work, region) else {
            return false;
        };
        let [l, t, ..] = target.edges();
        let [w, h] = target.size();
        self.0.set_maximized(false);
        self.set_outer_position(f64::from(l), f64::from(t));
        self.set_inner_size(f64::from(w), f64::from(h));
        true
    }

    /// 将当前窗口置前并请求输入焦点（CPUI `focus-attention` 对标）。
    pub fn focus_window(&self) {
        self.0.focus_window();
    }

    /// 向系统任务栏 / Dock 发出用户注意力请求（传 `None` 取消提醒）。
    pub fn request_attention(&self, kind: Option<AttentionKind>) {
        use winit::window::UserAttentionType;
        let mapped = kind.map(|k| match k {
            AttentionKind::Informational => UserAttentionType::Informational,
            AttentionKind::Critical => UserAttentionType::Critical,
        });
        self.0.request_user_attention(mapped);
    }

    /// Shows or hides the window.
    pub fn set_visible(&self, visible: bool) {
        self.0.set_visible(visible);
    }

    /// Moves the window to logical screen coordinates `(x, y)`.
    pub fn set_outer_position(&self, x: f64, y: f64) {
        self.0.set_outer_position(LogicalPosition::new(x, y));
    }

    /// Requests a new logical inner size `(width, height)`.
    pub fn set_inner_size(&self, width: f64, height: f64) {
        let _ = self
            .0
            .request_inner_size(LogicalSize::new(width.max(1.0), height.max(1.0)));
    }

    /// Changes the native mouse cursor for this window.
    pub fn set_cursor(&self, cursor: CursorStyle) {
        self.0.set_cursor(winit_cursor(cursor));
    }

    /// Toggles pointer hit-test passthrough (`true` passes mouse clicks to windows behind).
    pub fn set_mouse_passthrough(&self, passthrough: bool) -> bool {
        self.0.set_cursor_hittest(!passthrough).is_ok()
    }

    /// Updates the window stacking level at runtime.
    pub fn set_window_level(&self, level: WindowLevel) {
        self.0.set_window_level(to_winit_level(level));
    }

    /// Enumerates monitors currently visible to this window in normalized logical coordinates.
    #[must_use]
    pub fn monitors(&self) -> Vec<ScreenInfo> {
        self.0
            .available_monitors()
            .enumerate()
            .filter_map(|(idx, monitor)| {
                let scale = monitor.scale_factor();
                let pos = monitor.position();
                let size = monitor.size();
                let lx = pos.x as f64 / scale;
                let ly = pos.y as f64 / scale;
                let lw = size.width as f64 / scale;
                let lh = size.height as f64 / scale;
                let frame = Rect::from_xywh(lx as f32, ly as f32, lw as f32, lh as f32)?;
                Some(ScreenInfo::new(
                    idx as u32,
                    monitor.name().unwrap_or_else(|| format!("Display-{idx}")),
                    frame,
                    frame,
                    scale,
                    0.0,
                    None,
                    None,
                ))
            })
            .collect()
    }

    /// Enables or disables platform IME for this window.
    pub fn set_ime_allowed(&self, allowed: bool) {
        self.0.set_ime_allowed(allowed);
    }

    /// Requests password IME behavior on backends that honor input purpose.
    pub fn set_ime_password(&self, password: bool) {
        use winit::window::ImePurpose;
        self.0.set_ime_purpose(if password {
            ImePurpose::Password
        } else {
            ImePurpose::Normal
        });
    }

    /// Positions the OS text composition popup using a logical client-area rectangle.
    pub fn set_ime_cursor_area(&self, area: Rect) {
        let [left, top, ..] = area.edges();
        let [width, height] = area.size();
        self.0.set_ime_cursor_area(
            LogicalPosition::new(left, top),
            LogicalSize::new(width, height),
        );
    }
}

impl HasDisplayHandle for Window {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.0.display_handle()
    }
}

impl HasWindowHandle for Window {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.0.window_handle()
    }
}
