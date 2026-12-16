//! M5.5 应用层扩展服务：
//! 1. **WebView 桥接扩展**（对齐 MyGo §6.9.1(3)：`CallerWindow` / `bind_as` / 自定义协议白名单 /
//!    开发服务器配置 / Cookies 与 Session 分区数据清理）；
//! 2. **插件权限沙箱与版本兼容**（补齐 §6.8.3 / §6.9.1(6) `PluginPermissionSet` 与 semver 检查）；
//! 3. **RTL 镜像规则与伪本地化**（补齐 §6.8.3 I18n & RTL/BiDi 全链路）。

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;

use thiserror::Error;

// =============================================================================
// 1. WebViewBridgeExt（对齐 MyGo §6.9.1(3)）
// =============================================================================

/// WebView 扩展桥接错误。
#[derive(Debug, Error, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum BridgeExtError {
    /// 自定义协议不在安全白名单或使用危险内置 scheme（如 `javascript` / `data` / `file`）。
    #[error("disallowed custom URI scheme: {0}")]
    DisallowedScheme(String),
    /// 未绑定方法名。
    #[error("bound method not found: {0}")]
    MethodNotFound(String),
}

/// 发起 IPC 调用的来源窗口上下文（MyGo `CallerWindow` 对标）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallerWindow {
    window_id: u64,
    origin: String,
}

impl CallerWindow {
    /// 构造来源窗口上下文。
    #[must_use]
    pub fn new(window_id: u64, origin: impl Into<String>) -> Self {
        Self {
            window_id,
            origin: origin.into(),
        }
    }

    /// 来源窗口逻辑 ID。
    #[must_use]
    pub const fn window_id(&self) -> u64 {
        self.window_id
    }

    /// 可信来源 Origin（例如 `myapp://app`）。
    #[must_use]
    pub fn origin(&self) -> &str {
        &self.origin
    }
}

/// 自定义 URI 协议响应。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UriResponse {
    status: u16,
    content_type: String,
    body: Vec<u8>,
}

impl UriResponse {
    /// 构造自定义协议响应。
    #[must_use]
    pub fn new(status: u16, content_type: impl Into<String>, body: Vec<u8>) -> Self {
        Self {
            status,
            content_type: content_type.into(),
            body,
        }
    }

    /// HTTP 语义状态码（如 200 / 404）。
    #[must_use]
    pub const fn status(&self) -> u16 {
        self.status
    }

    /// MIME 类型。
    #[must_use]
    pub fn content_type(&self) -> &str {
        &self.content_type
    }

    /// 响应字节体。
    #[must_use]
    pub fn body(&self) -> &[u8] {
        &self.body
    }
}

/// 自定义协议处理器 trait（例如处理 `myapp://assets/...`）。
pub trait UriHandler: Send + Sync {
    /// 响应自定义协议请求。
    fn handle(&self, uri: &str) -> UriResponse;
}

/// 本地开发服务器选项（仅绑定 `127.0.0.1` 回环地址防止局域网暴露）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevServerOpts {
    root: PathBuf,
    hot_reload: bool,
    port: u16,
}

impl DevServerOpts {
    /// 构造本地开发服务器选项。
    #[must_use]
    pub fn new(root: impl Into<PathBuf>, hot_reload: bool, port: u16) -> Self {
        Self {
            root: root.into(),
            hot_reload,
            port,
        }
    }

    /// 静态资源根目录。
    #[must_use]
    pub fn root(&self) -> &std::path::Path {
        &self.root
    }

    /// 是否启用热重载推送。
    #[must_use]
    pub const fn hot_reload(&self) -> bool {
        self.hot_reload
    }

    /// 监听端口（0 表示随机可用端口）。
    #[must_use]
    pub const fn port(&self) -> u16 {
        self.port
    }
}

/// 浏览器存储分区类型（Session 内存临时分区 vs Persistent 持久化分区）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StoragePartition {
    /// 仅当次会话有效，退出即销毁。
    Session,
    /// 持久化本地存储。
    Persistent,
}

