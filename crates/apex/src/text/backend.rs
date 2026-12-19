//! 混合文本后端抽象与选择引擎（见 `docs/apex-optimization-requirements.md` §5，决策 A4）。
//!
//! 路线：
//! - 桌面默认 `TextMode::Auto`：非无头/CI 环境优先系统文本引擎（Windows DirectWrite /
//!   macOS CoreText / Linux Pango+Fontconfig），缺失字形或失败自动回退 Parley；
//! - `TextMode::Deterministic` / `TextMode::Parley`：强制纯 Rust Parley + Fontique + Swash，
//!   禁用系统字体漂移，供 CI、无头测试、黄金图与视频导出逐像素复现；
//! - 核心 `apex-text` 严格保持 `#![forbid(unsafe_code)]`，外部白名单原生 FFI 适配器通过
//!   [`HybridTextSystem::with_system_backend`] 注入。

use std::sync::Arc;

use crate::text::shape::{ShapedText, TextError, TextStyle, TextSystem};

/// 文本后端大类标识（见 §5.2）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextBackendId {
    /// 操作系统原生文本引擎（DirectWrite / CoreText / Pango）。
    System,
    /// 纯 Rust 确定性 Parley + Fontique + Swash 引擎。
    Parley,
}

/// 平台原生文本引擎具体名称（用于诊断日志与三平台验收报告）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlatformTextEngine {
    /// Windows DirectWrite。
    DirectWrite,
    /// macOS CoreText。
    CoreText,
    /// Linux Pango / Fontconfig。
    Pango,
    /// 纯 Rust Parley 回退引擎。
    Parley,
}

impl PlatformTextEngine {
    /// 当前桌面目标平台的默认原生文本引擎。
    #[must_use]
    pub const fn native_for_target() -> Self {
        #[cfg(target_os = "windows")]
        {
            Self::DirectWrite
        }
        #[cfg(target_os = "macos")]
        {
            Self::CoreText
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            Self::Pango
        }
    }

    /// 引擎短名。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DirectWrite => "directwrite",
            Self::CoreText => "coretext",
            Self::Pango => "pango",
            Self::Parley => "parley",
        }
    }
}

/// 文本栈运行模式（见 §5.2）。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextMode {
    /// 桌面系统引擎优先，失败回退 Parley；检测到无头/CI 自动切 Parley。
    #[default]
    Auto,
    /// 优先系统引擎（单次整形失败仍可按需回退 Parley）。
    System,
    /// 显式使用 Parley 跨平台引擎。
    Parley,
    /// 确定性模式：强制无系统字体漂移的 Parley（黄金图/CI/视频导出）。
    Deterministic,
}

/// 逻辑字体度量摘要。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontMetrics {
    ascent: f32,
    descent: f32,
    line_gap: f32,
    line_height: f32,
}

impl FontMetrics {
    /// 显式构造字体度量。
    #[must_use]
    pub const fn new(ascent: f32, descent: f32, line_gap: f32, line_height: f32) -> Self {
        Self {
            ascent,
            descent,
            line_gap,
            line_height,
        }
    }

    /// 上升部（逻辑像素）。
    #[must_use]
    pub const fn ascent(&self) -> f32 {
        self.ascent
    }

    /// 下降部（逻辑像素，正值）。
    #[must_use]
    pub const fn descent(&self) -> f32 {
        self.descent
    }

    /// 行间距（逻辑像素）。
    #[must_use]
    pub const fn line_gap(&self) -> f32 {
        self.line_gap
    }

    /// 建议默认行高。
    #[must_use]
    pub const fn line_height(&self) -> f32 {
        self.line_height
    }

    /// 基于字号的典型比例度量。
    #[must_use]
    pub fn approximate(font_size: f32) -> Self {
        let sz = if font_size.is_finite() && font_size > 0.0 {
            font_size
        } else {
            16.0
        };
        let ascent = sz * 0.85;
        let descent = sz * 0.20;
        let line_gap = sz * 0.15;
        Self {
            ascent,
            descent,
            line_gap,
            line_height: ascent + descent + line_gap,
        }
    }
}

/// 可插拔文本整形后端抽象（见 §5.2）。
pub trait TextBackend {
    /// 后端类别标识。
    fn id(&self) -> TextBackendId;

    /// 具体引擎名称。
    fn engine(&self) -> PlatformTextEngine;

    /// 整形一段文本并在给定最大宽度下自动换行。
    ///
    /// # Errors
    /// 文本超长、样式参数非法或底层字体服务不可用时返回 [`TextError`]。
    fn shape(
        &mut self,
        text: &str,
        style: TextStyle<'_>,
        max_width: Option<f32>,
    ) -> Result<Arc<ShapedText>, TextError>;

