//! 跨平台系统 WebView 服务契约（#103，遵循 A5 白名单服务与原生优先安全边界）。
//!
//! 强制 scheme 白名单（拒绝 `javascript:` / `data:` / `file:` / `vbscript:`）、CSP 头策略与导航拦截，
//! 并提供无头确定性 [`HeadlessWebViewService`] 与诚实降级 [`NativeWebViewService`]。

use std::collections::BTreeMap;

use crate::platform::services::ServiceError;

/// 已创建 WebView 实例句柄。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WebViewHandle(u64);

impl WebViewHandle {
    /// 底层实例编号。
    #[must_use]
    pub const fn id(self) -> u64 {
        self.0
    }
}

/// WebView 安全创建选项（scheme 白名单 + CSP + 私有存储分区）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebViewOptions {
    allowed_schemes: Vec<String>,
    csp: Option<String>,
    partition: String,
    devtools_enabled: bool,
}

impl Default for WebViewOptions {
    fn default() -> Self {
        Self {
            allowed_schemes: vec![String::from("https"), String::from("apex")],
            csp: Some(String::from("default-src 'self'")),
            partition: String::from("default"),
            devtools_enabled: false,
        }
    }
}

impl WebViewOptions {
    /// 构造带自定义 scheme 白名单的 WebView 选项。
    #[must_use]
    pub fn with_allowed_schemes(
        mut self,
        schemes: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        self.allowed_schemes = schemes
            .into_iter()
            .map(|s| s.into().trim().to_ascii_lowercase())
            .collect();
        self
    }

    /// 设置 Content-Security-Policy 头。
    #[must_use]
    pub fn with_csp(mut self, csp: impl Into<String>) -> Self {
        self.csp = Some(csp.into());
        self
    }

    /// 设置隔离 Cookie/Storage 分区名。
    #[must_use]
    pub fn with_partition(mut self, partition: impl Into<String>) -> Self {
        self.partition = partition.into();
        self
    }

    /// 校验目标 URL 是否满足安全 scheme 白名单（严禁危险内置 scheme）。
    #[must_use]
    pub fn is_navigation_allowed(&self, url: &str) -> bool {
        let Some((scheme_raw, _)) = url.split_once(':') else {
            return false;
        };
        let scheme = scheme_raw.trim().to_ascii_lowercase();
        if matches!(
            scheme.as_str(),
            "javascript" | "data" | "file" | "vbscript" | "blob"
        ) {
            return false;
        }
        self.allowed_schemes
            .iter()
            .any(|allowed| allowed == &scheme)
    }

    /// 隔离存储分区名。
    #[must_use]
    pub fn partition(&self) -> &str {
        &self.partition
    }

    /// 已配置的 CSP。
    #[must_use]
    pub fn csp(&self) -> Option<&str> {
        self.csp.as_deref()
    }

    /// 是否允许开发者工具。
    #[must_use]
    pub const fn devtools_enabled(&self) -> bool {
        self.devtools_enabled
    }
}

/// 跨平台系统 WebView 服务 trait（macOS WKWebView / Windows WebView2 / Linux WebKitGTK）。
pub trait WebViewService: Send {
    /// 创建隔离 WebView 实例。
    ///
    /// # Errors
    /// 当平台不支持或初始化失败时返回 [`ServiceError`]。
    fn create(&mut self, opts: WebViewOptions) -> Result<WebViewHandle, ServiceError>;

    /// 安全导航到目标 URL（经 scheme 白名单校验）。
    ///
    /// # Errors
    /// 非法 scheme 或句柄失效时返回 [`ServiceError`]。
    fn navigate(&mut self, handle: WebViewHandle, url: &str) -> Result<(), ServiceError>;

    /// 向页面发送 JSON 消息载荷。
    ///
    /// # Errors
    /// 句柄失效或发送失败时返回 [`ServiceError`]。
    fn post_message(&mut self, handle: WebViewHandle, json: &str) -> Result<(), ServiceError>;

    /// 销毁实例并清理会话隔离数据。
    fn close(&mut self, handle: WebViewHandle);
}