/// 校验自定义协议名合法且非危险保留协议。
#[must_use]
pub fn is_safe_custom_scheme(scheme: &str) -> bool {
    let lower = scheme.trim().to_ascii_lowercase();
    if lower.is_empty()
        || matches!(
            lower.as_str(),
            "javascript" | "data" | "file" | "vbscript" | "blob" | "about"
        )
    {
        return false;
    }
    let mut chars = lower.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_alphabetic()
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

type BoundMethodHandler = Box<dyn Fn(&CallerWindow, &str) -> String + Send + Sync>;

/// 内存实现的 WebView 扩展桥接器（支持 `bind_as`、自定义协议、CallerWindow、Cookies 分区清理）。
#[derive(Default)]
pub struct WebViewBridgeHub {
    methods: HashMap<String, BoundMethodHandler>,
    protocols: HashMap<String, Box<dyn UriHandler>>,
    cookies: HashMap<StoragePartition, BTreeMap<String, String>>,
    emitted_events: Vec<(String, String)>,
}

impl WebViewBridgeHub {
    /// 绑定一个带 `CallerWindow` 上下文的强命名方法（对齐 MyGo `Bind` / `BindAs`）。
    pub fn bind_as(
        &mut self,
        name: impl Into<String>,
        handler: impl Fn(&CallerWindow, &str) -> String + Send + Sync + 'static,
    ) {
        self.methods.insert(name.into(), Box::new(handler));
    }

    /// 调用已绑定方法并自动携带来源窗口上下文。
    ///
    /// # Errors
    /// 方法未绑定时返回 [`BridgeExtError::MethodNotFound`]。
    pub fn invoke(
        &self,
        caller: &CallerWindow,
        name: &str,
        payload: &str,
    ) -> Result<String, BridgeExtError> {
        let handler = self
            .methods
            .get(name)
            .ok_or_else(|| BridgeExtError::MethodNotFound(name.to_owned()))?;
        Ok(handler(caller, payload))
    }

    /// 注册安全自定义协议处理器（拒绝 `javascript:` / `file:` 等危险 scheme）。
    ///
    /// # Errors
    /// 协议名非法或在黑名单中时返回 [`BridgeExtError::DisallowedScheme`]。
    pub fn register_protocol(
        &mut self,
        scheme: &str,
        handler: Box<dyn UriHandler>,
    ) -> Result<(), BridgeExtError> {
        if !is_safe_custom_scheme(scheme) {
            return Err(BridgeExtError::DisallowedScheme(scheme.to_owned()));
        }
        self.protocols.insert(scheme.to_ascii_lowercase(), handler);
        Ok(())
    }

    /// 分发自定义协议请求。
    #[must_use]
    pub fn dispatch_protocol(&self, scheme: &str, uri: &str) -> Option<UriResponse> {
        self.protocols
            .get(&scheme.to_ascii_lowercase())
            .map(|h| h.handle(uri))
    }

    /// 向指定分区写入 Cookie / 站点键值。
    pub fn set_cookie(
        &mut self,
        partition: StoragePartition,
        key: impl Into<String>,
        val: impl Into<String>,
    ) {
        self.cookies
            .entry(partition)
            .or_default()
            .insert(key.into(), val.into());
    }

    /// 清理指定分区的全部浏览数据（Session 与 Persistent 互不影响）。
    pub fn clear_browsing_data(&mut self, partition: StoragePartition) -> usize {
        self.cookies.remove(&partition).map_or(0, |m| m.len())
    }

    /// 读取分区中当前 Cookie 数量。
    #[must_use]
    pub fn cookie_count(&self, partition: StoragePartition) -> usize {
        self.cookies.get(&partition).map_or(0, BTreeMap::len)
    }

    /// 广播事件到 WebView 侧。
    pub fn emit(&mut self, event: impl Into<String>, payload: impl Into<String>) {
        self.emitted_events.push((event.into(), payload.into()));
    }

    /// 已广播的事件日志。
    #[must_use]
    pub fn emitted_events(&self) -> &[(String, String)] {
        &self.emitted_events
    }
}

// =============================================================================
// 2. 插件权限沙箱与版本兼容性（§6.8.3 / §6.9.1(6)）
// =============================================================================

/// 细粒度插件权限枚举（最小权限原则）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginPermission {
    /// 只读工作区配置。
    ReadSettings,
    /// 注册命令面板命令。
    RegisterCommands,
    /// 访问网络（默认关闭）。
    Network,
    /// 访问本地文件系统（需用户显式授权目录）。
    Filesystem,
    /// 注册自定义渲染面板。
    CustomView,
}

/// 插件权限清单与运行时鉴权守卫。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PluginPermissionSet {
    granted: BTreeSet<PluginPermission>,
}

impl PluginPermissionSet {
    /// 由允许权限列表构造权限集。
    #[must_use]
    pub fn new(perms: impl IntoIterator<Item = PluginPermission>) -> Self {
        Self {
            granted: perms.into_iter().collect(),
        }
    }

