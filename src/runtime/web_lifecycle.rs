//! Viva `app/web.go` 对标：WebView 生命周期、导航历史与进程失败契约。
//!
//! 上游 `app/web.go:88` 的 `WebViewConfig` 覆盖原生配置、导航、加载/消息/进程事件，`:352`
//! `Host.Open` 启动，`:488` `PostMessage` 投递消息，并提供 `Load`/`Eval`/`Back`/`Forward`/
//! `Close` 等命令。
//!
//! Apex 的 `WindowsWebView` 只做「trusted HTML + 限定导航 + 定位显隐」，没有公开的导航历史、
//! 加载状态、进程失败上报与消息来源策略。本模块补上这些**平台无关**的契约，由具体适配器
//! （WebView2/WKWebView/WebKitGTK）驱动，因此可以先在无原生依赖的环境里完整验证状态机。
//!
//! 与 `apex::app::web_bridge` 的分工：那里定义「页面能调什么、谁可以调」；这里定义「页面本身
//! 处于什么生命周期、历史怎么走、失败怎么报」。两者通过 [`PageId`] 关联——本模块每次导航都
//! 签发新的页面身份，宿主据此让旧页面的绑定桥失效。

use std::rc::Rc;

/// 页面身份。与 `apex::app::web_bridge::PageId` 同构，便于宿主在两者间直接传递。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PageId(u64);

impl PageId {
    /// 由调用方分配的稳定编号构造。
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// 原始编号。
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// 导航判定的结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationDecision {
    /// 允许导航。
    Allow,
    /// 拒绝导航。
    Deny,
}

/// 导航策略：按可信前缀白名单判定。
#[derive(Debug, Default, Clone)]
pub struct NavigationPolicy {
    allowed_prefixes: Vec<String>,
    allow_about_blank: bool,
}

impl NavigationPolicy {
    /// 创建仅允许 `about:blank` 的最小策略。
    #[must_use]
    pub fn new() -> Self {
        Self {
            allowed_prefixes: Vec::new(),
            allow_about_blank: true,
        }
    }

    /// 追加一个允许的 URL 前缀。
    pub fn allow_prefix(&mut self, prefix: impl Into<String>) {
        let prefix = prefix.into();
        if !self.allowed_prefixes.contains(&prefix) {
            self.allowed_prefixes.push(prefix);
        }
    }

    /// 是否允许 `about:blank`。
    pub fn set_allow_about_blank(&mut self, allow: bool) {
        self.allow_about_blank = allow;
    }

    /// 判定一次导航（不含新窗口分流，新窗口由宿主单独处理）。
    #[must_use]
    pub fn decide(&self, url: &str) -> NavigationDecision {
        if self.allow_about_blank && url == "about:blank" {
            return NavigationDecision::Allow;
        }
        if self
            .allowed_prefixes
            .iter()
            .any(|prefix| url.starts_with(prefix.as_str()))
        {
            NavigationDecision::Allow
        } else {
            NavigationDecision::Deny
        }
    }
}

/// WebView 的加载状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadState {
    /// 尚未开始任何导航。
    Idle,
    /// 正在加载。
    Loading,
    /// 加载完成。
    Loaded,
    /// 加载失败。
    Failed,
}

/// 渲染进程的可用性。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProcessStatus {
    /// 进程正常。
    Running,
    /// 进程崩溃或被杀，携带诊断信息。
    Crashed(String),
    /// 进程被宿主主动终止（关闭/销毁）。
    Terminated,
}

/// WebView 宿主命令。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebViewCommand {
    /// 导航到指定地址。
    Navigate(String),
    /// 在页面内执行脚本。
    Eval(String),
    /// 后退一页。
    Back,
    /// 前进一页。
    Forward,
    /// 重新加载当前页。
    Reload,
    /// 向页面投递一条类型化消息。
    PostMessage {
        /// 消息通道名。
        channel: String,
        /// 已序列化的负载。
        payload: String,
    },
    /// 关闭页面。
    Close,
}

/// 命令被拒绝的原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebViewError {
    /// 页面已关闭，所有命令失效。
    Closed,
    /// 导航目标不在允许范围内。
    NavigationDenied(String),
    /// 没有可后退/前进的历史条目。
    NoHistory,
    /// 渲染进程不可用。
    ProcessUnavailable,
}

