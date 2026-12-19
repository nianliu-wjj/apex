//! Web 宿主错误类型定义。

use apex::components::UiError;
use apex::software::FramebufferError;
use apex::text::TextError;

/// Web 宿主创建或渲染失败。
#[derive(Debug, thiserror::Error)]
pub enum WebHostError {
    /// UI 布局、场景或输入路由失败。
    #[error(transparent)]
    Ui(#[from] UiError),
    /// 软件光栅分配或绘制失败。
    #[error(transparent)]
    Framebuffer(#[from] FramebufferError),
    /// 字体数据无效或超出预算。
    #[error(transparent)]
    Font(#[from] TextError),
}