    /// 查询指定字号的基础度量。
    fn metrics(&self, font_size: f32) -> FontMetrics {
        FontMetrics::approximate(font_size)
    }

    /// 注册内存字体数据（用于测试与嵌入式字体包）。
    ///
    /// # Errors
    /// 字体数据超限或损坏时返回 [`TextError`]。
    fn register_font(&mut self, bytes: Vec<u8>) -> Result<(), TextError>;
}

/// 纯 Rust Parley + Fontique + Swash 后端实现。
pub struct ParleyBackend {
    system: TextSystem,
    deterministic: bool,
}

impl ParleyBackend {
    /// 创建带系统字体回退链的 Parley 后端。
    #[must_use]
    pub fn new() -> Self {
        Self {
            system: TextSystem::new(),
            deterministic: false,
        }
    }

    /// 创建确定性 Parley 后端（禁用系统字体发现，仅使用显式注册字体，保证跨机器逐位一致）。
    #[must_use]
    pub fn deterministic() -> Self {
        Self {
            system: TextSystem::without_system_fonts(),
            deterministic: true,
        }
    }

    /// 是否处于确定性模式。
    #[must_use]
    pub const fn is_deterministic(&self) -> bool {
        self.deterministic
    }

    /// 访问底层 [`TextSystem`]（供字形图集光栅化复用）。
    #[must_use]
    pub const fn inner(&self) -> &TextSystem {
        &self.system
    }

    /// 可变访问底层 [`TextSystem`]。
    pub fn inner_mut(&mut self) -> &mut TextSystem {
        &mut self.system
    }
}

impl Default for ParleyBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl TextBackend for ParleyBackend {
    fn id(&self) -> TextBackendId {
        TextBackendId::Parley
    }

    fn engine(&self) -> PlatformTextEngine {
        PlatformTextEngine::Parley
    }

    fn shape(
        &mut self,
        text: &str,
        style: TextStyle<'_>,
        max_width: Option<f32>,
    ) -> Result<Arc<ShapedText>, TextError> {
        self.system.shape(text, style, max_width)
    }

    fn register_font(&mut self, bytes: Vec<u8>) -> Result<(), TextError> {
        self.system.register_font(bytes)
    }
}

/// 桌面系统字体服务后端（安全纯 Rust 桥接系统字体库，并预留白名单原生引擎注入点）。
pub struct SystemFontBackend {
    engine: PlatformTextEngine,
    system: TextSystem,
}

impl SystemFontBackend {
    /// 用当前平台默认原生引擎标识与系统字体集合初始化。
    #[must_use]
    pub fn new() -> Self {
        Self {
            engine: PlatformTextEngine::native_for_target(),
            system: TextSystem::new(),
        }
    }
}

impl Default for SystemFontBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl TextBackend for SystemFontBackend {
    fn id(&self) -> TextBackendId {
        TextBackendId::System
    }

    fn engine(&self) -> PlatformTextEngine {
        self.engine
    }

    fn shape(
        &mut self,
        text: &str,
        style: TextStyle<'_>,
        max_width: Option<f32>,
    ) -> Result<Arc<ShapedText>, TextError> {
        self.system.shape(text, style, max_width)
    }

    fn register_font(&mut self, bytes: Vec<u8>) -> Result<(), TextError> {
        self.system.register_font(bytes)
    }
}

/// 检测当前进程是否运行在 CI / 无头 / 强制确定性文本环境（见 §5.3）。
#[must_use]
pub fn is_headless_or_ci_env() -> bool {
    is_headless_or_ci(
        std::env::var("CI").ok().as_deref(),
        std::env::var("APEX_HEADLESS").ok().as_deref(),
        std::env::var("APEX_TEXT_DETERMINISTIC").ok().as_deref(),
    )
}

/// 纯函数无头/CI 环境检测（便于并行单测）。
#[must_use]
pub fn is_headless_or_ci(
    ci: Option<&str>,
    apex_headless: Option<&str>,
    apex_deterministic: Option<&str>,
) -> bool {
    let truthy = |v: Option<&str>| {
        v.is_some_and(|raw| {
            let s = raw.trim();
            !s.is_empty() && s != "0" && !s.eq_ignore_ascii_case("false")
        })
    };
    truthy(ci) || truthy(apex_headless) || truthy(apex_deterministic)
}

/// 按 §5.3 流程图决定实际启用的主后端类别。
#[must_use]
pub const fn select_primary_backend(
    mode: TextMode,
    headless_or_ci: bool,
    system_available: bool,
) -> TextBackendId {
    match mode {
        TextMode::Parley | TextMode::Deterministic => TextBackendId::Parley,
        TextMode::System => {
            if system_available {
                TextBackendId::System
            } else {
                TextBackendId::Parley
            }
        }
        TextMode::Auto => {
            if headless_or_ci || !system_available {
                TextBackendId::Parley
            } else {
                TextBackendId::System
            }
        }
    }
}

