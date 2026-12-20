//! 系统代理与网络健康配置服务（#99，对齐 Viva / MyGo 桌面网络集成）。
//!
//! 遵循只读优先与隐私脱敏原则：读取系统/环境代理配置（`HTTP_PROXY`/`HTTPS_PROXY`/`NO_PROXY`），
//! 在 `Debug`/日志输出中自动隐藏用户名与密码凭据，不伪造未探测到的写入权限。

use std::fmt;

use crate::platform::services::ServiceError;

/// 系统代理配置快照（`Debug` 输出自动对 URL 凭据脱敏）。
#[derive(Default, Clone, PartialEq, Eq)]
pub struct ProxyConfig {
    http_proxy: Option<String>,
    https_proxy: Option<String>,
    no_proxy: Vec<String>,
    pac_url: Option<String>,
}

impl ProxyConfig {
    /// 构造代理配置快照。
    #[must_use]
    pub const fn new(
        http_proxy: Option<String>,
        https_proxy: Option<String>,
        no_proxy: Vec<String>,
        pac_url: Option<String>,
    ) -> Self {
        Self {
            http_proxy,
            https_proxy,
            no_proxy,
            pac_url,
        }
    }

    /// HTTP 代理地址。
    #[must_use]
    pub fn http_proxy(&self) -> Option<&str> {
        self.http_proxy.as_deref()
    }

    /// HTTPS 代理地址。
    #[must_use]
    pub fn https_proxy(&self) -> Option<&str> {
        self.https_proxy.as_deref()
    }

    /// 绕过代理的主机/网段列表。
    #[must_use]
    pub fn no_proxy(&self) -> &[String] {
        &self.no_proxy
    }

    /// 自动代理配置（PAC）脚本地址。
    #[must_use]
    pub fn pac_url(&self) -> Option<&str> {
        self.pac_url.as_deref()
    }

    /// 判断目标主机名是否命中 `no_proxy` 绕过列表。
    #[must_use]
    pub fn should_bypass(&self, host: &str) -> bool {
        let lower = host.trim().to_ascii_lowercase();
        self.no_proxy.iter().any(|entry| {
            let pat = entry.trim().to_ascii_lowercase();
            pat == "*"
                || lower == pat
                || (pat.starts_with('.') && lower.ends_with(&pat))
                || lower.ends_with(&format!(".{pat}"))
        })
    }
}

/// 剥离 URL 中 `user:pass@` 凭据段，防止代理密码泄漏到诊断日志。
#[must_use]
pub fn redact_proxy_url(url: &str) -> String {
    if let Some((scheme, rest)) = url.split_once("://")
        && let Some((_creds, host)) = rest.split_once('@')
    {
        return format!("{scheme}://***@{host}");
    }
    url.to_owned()
}

impl fmt::Debug for ProxyConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProxyConfig")
            .field(
                "http_proxy",
                &self.http_proxy.as_deref().map(redact_proxy_url),
            )
            .field(
                "https_proxy",
                &self.https_proxy.as_deref().map(redact_proxy_url),
            )
            .field("no_proxy", &self.no_proxy)
            .field("pac_url", &self.pac_url.as_deref().map(redact_proxy_url))
            .finish()
    }
}

/// 从给定环境变量快照解析代理配置（纯函数，便于并行单元测试）。
#[must_use]
pub fn parse_proxy_from_env(
    http: Option<&str>,
    https: Option<&str>,
    no_proxy: Option<&str>,
) -> ProxyConfig {
    let clean = |opt: Option<&str>| {
        opt.map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    let bypass = no_proxy
        .map(|raw| {
            raw.split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    ProxyConfig::new(clean(http), clean(https), bypass, None)
}

/// 读取当前系统环境代理配置（支持 `HTTPS_PROXY`/`HTTP_PROXY`/`NO_PROXY` 及大小写变体）。
///
/// # Errors
/// 在不具备系统代理读取能力的受限环境保留 [`ServiceError`] 返回通路。
pub fn read_system_proxy() -> Result<ProxyConfig, ServiceError> {
    let read_var = |upper: &str, lower: &str| {
        std::env::var(upper)
            .ok()
            .or_else(|| std::env::var(lower).ok())
    };
    let http = read_var("HTTP_PROXY", "http_proxy");
    let https = read_var("HTTPS_PROXY", "https_proxy");
    let no_proxy = read_var("NO_PROXY", "no_proxy");
    Ok(parse_proxy_from_env(
        http.as_deref(),
        https.as_deref(),
        no_proxy.as_deref(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proxy_config_redacts_credentials_and_evaluates_no_proxy() {
        let cfg = parse_proxy_from_env(
            Some("http://alice:s3cr3t@proxy.corp:8080"),
            Some("https://bob:pw@proxy.corp:8443"),
            Some("localhost, 127.0.0.1, .internal.local"),
        );
        let dbg = format!("{cfg:?}");
        assert!(!dbg.contains("s3cr3t"));
        assert!(!dbg.contains("bob:pw"));
        assert!(dbg.contains("***@proxy.corp:8080"));
        assert!(cfg.should_bypass("localhost"));
        assert!(cfg.should_bypass("api.internal.local"));
        assert!(!cfg.should_bypass("example.com"));
    }
}