    /// 校验插件是否持有某项权限。
    #[must_use]
    pub fn allows(&self, perm: PluginPermission) -> bool {
        self.granted.contains(&perm)
    }

    /// 动态撤销一项权限。
    pub fn revoke(&mut self, perm: PluginPermission) {
        self.granted.remove(&perm);
    }
}

/// 校验插件声明的最低/最高宿主主次版本是否兼容当前宿主 `(major, minor)`。
#[must_use]
pub const fn is_plugin_version_compatible(
    host_major: u16,
    host_minor: u16,
    required_major: u16,
    min_minor: u16,
) -> bool {
    host_major == required_major && host_minor >= min_minor
}

// =============================================================================
// 3. RTL 镜像策略与伪本地化（§6.8.3 I18n & RTL/BiDi 全链路）
// =============================================================================

/// 图标在 RTL 模式下是否应当水平镜像的白名单策略（返回/前进/撤销等方向图标镜像；勾选/时钟/代码不镜像）。
#[must_use]
pub fn should_mirror_icon_in_rtl(icon_name: &str) -> bool {
    matches!(
        icon_name,
        "arrow-left"
            | "arrow-right"
            | "chevron-left"
            | "chevron-right"
            | "undo"
            | "redo"
            | "reply"
            | "forward"
            | "external-link"
            | "log-in"
            | "log-out"
    )
}

/// 生成伪本地化测试文本（在 UI 中暴露硬编码、截断和字符集问题，长度扩增 ~30%）。
#[must_use]
pub fn pseudo_localize(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2 + 4);
    out.push('[');
    for ch in input.chars() {
        let mapped = match ch {
            'a' => 'á',
            'e' => 'é',
            'i' => 'í',
            'o' => 'ó',
            'u' => 'ú',
            'A' => 'Á',
            'E' => 'É',
            'I' => 'Í',
            'O' => 'Ó',
            'U' => 'Ú',
            other => other,
        };
        out.push(mapped);
    }
    out.push_str(" ~~~]");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct StaticHandler;
    impl UriHandler for StaticHandler {
        fn handle(&self, uri: &str) -> UriResponse {
            UriResponse {
                status: 200,
                content_type: String::from("text/plain"),
                body: uri.as_bytes().to_vec(),
            }
        }
    }

    #[test]
    fn webview_bridge_ext_enforces_scheme_whitelist_caller_window_and_storage_isolation()
    -> Result<(), BridgeExtError> {
        let mut hub = WebViewBridgeHub::default();
        hub.bind_as("echoWindow", |caller, payload| {
            format!("win={}:{}", caller.window_id, payload)
        });
        let caller = CallerWindow {
            window_id: 7,
            origin: String::from("myapp://main"),
        };
        assert_eq!(hub.invoke(&caller, "echoWindow", "ping")?, "win=7:ping");

        assert!(
            hub.register_protocol("javascript", Box::new(StaticHandler))
                .is_err()
        );
        assert!(
            hub.register_protocol("file", Box::new(StaticHandler))
                .is_err()
        );
        hub.register_protocol("myapp", Box::new(StaticHandler))?;
        let resp = hub.dispatch_protocol("myapp", "myapp://index.html");
        assert_eq!(resp.map(|r| r.status), Some(200));

        hub.set_cookie(StoragePartition::Session, "sid", "123");
        hub.set_cookie(StoragePartition::Persistent, "theme", "dark");
        assert_eq!(hub.clear_browsing_data(StoragePartition::Session), 1);
        assert_eq!(hub.cookie_count(StoragePartition::Session), 0);
        assert_eq!(hub.cookie_count(StoragePartition::Persistent), 1);
        Ok(())
    }

    #[test]
    fn plugin_sandbox_permissions_and_rtl_i18n_helpers_work() {
        let mut perms = PluginPermissionSet::new([
            PluginPermission::ReadSettings,
            PluginPermission::RegisterCommands,
        ]);
        assert!(perms.allows(PluginPermission::ReadSettings));
        assert!(!perms.allows(PluginPermission::Network));
        perms.revoke(PluginPermission::ReadSettings);
        assert!(!perms.allows(PluginPermission::ReadSettings));
        assert!(is_plugin_version_compatible(0, 1, 0, 1));
        assert!(!is_plugin_version_compatible(0, 1, 1, 0));

        assert!(should_mirror_icon_in_rtl("arrow-left"));
        assert!(!should_mirror_icon_in_rtl("check"));
        let pseudo = pseudo_localize("Save");
        assert!(pseudo.starts_with('[') && pseudo.ends_with(']'));
        assert!(pseudo.len() > "Save".len());
    }
}
