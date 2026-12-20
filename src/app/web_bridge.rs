//! MyGo `ipc.go` / `typescript.go` 对标：WebView 页面桥的类型化绑定契约。
//!
//! 上游 `ipc.go:111` 把绑定建模为一组**有名字、有参数类型**的可调用方法，`:465` 再补上
//! page 生命周期、trusted 来源判定、事件通道与取消；`typescript.go:21` 依据同一份绑定定义
//! 生成调用方类型声明。
//!
//! Apex 的 `apex::app::ipc` 是 worker 之间的定长帧传输，`apex::app::plugin` 是能力授权，
//! 两者都不构成「页面能调什么、谁可以调、调用何时失效」的契约。本模块补上这一层：
//!
//! - [`BindingRegistry`] 声明可绑定方法及其参数形状；
//! - [`PageBridge`] 携带 page 身份与 trusted 标志，只有 trusted 页面能调用受限方法；
//! - 每次调用生成 [`BindingCall`]，其中带取消令牌，页面关闭或导航后自动失效；
//! - [`BindingRegistry::typescript_declaration`] 由同一份定义生成与之逐项对应的 `.d.ts`。

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::rc::Rc;

/// 绑定参数的静态类型。只描述页面与服务之间需要对齐的传输形状。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamType {
    /// JSON 字符串。
    String,
    /// 双精度数值。
    Number,
    /// 布尔值。
    Boolean,
    /// 任意 JSON 值（在 TS 中声明为 `unknown`）。
    Json,
}

impl ParamType {
    /// 对应的 TypeScript 类型写法。
    #[must_use]
    pub const fn typescript(self) -> &'static str {
        match self {
            Self::String => "string",
            Self::Number => "number",
            Self::Boolean => "boolean",
            Self::Json => "unknown",
        }
    }
}

/// 单个绑定方法的声明。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    name: String,
    params: Vec<(String, ParamType)>,
    trusted_only: bool,
}

impl Binding {
    /// 声明一个可被页面调用的方法。
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        params: Vec<(String, ParamType)>,
        trusted_only: bool,
    ) -> Self {
        Self {
            name: name.into(),
            params,
            trusted_only,
        }
    }

    /// 方法名。
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 参数形状。
    #[must_use]
    pub fn params(&self) -> &[(String, ParamType)] {
        &self.params
    }

    /// 是否只允许可信页面调用。
    #[must_use]
    pub const fn trusted_only(&self) -> bool {
        self.trusted_only
    }

    fn signature(&self, indent: &str) -> String {
        let params = self
            .params
            .iter()
            .map(|(name, ty)| format!("{name}: {}", ty.typescript()))
            .collect::<Vec<_>>()
            .join(", ");
        format!("{indent}{}({params}): Promise<unknown>;", self.name)
    }
}

/// 绑定声明集合。
#[derive(Debug, Default, Clone)]
pub struct BindingRegistry {
    bindings: BTreeMap<String, Binding>,
}

impl BindingRegistry {
    /// 创建空注册表。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 注册一个方法声明。同名声明会被替换，因此重复注册是幂等的。
    pub fn bind(&mut self, binding: Binding) {
        self.bindings.insert(binding.name().to_owned(), binding);
    }

    /// 按名字查询声明。
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Binding> {
        self.bindings.get(name)
    }

    /// 已声明的方法数量。
    #[must_use]
    pub fn len(&self) -> usize {
        self.bindings.len()
    }

    /// 是否没有任何声明。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }

    /// 由同一份声明生成与服务端逐项对应的 TypeScript 类型定义。
    ///
    /// 生成结果按方法名排序，保证输出稳定可复现。
    #[must_use]
    pub fn typescript_declaration(&self, namespace: &str) -> String {
        let mut out = String::new();
        // `write!` 到 `String` 不会失败，忽略返回值即可。
        let _ = writeln!(out, "declare namespace {namespace} {{");
        for binding in self.bindings.values() {
            let _ = writeln!(out, "{}", binding.signature("  "));
        }
        let _ = writeln!(out, "}}");
        out
    }
}

/// 页面身份。每个页面拥有独立身份，导航会签发新身份。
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

/// 页面桥的调用被拒绝的原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BridgeError {
    /// 该页面已经关闭或已导航到新页面，调用失效。
    StalePage,
    /// 方法未在 [`BindingRegistry`] 中声明。
    UnknownMethod(String),
    /// 该方法要求可信来源，而当前页面不是。
    UntrustedSource,
    /// 参数个数与方法声明不符。
    ArityMismatch {
        /// 方法名。
        method: String,
        /// 声明期望的参数个数。
        expected: usize,
        /// 实际提供的参数个数。
        actual: usize,
    },
}