#[derive(Debug)]
struct HeadlessWebViewEntry {
    opts: WebViewOptions,
    current_url: Option<String>,
    posted_messages: Vec<String>,
}

/// 确定性无头 WebView 服务（用于导航拦截、CSP、分区隔离与双向消息测试）。
#[derive(Debug, Default)]
pub struct HeadlessWebViewService {
    next_id: u64,
    views: BTreeMap<WebViewHandle, HeadlessWebViewEntry>,
}

impl HeadlessWebViewService {
    /// 查询实例当前已通过校验的 URL。
    #[must_use]
    pub fn current_url(&self, handle: WebViewHandle) -> Option<&str> {
        self.views
            .get(&handle)
            .and_then(|e| e.current_url.as_deref())
    }

    /// 查询已发送到该实例的消息列表。
    #[must_use]
    pub fn posted_messages(&self, handle: WebViewHandle) -> &[String] {
        self.views
            .get(&handle)
            .map_or(&[], |e| e.posted_messages.as_slice())
    }
}

impl WebViewService for HeadlessWebViewService {
    fn create(&mut self, opts: WebViewOptions) -> Result<WebViewHandle, ServiceError> {
        self.next_id += 1;
        let handle = WebViewHandle(self.next_id);
        self.views.insert(
            handle,
            HeadlessWebViewEntry {
                opts,
                current_url: None,
                posted_messages: Vec::new(),
            },
        );
        Ok(handle)
    }

    fn navigate(&mut self, handle: WebViewHandle, url: &str) -> Result<(), ServiceError> {
        let entry = self
            .views
            .get_mut(&handle)
            .ok_or_else(|| ServiceError::Failed {
                service: "webview.navigate",
                detail: format!("unknown handle {}", handle.id()),
            })?;
        if !entry.opts.is_navigation_allowed(url) {
            return Err(ServiceError::Failed {
                service: "webview.navigate",
                detail: format!("blocked disallowed navigation URL: {url}"),
            });
        }
        entry.current_url = Some(url.to_owned());
        Ok(())
    }

    fn post_message(&mut self, handle: WebViewHandle, json: &str) -> Result<(), ServiceError> {
        let entry = self
            .views
            .get_mut(&handle)
            .ok_or_else(|| ServiceError::Failed {
                service: "webview.post_message",
                detail: format!("unknown handle {}", handle.id()),
            })?;
        entry.posted_messages.push(json.to_owned());
        Ok(())
    }

    fn close(&mut self, handle: WebViewHandle) {
        self.views.remove(&handle);
    }
}

/// 默认原生 WebView 服务壳：在未启用原生 WebView FFI 时诚实返回 `ServiceError::Unsupported`。
#[derive(Debug, Default, Clone, Copy)]
pub struct NativeWebViewService;

impl WebViewService for NativeWebViewService {
    fn create(&mut self, _opts: WebViewOptions) -> Result<WebViewHandle, ServiceError> {
        Err(ServiceError::Unsupported("webview.create"))
    }

    fn navigate(&mut self, _handle: WebViewHandle, _url: &str) -> Result<(), ServiceError> {
        Err(ServiceError::Unsupported("webview.navigate"))
    }

    fn post_message(&mut self, _handle: WebViewHandle, _json: &str) -> Result<(), ServiceError> {
        Err(ServiceError::Unsupported("webview.post_message"))
    }

    fn close(&mut self, _handle: WebViewHandle) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headless_webview_enforces_scheme_whitelist_and_routes_messages() -> Result<(), ServiceError>
    {
        let mut svc = HeadlessWebViewService::default();
        let h = svc.create(WebViewOptions::default().with_partition("session-a"))?;
        assert!(svc.navigate(h, "javascript:alert(1)").is_err());
        assert!(svc.navigate(h, "file:///etc/passwd").is_err());
        svc.navigate(h, "https://apex.dev/docs")?;
        assert_eq!(svc.current_url(h), Some("https://apex.dev/docs"));
        svc.post_message(h, r#"{"type":"ping"}"#)?;
        assert_eq!(svc.posted_messages(h).len(), 1);
        svc.close(h);
        assert!(svc.current_url(h).is_none());
        Ok(())
    }
}