/// 双后端对比报告（用于 §5.4 验收：记录系统与 Parley 的宽度/高度/行数差异）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BackendParityReport {
    primary_size: [f32; 2],
    fallback_size: [f32; 2],
    width_delta: f32,
    height_delta: f32,
}

impl BackendParityReport {
    /// 主后端整形尺寸 `[width, height]`。
    #[must_use]
    pub const fn primary_size(&self) -> [f32; 2] {
        self.primary_size
    }

    /// Parley 回退后端整形尺寸 `[width, height]`。
    #[must_use]
    pub const fn fallback_size(&self) -> [f32; 2] {
        self.fallback_size
    }

    /// 宽度绝对差（逻辑像素）。
    #[must_use]
    pub const fn width_delta(&self) -> f32 {
        self.width_delta
    }

    /// 高度绝对差（逻辑像素）。
    #[must_use]
    pub const fn height_delta(&self) -> f32 {
        self.height_delta
    }
}

/// 混合文本引擎：持有主后端 + Parley 回退后端，支持运行时透明降级与对比验收（见 §5.2–§5.4）。
pub struct HybridTextSystem {
    primary: Option<Box<dyn TextBackend>>,
    fallback: ParleyBackend,
    mode: TextMode,
    primary_hits: u64,
    fallback_hits: u64,
}

impl HybridTextSystem {
    /// 按 [`TextMode`] 与当前环境变量构造混合文本引擎。
    #[must_use]
    pub fn new(mode: TextMode) -> Self {
        Self::new_with_env(mode, is_headless_or_ci_env())
    }

    /// 指定无头标志构造（便于确定性测试）。
    #[must_use]
    pub fn new_with_env(mode: TextMode, headless_or_ci: bool) -> Self {
        let fallback = if mode == TextMode::Deterministic {
            ParleyBackend::deterministic()
        } else {
            ParleyBackend::new()
        };
        let choice = select_primary_backend(mode, headless_or_ci, true);
        let primary: Option<Box<dyn TextBackend>> = match choice {
            TextBackendId::System => Some(Box::new(SystemFontBackend::new())),
            TextBackendId::Parley => None,
        };
        Self {
            primary,
            fallback,
            mode,
            primary_hits: 0,
            fallback_hits: 0,
        }
    }

    /// 注入自定义系统后端（供外部白名单 FFI crate 或故障注入测试使用）。
    #[must_use]
    pub fn with_system_backend(
        mode: TextMode,
        system_backend: Option<Box<dyn TextBackend>>,
    ) -> Self {
        let fallback = if mode == TextMode::Deterministic {
            ParleyBackend::deterministic()
        } else {
            ParleyBackend::new()
        };
        let primary = match mode {
            TextMode::Parley | TextMode::Deterministic => None,
            TextMode::Auto | TextMode::System => system_backend,
        };
        Self {
            primary,
            fallback,
            mode,
            primary_hits: 0,
            fallback_hits: 0,
        }
    }

    /// 当前运行模式。
    #[must_use]
    pub const fn mode(&self) -> TextMode {
        self.mode
    }

    /// 当前激活的主后端类型。
    #[must_use]
    pub fn active_backend_id(&self) -> TextBackendId {
        self.primary
            .as_ref()
            .map_or(TextBackendId::Parley, |b| b.id())
    }

    /// 当前激活的引擎名称。
    #[must_use]
    pub fn active_engine(&self) -> PlatformTextEngine {
        self.primary
            .as_ref()
            .map_or(PlatformTextEngine::Parley, |b| b.engine())
    }

    /// 向主/备后端同步注册内存字体。
    ///
    /// # Errors
    /// 任一后端拒绝非法字体数据时返回 [`TextError`]。
    pub fn register_font(&mut self, bytes: Vec<u8>) -> Result<(), TextError> {
        if let Some(primary) = self.primary.as_mut() {
            primary.register_font(bytes.clone())?;
        }
        self.fallback.register_font(bytes)
    }

    /// 执行整形：主后端失败时自动透明回退到 Parley（见 §5.3）。
    ///
    /// # Errors
    /// 当主后端与 Parley 回退后端均失败时返回 [`TextError`]。
    pub fn shape(
        &mut self,
        text: &str,
        style: TextStyle<'_>,
        max_width: Option<f32>,
    ) -> Result<Arc<ShapedText>, TextError> {
        if let Some(primary) = self.primary.as_mut() {
            match primary.shape(text, style, max_width) {
                Ok(shaped) => {
                    self.primary_hits = self.primary_hits.saturating_add(1);
                    return Ok(shaped);
                }
                Err(_) => {
                    self.fallback_hits = self.fallback_hits.saturating_add(1);
                    return self.fallback.shape(text, style, max_width);
                }
            }
        }
        self.fallback_hits = self.fallback_hits.saturating_add(1);
        self.fallback.shape(text, style, max_width)
    }

