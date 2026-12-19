//! 应用层 Web 宿主桥接（feature `web-host`，打通 `apex-web` 与 `WebRunner`，P1-3）。

use apex::components::Element;
use apex::web::{WebHost, WebHostError};

use crate::app::web_runner::{ResizeSource, WebRunner};

/// 连接 [`apex::web::WebHost`] 与 [`WebRunner`] 的实验性 Web 宿主桥。
pub struct WebAppBridge {
    host: WebHost,
    runner: WebRunner,
}

impl WebAppBridge {
    /// 创建单画布 Web 应用桥。
    ///
    /// # Errors
    /// 初始化软件光栅宿主失败时返回 [`WebHostError`]。
    pub fn new(
        width: u32,
        height: u32,
        dpr: f32,
        build: impl Fn() -> Element + 'static,
    ) -> Result<Self, WebHostError> {
        let host = WebHost::new(width, height, dpr, build)?;
        let mut runner = WebRunner::new();
        runner.resize(ResizeSource::Explicit, [width as f32, height as f32], dpr);
        Ok(Self { host, runner })
    }

    /// 推进一帧逻辑时钟并渲染输出 RGBA8 缓冲切片。
    ///
    /// # Errors
    /// 光栅或布局失败时返回 [`WebHostError`]。
    pub fn render_frame(&mut self) -> Result<&[u8], WebHostError> {
        self.host.render()
    }

    /// 访问关联的 [`WebRunner`] 指标状态。
    #[must_use]
    pub const fn runner(&self) -> &WebRunner {
        &self.runner
    }
}
