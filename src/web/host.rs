//! 单画布 Web 宿主实现：持有场景、UI 与软件帧缓冲，按需重建视图并输出 RGBA 像素。

use std::fmt;

use apex::components::{ColorToken, Element, PointerInput, Theme, Ui};
use apex::core::{Color, PhysicalSize, Point};
use apex::scene::Scene;
use apex::software::Framebuffer;
use apex::text::TextSystem;

use crate::web::error::WebHostError;

/// 单画布 Web 宿主：持有场景、UI 与软件帧缓冲，按需重建视图并输出 RGBA 像素。
pub struct WebHost {
    scene: Scene,
    ui: Ui,
    framebuffer: Framebuffer,
    rgba: Vec<u8>,
    size: PhysicalSize,
    scale: f64,
    clear: Color,
    build: Box<dyn Fn() -> Element>,
    dirty: bool,
    /// WebAssembly 无系统时钟：由宿主逐帧推进的逻辑毫秒累计值。
    logical_millis: f64,
}

impl fmt::Debug for WebHost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WebHost")
            .field("size", &self.size)
            .field("scale", &self.scale)
            .field("dirty", &self.dirty)
            .field("logical_millis", &self.logical_millis)
            .field("rgba_bytes", &self.rgba.len())
            .finish_non_exhaustive()
    }
}

impl WebHost {
    /// 创建宿主并完成首帧布局；`scale` 为设备像素比，用于物理像素光栅。
    /// # Errors
    /// 返回场景初始化或首帧布局/绘制错误。
    pub fn new(
        width: u32,
        height: u32,
        scale: f32,
        build: impl Fn() -> Element + 'static,
    ) -> Result<Self, WebHostError> {
        let size = PhysicalSize::new(width.max(1), height.max(1));
        let mut scene = Scene::default();
        let ui = Ui::new(&mut scene, TextSystem::new())?;
        let mut host = Self {
            scene,
            ui,
            framebuffer: Framebuffer::default(),
            rgba: Vec::new(),
            size,
            scale: f64::from(if scale.is_finite() && scale > 0.0 {
                scale
            } else {
                1.0
            }),
            clear: Theme::LIGHT.color(ColorToken::Canvas),
            build: Box::new(build),
            dirty: true,
            logical_millis: 0.0,
        };
        host.render()?;
        Ok(host)
    }

    /// 只读 UI，用于宿主查询节点几何、焦点与语义结果。
    #[must_use]
    pub fn ui(&self) -> &Ui {
        &self.ui
    }

    /// 逻辑尺寸。
    #[must_use]
    pub const fn size(&self) -> PhysicalSize {
        self.size
    }

    /// 推进动画逻辑时钟（毫秒）。WebAssembly 无系统时钟，宿主每帧调用。
    ///
    /// 累计值本身不直接驱动动画：真正的时间源是 [`Ui`] 同步时传入的 `Instant`。
    /// 宿主可以读 [`Self::logical_millis`] 把它换算成 `Instant` 再传给 UI；
    /// 本方法只负责累计与标记重绘。
    pub fn tick(&mut self, delta_millis: f64) {
        if !delta_millis.is_finite() || delta_millis <= 0.0 {
            return;
        }
        self.logical_millis += delta_millis;
        self.dirty = true;
    }

    /// 自宿主创建以来累计推进的逻辑毫秒数。
    #[must_use]
    pub const fn logical_millis(&self) -> f64 {
        self.logical_millis
    }

    /// 更新画布物理尺寸并标记重绘。
    pub fn resize(&mut self, width: u32, height: u32) {
        self.size = PhysicalSize::new(width.max(1), height.max(1));
        self.dirty = true;
    }

    /// 注册字体；后端在下一帧重新整形文本。
    /// # Errors
    /// 字体数据无效或超出预算时返回错误。
    pub fn register_font(&mut self, bytes: Vec<u8>) -> Result<(), WebHostError> {
        self.ui.register_font(bytes)?;
        self.dirty = true;
        Ok(())
    }

    /// 渲染脏帧并返回 `RGBA8` 像素（长度 = 宽 × 高 × 4）。
    /// # Errors
    /// 返回布局或光栅错误。
    pub fn render(&mut self) -> Result<&[u8], WebHostError> {
        if !self.dirty {
            return Ok(&self.rgba);
        }
        self.ui.set_view(&mut self.scene, (self.build)())?;
        self.ui.sync(&mut self.scene, self.size, self.scale)?;
        self.framebuffer.draw(
            self.size,
            self.clear,
            self.scale as f32,
            &self.scene.paint_items(),
        )?;
        self.rgba.clear();
        self.rgba.extend(
            self.framebuffer
                .pixels()
                .iter()
                .flat_map(|pixel| [(pixel >> 16) as u8, (pixel >> 8) as u8, *pixel as u8, 0xFF]),
        );
        self.dirty = false;
        Ok(&self.rgba)
    }

    /// 指针移动到逻辑坐标。
    /// # Errors
    /// 输入路由失败时返回错误。
    pub fn pointer_move(&mut self, x: f32, y: f32) -> Result<(), WebHostError> {
        self.pointer(PointerInput::Move, Some(point(x, y)))
    }