/// 一次通过校验的绑定调用。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindingCall {
    page: PageId,
    method: String,
    args: Vec<String>,
    cancelled: Rc<std::cell::Cell<bool>>,
}

impl BindingCall {
    /// 发起调用的页面。
    #[must_use]
    pub const fn page(&self) -> PageId {
        self.page
    }

    /// 被调用的方法名。
    #[must_use]
    pub fn method(&self) -> &str {
        &self.method
    }

    /// 已序列化的参数（按声明顺序）。
    #[must_use]
    pub fn args(&self) -> &[String] {
        &self.args
    }

    /// 该调用是否已被取消。页面关闭或导航后，未完成的服务端工作应据此停止。
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.get()
    }

    /// 主动取消该调用。
    pub fn cancel(&self) {
        self.cancelled.set(true);
    }
}

/// 单个页面的桥接会话。
///
/// 页面关闭或导航后调用 [`Self::invalidate`]，此后的任何调用都会得到
/// [`BridgeError::StalePage`]，同时既有的在途调用被标记为已取消。
#[derive(Debug, Clone)]
pub struct PageBridge {
    page: PageId,
    trusted: bool,
    closed: Rc<std::cell::Cell<bool>>,
    in_flight: Rc<std::cell::RefCell<Vec<Rc<std::cell::Cell<bool>>>>>,
}

impl PageBridge {
    /// 为一个页面创建桥接会话。
    #[must_use]
    pub fn new(page: PageId, trusted: bool) -> Self {
        Self {
            page,
            trusted,
            closed: Rc::new(std::cell::Cell::new(false)),
            in_flight: Rc::new(std::cell::RefCell::new(Vec::new())),
        }
    }

    /// 页面身份。
    #[must_use]
    pub const fn page(&self) -> PageId {
        self.page
    }

    /// 是否为可信来源。只有 trusted 页面可以调用 `trusted_only` 方法。
    #[must_use]
    pub const fn is_trusted(&self) -> bool {
        self.trusted
    }

    /// 页面是否已失效。
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.closed.get()
    }

    /// 使该页面失效：拒绝后续调用并取消所有在途调用。
    pub fn invalidate(&self) {
        self.closed.set(true);
        for token in self.in_flight.borrow().iter() {
            token.set(true);
        }
        self.in_flight.borrow_mut().clear();
    }

    /// 依据注册表校验并创建一次调用。
    ///
    /// # Errors
    /// 页面失效、方法未声明、来源不可信或参数个数不符时返回对应的 [`BridgeError`]。
    pub fn call(
        &self,
        registry: &BindingRegistry,
        method: &str,
        args: Vec<String>,
    ) -> Result<BindingCall, BridgeError> {
        if self.is_closed() {
            return Err(BridgeError::StalePage);
        }
        let Some(binding) = registry.get(method) else {
            return Err(BridgeError::UnknownMethod(method.to_owned()));
        };
        if binding.trusted_only() && !self.trusted {
            return Err(BridgeError::UntrustedSource);
        }
        if args.len() != binding.params().len() {
            return Err(BridgeError::ArityMismatch {
                method: method.to_owned(),
                expected: binding.params().len(),
                actual: args.len(),
            });
        }
        let cancelled = Rc::new(std::cell::Cell::new(false));
        self.in_flight.borrow_mut().push(Rc::clone(&cancelled));
        Ok(BindingCall {
            page: self.page,
            method: method.to_owned(),
            args,
            cancelled,
        })
    }

    /// 完成一次调用，将其从在途集合中移除。
    pub fn complete(&self, call: &BindingCall) {
        let key = Rc::clone(&call.cancelled);
        self.in_flight
            .borrow_mut()
            .retain(|token| !Rc::ptr_eq(token, &key));
    }

    /// 当前在途调用数。
    #[must_use]
    pub fn in_flight(&self) -> usize {
        self.in_flight.borrow().len()
    }
}

/// 导航被拒绝的原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigationDecision {
    /// 允许导航到该地址。
    Allow,
    /// 拒绝导航（地址不在允许范围内）。
    Deny,
    /// 拒绝并在新窗口打开（页面不应接管主视图）。
    OpenExternally,
}