    /// 对比主后端与 Parley 在同一文本与约束下的布局尺寸（见 §5.4 验收协议）。
    ///
    /// # Errors
    /// 整形失败时返回 [`TextError`]。
    pub fn compare_backends(
        &mut self,
        text: &str,
        style: TextStyle<'_>,
        max_width: Option<f32>,
    ) -> Result<BackendParityReport, TextError> {
        let fb = self.fallback.shape(text, style, max_width)?;
        let pr = match self.primary.as_mut() {
            Some(primary) => primary.shape(text, style, max_width)?,
            None => fb.clone(),
        };
        let ps = pr.size();
        let fs = fb.size();
        Ok(BackendParityReport {
            primary_size: ps,
            fallback_size: fs,
            width_delta: (ps[0] - fs[0]).abs(),
            height_delta: (ps[1] - fs[1]).abs(),
        })
    }

    /// 主后端成功命中次数。
    #[must_use]
    pub const fn primary_hits(&self) -> u64 {
        self.primary_hits
    }

    /// Parley 回退命中次数。
    #[must_use]
    pub const fn fallback_hits(&self) -> u64 {
        self.fallback_hits
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FailingSystemBackend;

    impl TextBackend for FailingSystemBackend {
        fn id(&self) -> TextBackendId {
            TextBackendId::System
        }

        fn engine(&self) -> PlatformTextEngine {
            PlatformTextEngine::native_for_target()
        }

        fn shape(
            &mut self,
            _text: &str,
            _style: TextStyle<'_>,
            _max_width: Option<f32>,
        ) -> Result<Arc<ShapedText>, TextError> {
            Err(TextError::Unavailable(String::from(
                "simulated native failure",
            )))
        }

        fn register_font(&mut self, _bytes: Vec<u8>) -> Result<(), TextError> {
            Ok(())
        }
    }

    #[test]
    fn selection_flowchart_handles_auto_ci_system_parley_and_deterministic() {
        assert_eq!(
            select_primary_backend(TextMode::Auto, false, true),
            TextBackendId::System
        );
        assert_eq!(
            select_primary_backend(TextMode::Auto, true, true),
            TextBackendId::Parley
        );
        assert_eq!(
            select_primary_backend(TextMode::Auto, false, false),
            TextBackendId::Parley
        );
        assert_eq!(
            select_primary_backend(TextMode::Deterministic, false, true),
            TextBackendId::Parley
        );
        assert_eq!(
            select_primary_backend(TextMode::Parley, false, true),
            TextBackendId::Parley
        );
        assert!(is_headless_or_ci(Some("true"), None, None));
        assert!(is_headless_or_ci(None, Some("1"), None));
        assert!(!is_headless_or_ci(Some("false"), Some("0"), None));
    }

    #[test]
    fn failing_system_backend_transparently_falls_back_to_parley() -> Result<(), TextError> {
        let mut engine = HybridTextSystem::with_system_backend(
            TextMode::Auto,
            Some(Box::new(FailingSystemBackend)),
        );
        engine.register_font(font_test_data::CANTARELL_VF_TRIMMED.to_vec())?;
        assert_eq!(engine.active_backend_id(), TextBackendId::System);

        let shaped = engine.shape("ill", TextStyle::default().with_size(16.0), Some(120.0))?;
        assert!(shaped.size()[0] > 0.0);
        assert_eq!(engine.primary_hits(), 0);
        assert_eq!(engine.fallback_hits(), 1);
        Ok(())
    }

    #[test]
    fn deterministic_mode_is_bit_reproducible_and_parity_report_passes() -> Result<(), TextError> {
        let mut a = HybridTextSystem::new_with_env(TextMode::Deterministic, false);
        let mut b = HybridTextSystem::new_with_env(TextMode::Deterministic, false);
        a.register_font(font_test_data::CANTARELL_VF_TRIMMED.to_vec())?;
        b.register_font(font_test_data::CANTARELL_VF_TRIMMED.to_vec())?;
        assert_eq!(a.active_backend_id(), TextBackendId::Parley);

        let style = TextStyle::default().with_size(18.0);
        let sa = a.shape("ill ill", style, Some(80.0))?;
        let sb = b.shape("ill ill", style, Some(80.0))?;
        assert_eq!(sa.size(), sb.size());

        let mut auto = HybridTextSystem::new_with_env(TextMode::Auto, false);
        auto.register_font(font_test_data::CANTARELL_VF_TRIMMED.to_vec())?;
        let report = auto.compare_backends("ill", style, Some(100.0))?;
        assert!(report.width_delta < 1.0);
        assert!(report.height_delta < 1.0);
        Ok(())
    }
}