    /// 主键按下。
    /// # Errors
    /// 输入路由失败时返回错误。
    pub fn pointer_down(&mut self, x: f32, y: f32) -> Result<(), WebHostError> {
        self.pointer(PointerInput::Down { extend: false }, Some(point(x, y)))
    }

    /// 主键抬起。
    /// # Errors
    /// 输入路由失败时返回错误。
    pub fn pointer_up(&mut self, x: f32, y: f32) -> Result<(), WebHostError> {
        self.pointer(PointerInput::Up, Some(point(x, y)))
    }

    /// 指针离开画布。
    /// # Errors
    /// 输入路由失败时返回错误。
    pub fn pointer_leave(&mut self) -> Result<(), WebHostError> {
        self.pointer(PointerInput::Move, None)
    }

    /// 在逻辑坐标处滚动；正数向下/向右。
    /// # Errors
    /// 输入路由失败时返回错误。
    pub fn scroll(&mut self, x: f32, y: f32, dy: f32) -> Result<(), WebHostError> {
        self.pointer(PointerInput::Scroll(dy), Some(point(x, y)))
    }

    fn pointer(&mut self, input: PointerInput, at: Option<Point>) -> Result<(), WebHostError> {
        let _ = self.ui.pointer_input(input, at)?;
        self.dirty = true;
        Ok(())
    }
}

fn point(x: f32, y: f32) -> Point {
    Point::new(f64::from(x), f64::from(y))
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use apex::components::Element;

    use super::WebHost;

    #[test]
    fn tick_accumulates_logical_time_and_marks_dirty() -> Result<(), Box<dyn std::error::Error>> {
        let mut host = WebHost::new(64, 64, 1.0, || Element::row([]))?;
        let _ = host.render()?;
        assert_eq!(host.logical_millis(), 0.0);
        assert!(format!("{host:?}").contains("WebHost"));

        host.tick(16.0);
        assert_eq!(host.logical_millis(), 16.0);
        host.tick(16.5);
        assert!((host.logical_millis() - 32.5).abs() < 1e-9);

        host.tick(0.0);
        host.tick(-5.0);
        host.tick(f64::NAN);
        assert!((host.logical_millis() - 32.5).abs() < 1e-9);
        Ok(())
    }

    #[test]
    fn resize_updates_size_and_changes_pixel_count() -> Result<(), Box<dyn std::error::Error>> {
        let mut host = WebHost::new(32, 32, 1.0, || Element::row([]))?;
        let small = host.render()?.len();
        assert_eq!(small, 32 * 32 * 4);

        host.resize(48, 24);
        assert_eq!(host.size(), apex::core::PhysicalSize::new(48, 24));
        let resized = host.render()?.len();
        assert_eq!(resized, 48 * 24 * 4);
        assert_ne!(small, resized);

        host.resize(0, 0);
        assert_eq!(host.size(), apex::core::PhysicalSize::new(1, 1));
        Ok(())
    }

    #[test]
    fn invalid_font_data_is_rejected_without_panicking() -> Result<(), Box<dyn std::error::Error>> {
        let mut host = WebHost::new(32, 32, 1.0, || Element::row([]))?;
        let result = host.register_font(vec![0_u8; 8]);
        assert!(result.is_err(), "垃圾字节不应被接受为字体");
        Ok(())
    }

    #[test]
    fn scroll_is_routed_into_the_scrolling_view() -> Result<(), Box<dyn std::error::Error>> {
        let mut host = WebHost::new(120, 80, 1.0, || {
            Element::scroll([Element::column((0..20).map(|index| {
                Element::text(format!("row {index}")).key(format!("r{index}"))
            }))])
            .key("viewport")
            .height(60.0)
        })?;
        let before = host.render()?.to_vec();
        host.scroll(0.0, 0.0, 120.0)?;
        let after = host.render()?.to_vec();
        assert_ne!(before, after, "滚动必须改变像素");
        Ok(())
    }

    #[test]
    fn host_renders_and_routes_pointer_events_into_the_view()
    -> Result<(), Box<dyn std::error::Error>> {
        let clicked = Rc::new(Cell::new(0_u32));
        let counter = Rc::clone(&clicked);
        let mut host = WebHost::new(240, 160, 1.0, move || {
            let counter = Rc::clone(&counter);
            Element::row([Element::button("Apex", move || {
                counter.set(counter.get() + 1);
            })
            .key("btn")
            .padding(16.0)])
            .padding(24.0)
        })?;

        let flat = host.render()?.to_vec();
        assert!(flat.chunks_exact(4).any(|pixel| pixel != &flat[0..4]));
        let id = host.ui().find_by_key("btn").ok_or("button mounted")?;
        let bounds = host.ui().bounds(id).ok_or("button bounds")?;
        let [left, top, right, bottom] = bounds.edges();
        let (x, y) = ((left + right) * 0.5, (top + bottom) * 0.5);

        host.pointer_move(x, y)?;
        let hovered = host.render()?.to_vec();
        assert_ne!(flat, hovered, "悬停必须改变按钮像素");

        host.pointer_down(x, y)?;
        host.pointer_up(x, y)?;
        assert_eq!(clicked.get(), 1);
        Ok(())
    }
}