/// 导航策略：按可信前缀白名单判定，并对 `_blank` 目标分流。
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

    /// 判定一次导航。
    #[must_use]
    pub fn decide(&self, url: &str, new_window: bool) -> NavigationDecision {
        if new_window {
            // 页面不应通过 `_blank` 把主视图导航走；交由宿主决定是否外部打开。
            return NavigationDecision::OpenExternally;
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn registry() -> BindingRegistry {
        let mut registry = BindingRegistry::new();
        registry.bind(Binding::new(
            "setTheme",
            vec![("theme".into(), ParamType::String)],
            false,
        ));
        registry.bind(Binding::new(
            "readSecret",
            vec![("key".into(), ParamType::String)],
            true,
        ));
        registry.bind(Binding::new("ping", Vec::new(), false));
        registry
    }

    #[test]
    fn registry_generates_typescript_matching_the_declarations() {
        let source = registry().typescript_declaration("ApexBridge");
        assert!(source.starts_with("declare namespace ApexBridge {"));
        assert!(source.contains("  ping(): Promise<unknown>;"));
        assert!(source.contains("  readSecret(key: string): Promise<unknown>;"));
        assert!(source.contains("  setTheme(theme: string): Promise<unknown>;"));
        assert!(source.trim_end().ends_with('}'));
        // 未声明的方法不应出现在生成结果里。
        assert!(!source.contains("unknownMethod"));
    }

    #[test]
    fn call_validation_rejects_unknown_untrusted_and_wrong_arity() {
        let registry = registry();
        let trusted = PageBridge::new(PageId::new(1), true);
        let untrusted = PageBridge::new(PageId::new(2), false);

        // 未声明的方法。
        assert_eq!(
            trusted.call(&registry, "missing", Vec::new()),
            Err(BridgeError::UnknownMethod("missing".into()))
        );
        // 参数个数不符。
        assert_eq!(
            trusted.call(&registry, "setTheme", Vec::new()),
            Err(BridgeError::ArityMismatch {
                method: "setTheme".into(),
                expected: 1,
                actual: 0,
            })
        );
        // 可信方法对不可信页面关闭。
        assert_eq!(
            untrusted.call(&registry, "readSecret", vec!["k".into()]),
            Err(BridgeError::UntrustedSource)
        );
        // 可信页面可以调用可信方法。
        let call = trusted
            .call(&registry, "readSecret", vec!["k".into()])
            .unwrap_or_else(|_| unreachable!());
        assert_eq!(call.method(), "readSecret");
        assert_eq!(call.page(), PageId::new(1));
        // 非可信方法对任意页面开放。
        assert!(untrusted.call(&registry, "ping", Vec::new()).is_ok());
    }

    #[test]
    fn invalidating_a_page_rejects_calls_and_cancels_in_flight_work() {
        let registry = registry();
        let bridge = PageBridge::new(PageId::new(7), true);
        let first = bridge
            .call(&registry, "ping", Vec::new())
            .unwrap_or_else(|_| unreachable!());
        let second = bridge
            .call(&registry, "setTheme", vec!["dark".into()])
            .unwrap_or_else(|_| unreachable!());
        assert_eq!(bridge.in_flight(), 2);
        assert!(!first.is_cancelled());

        // 完成其中一次调用后它不再计入在途。
        bridge.complete(&first);
        assert_eq!(bridge.in_flight(), 1);

        // 导航/关闭使页面失效：在途调用被取消，后续调用被拒绝。
        bridge.invalidate();
        assert!(bridge.is_closed());
        assert!(second.is_cancelled());
        assert_eq!(bridge.in_flight(), 0);
        assert_eq!(
            bridge.call(&registry, "ping", Vec::new()),
            Err(BridgeError::StalePage)
        );
    }

    #[test]
    fn navigation_policy_allows_trusted_prefixes_and_diverts_new_windows() {
        let mut policy = NavigationPolicy::new();
        policy.allow_prefix("https://app.example/");
        assert_eq!(
            policy.decide("about:blank", false),
            NavigationDecision::Allow
        );
        assert_eq!(
            policy.decide("https://app.example/panel", false),
            NavigationDecision::Allow
        );
        assert_eq!(
            policy.decide("https://evil.example/app.example/", false),
            NavigationDecision::Deny
        );
        assert_eq!(
            policy.decide("https://app.example/panel", true),
            NavigationDecision::OpenExternally
        );
        // 关闭 about:blank 后它也被拒绝。
        policy.set_allow_about_blank(false);
        assert_eq!(
            policy.decide("about:blank", false),
            NavigationDecision::Deny
        );
    }
}