impl WebViewError {
    /// 便于宿主直接展示的中文描述。
    #[must_use]
    pub const fn message(&self) -> &str {
        match self {
            Self::Closed => "页面已关闭",
            Self::NavigationDenied(_) => "导航目标被策略拒绝",
            Self::NoHistory => "没有可用的历史记录",
            Self::ProcessUnavailable => "渲染进程不可用",
        }
    }
}

/// 一条导航历史记录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    url: String,
    page: PageId,
}

impl HistoryEntry {
    /// 记录对应的地址。
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// 该条目对应的页面身份。导航会签发新身份，因此旧页面的桥接随即失效。
    #[must_use]
    pub const fn page(&self) -> PageId {
        self.page
    }
}

/// WebView 生命周期状态机。
///
/// 只持有纯数据：URL 历史、当前索引、加载状态、进程状态与消息记录。具体的原生视图由
/// 适配器持有，本状态机通过返回 [`WebViewCommand`] 告知适配器该做什么。
#[derive(Debug, Clone)]
pub struct WebViewLifecycle {
    history: Vec<HistoryEntry>,
    cursor: usize,
    state: LoadState,
    process: ProcessStatus,
    closed: bool,
    policy: NavigationPolicy,
    next_page: u64,
    /// 宿主已向页面投递、但尚未被页面确认的消息。
    outbox: Rc<std::cell::RefCell<Vec<(String, String)>>>,
    last_error: Option<String>,
}

impl Default for WebViewLifecycle {
    fn default() -> Self {
        Self::new()
    }
}

impl WebViewLifecycle {
    /// 创建尚未加载任何页面的生命周期。
    #[must_use]
    pub fn new() -> Self {
        Self {
            history: Vec::new(),
            cursor: 0,
            state: LoadState::Idle,
            process: ProcessStatus::Running,
            closed: false,
            policy: NavigationPolicy::new(),
            next_page: 1,
            outbox: Rc::default(),
            last_error: None,
        }
    }

    /// 设置导航策略。
    pub fn set_policy(&mut self, policy: NavigationPolicy) {
        self.policy = policy;
    }

    /// 当前导航策略。
    #[must_use]
    pub const fn policy(&self) -> &NavigationPolicy {
        &self.policy
    }

    /// 当前加载状态。
    #[must_use]
    pub const fn state(&self) -> LoadState {
        self.state
    }

    /// 当前进程状态。
    #[must_use]
    pub const fn process(&self) -> &ProcessStatus {
        &self.process
    }

    /// 页面是否已关闭。
    #[must_use]
    pub const fn is_closed(&self) -> bool {
        self.closed
    }

    /// 当前页面身份；未加载任何页面时为 `None`。
    #[must_use]
    pub fn current_page(&self) -> Option<PageId> {
        self.current_entry().map(HistoryEntry::page)
    }

    /// 当前地址。
    #[must_use]
    pub fn current_url(&self) -> Option<&str> {
        self.current_entry().map(HistoryEntry::url)
    }

    /// 最近一次失败原因。
    #[must_use]
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// 是否可以后退。
    #[must_use]
    pub const fn can_go_back(&self) -> bool {
        self.cursor > 0 && !self.history.is_empty()
    }

    /// 是否可以前进。
    #[must_use]
    pub fn can_go_forward(&self) -> bool {
        !self.history.is_empty() && self.cursor + 1 < self.history.len()
    }

    /// 已投递但尚未确认的消息数量。
    #[must_use]
    pub fn pending_messages(&self) -> usize {
        self.outbox.borrow().len()
    }

    /// 发出一个命令，返回适配器应执行的原生动作。
    ///
    /// # Errors
    /// 页面已关闭、导航被策略拒绝、无历史可走或进程不可用时返回对应错误。
    pub fn dispatch(
        &mut self,
        command: WebViewCommand,
    ) -> Result<Option<WebViewCommand>, WebViewError> {
        if self.closed {
            return Err(WebViewError::Closed);
        }
        match command {
            WebViewCommand::Navigate(url) => {
                if !matches!(self.policy.decide(&url), NavigationDecision::Allow) {
                    return Err(WebViewError::NavigationDenied(url));
                }
                let page = PageId::new(self.next_page);
                self.next_page = self.next_page.wrapping_add(1);
                // 截断前进历史，再压入新条目。
                self.history.truncate(self.cursor + 1);
                self.history.push(HistoryEntry {
                    url: url.clone(),
                    page,
                });
                self.cursor = self.history.len() - 1;
                self.state = LoadState::Loading;
                Ok(Some(WebViewCommand::Navigate(url)))
            }
            WebViewCommand::Back => {
                if !self.can_go_back() {
                    return Err(WebViewError::NoHistory);
                }
                self.cursor -= 1;
                self.state = LoadState::Loading;
                let url = self.current_url().unwrap_or_default().to_owned();
                Ok(Some(WebViewCommand::Navigate(url)))
            }
            WebViewCommand::Forward => {
                if !self.can_go_forward() {
                    return Err(WebViewError::NoHistory);
                }
                self.cursor += 1;
                self.state = LoadState::Loading;
                let url = self.current_url().unwrap_or_default().to_owned();
                Ok(Some(WebViewCommand::Navigate(url)))
            }
            WebViewCommand::Reload => {
                if matches!(self.process, ProcessStatus::Crashed(_)) {
                    return Err(WebViewError::ProcessUnavailable);
                }
                self.state = LoadState::Loading;
                Ok(Some(WebViewCommand::Reload))
            }
            WebViewCommand::Eval(_) | WebViewCommand::PostMessage { .. } => {
                if matches!(self.process, ProcessStatus::Crashed(_)) {
                    return Err(WebViewError::ProcessUnavailable);
                }
                if let WebViewCommand::PostMessage { channel, payload } = &command {
                    self.outbox
                        .borrow_mut()
                        .push((channel.clone(), payload.clone()));
                }
                Ok(Some(command))
            }
            WebViewCommand::Close => {
                self.closed = true;
                self.process = ProcessStatus::Terminated;
                self.state = LoadState::Idle;
                self.outbox.borrow_mut().clear();
                Ok(Some(WebViewCommand::Close))
            }
        }
    }

    /// 适配器报告加载完成。
    pub fn loaded(&mut self) {
        self.state = LoadState::Loaded;
        self.last_error = None;
    }

    /// 适配器报告加载失败。
    pub fn load_failed(&mut self, reason: impl Into<String>) {
        self.state = LoadState::Failed;
        self.last_error = Some(reason.into());
    }

    /// 适配器报告渲染进程崩溃。
    pub fn process_crashed(&mut self, reason: impl Into<String>) {
        let reason = reason.into();
        self.process = ProcessStatus::Crashed(reason.clone());
        self.state = LoadState::Failed;
        self.last_error = Some(reason);
    }

    /// 适配器报告页面已确认收到某条消息。
    pub fn message_acknowledged(&mut self) {
        let _ = self.outbox.borrow_mut().pop();
    }

    /// 当前历史长度（含前进条目）。
    #[must_use]
    pub fn history_len(&self) -> usize {
        self.history.len()
    }

    /// 当前历史位置。
    #[must_use]
    pub const fn history_index(&self) -> usize {
        self.cursor
    }

    fn current_entry(&self) -> Option<&HistoryEntry> {
        self.history.get(self.cursor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lifecycle_with_policy() -> WebViewLifecycle {
        let mut policy = NavigationPolicy::new();
        policy.allow_prefix("https://app.example/");
        let mut lifecycle = WebViewLifecycle::new();
        lifecycle.set_policy(policy);
        lifecycle
    }

    #[test]
    fn navigation_respects_policy_and_issues_a_fresh_page_identity() {
        let mut lifecycle = lifecycle_with_policy();
        assert_eq!(lifecycle.current_page(), None);

        let first = lifecycle
            .dispatch(WebViewCommand::Navigate("https://app.example/a".into()))
            .unwrap_or_else(|_| unreachable!());
        assert!(matches!(first, Some(WebViewCommand::Navigate(_))));
        let page_a = lifecycle.current_page().unwrap_or_else(|| unreachable!());
        assert_eq!(lifecycle.state(), LoadState::Loading);

        // 被拒绝的导航不改变历史与页面身份。
        assert!(matches!(
            lifecycle.dispatch(WebViewCommand::Navigate("https://evil.example/".into())),
            Err(WebViewError::NavigationDenied(_))
        ));
        assert_eq!(lifecycle.current_page(), Some(page_a));
        assert_eq!(lifecycle.history_len(), 1);

        // 新导航签发新身份。
        let _ = lifecycle.dispatch(WebViewCommand::Navigate("https://app.example/b".into()));
        let page_b = lifecycle.current_page().unwrap_or_else(|| unreachable!());
        assert_ne!(page_a, page_b);
        assert_eq!(lifecycle.history_len(), 2);
    }

    #[test]
    fn history_back_forward_and_truncation_behave_like_a_browser() {
        let mut lifecycle = lifecycle_with_policy();
        for suffix in ["a", "b", "c"] {
            let _ = lifecycle.dispatch(WebViewCommand::Navigate(format!(
                "https://app.example/{suffix}"
            )));
        }
        assert_eq!(lifecycle.current_url(), Some("https://app.example/c"));
        assert_eq!(lifecycle.history_index(), 2);
        assert!(lifecycle.can_go_back());
        assert!(!lifecycle.can_go_forward());

        // 后退两步。
        let _ = lifecycle.dispatch(WebViewCommand::Back);
        let _ = lifecycle.dispatch(WebViewCommand::Back);
        assert_eq!(lifecycle.current_url(), Some("https://app.example/a"));
        assert!(!lifecycle.can_go_back());
        assert!(lifecycle.can_go_forward());

        // 在中间位置发起新导航会截断前进历史。
        let _ = lifecycle.dispatch(WebViewCommand::Navigate("https://app.example/z".into()));
        assert_eq!(lifecycle.history_len(), 2);
        assert!(!lifecycle.can_go_forward());

        // 到边界后返回 NoHistory。
        let _ = lifecycle.dispatch(WebViewCommand::Back);
        assert_eq!(
            lifecycle.dispatch(WebViewCommand::Back),
            Err(WebViewError::NoHistory)
        );
        assert_eq!(
            lifecycle.dispatch(WebViewCommand::Forward),
            Ok(Some(WebViewCommand::Navigate(
                "https://app.example/z".into()
            )))
        );
    }

    #[test]
    fn process_crash_blocks_commands_until_reported_and_records_the_reason() {
        let mut lifecycle = lifecycle_with_policy();
        let _ = lifecycle.dispatch(WebViewCommand::Navigate("https://app.example/a".into()));
        lifecycle.loaded();
        assert_eq!(lifecycle.state(), LoadState::Loaded);

        lifecycle.process_crashed("renderer exited with code 0xC0000005");
        assert!(matches!(lifecycle.process(), ProcessStatus::Crashed(_)));
        assert_eq!(lifecycle.state(), LoadState::Failed);
        assert!(
            lifecycle
                .last_error()
                .is_some_and(|error| error.contains("0xC0000005"))
        );
        // 崩溃后脚本、消息与重载都被拒绝。
        assert_eq!(
            lifecycle.dispatch(WebViewCommand::Eval("1+1".into())),
            Err(WebViewError::ProcessUnavailable)
        );
        assert_eq!(
            lifecycle.dispatch(WebViewCommand::Reload),
            Err(WebViewError::ProcessUnavailable)
        );
        assert_eq!(
            lifecycle.dispatch(WebViewCommand::PostMessage {
                channel: "app".into(),
                payload: "{}".into()
            }),
            Err(WebViewError::ProcessUnavailable)
        );
    }

    #[test]
    fn messages_are_queued_until_acknowledged_and_cleared_on_close() {
        let mut lifecycle = lifecycle_with_policy();
        let _ = lifecycle.dispatch(WebViewCommand::Navigate("https://app.example/a".into()));
        for index in 0..3 {
            let _ = lifecycle.dispatch(WebViewCommand::PostMessage {
                channel: "app".into(),
                payload: index.to_string(),
            });
        }
        assert_eq!(lifecycle.pending_messages(), 3);
        lifecycle.message_acknowledged();
        assert_eq!(lifecycle.pending_messages(), 2);

        // 关闭后清空队列并拒绝一切命令。
        let _ = lifecycle.dispatch(WebViewCommand::Close);
        assert!(lifecycle.is_closed());
        assert_eq!(lifecycle.pending_messages(), 0);
        assert_eq!(lifecycle.process(), &ProcessStatus::Terminated);
        assert_eq!(
            lifecycle.dispatch(WebViewCommand::Navigate("https://app.example/b".into())),
            Err(WebViewError::Closed)
        );
    }

    #[test]
    fn load_failure_sets_state_and_is_cleared_by_a_later_success() {
        let mut lifecycle = lifecycle_with_policy();
        let _ = lifecycle.dispatch(WebViewCommand::Navigate("https://app.example/a".into()));
        lifecycle.load_failed("net::ERR_CONNECTION_RESET");
        assert_eq!(lifecycle.state(), LoadState::Failed);
        assert_eq!(lifecycle.last_error(), Some("net::ERR_CONNECTION_RESET"));

        let _ = lifecycle.dispatch(WebViewCommand::Reload);
        lifecycle.loaded();
        assert_eq!(lifecycle.state(), LoadState::Loaded);
        assert_eq!(lifecycle.last_error(), None);
    }
}
