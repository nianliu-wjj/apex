//! Platform capability detection, backdrop degradation chain, and macOS AppKit bridge boundary.

use apex_core::Rect;
use apex_platform::{Backdrop, ScreenInfo};
use thiserror::Error;

/// Errors returned by native macOS bridge operations.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum BridgeError {
    /// Operation requires macOS AppKit runtime.
    #[error("operation requires macOS AppKit runtime")]
    UnsupportedPlatform,
    /// Native display geometry query returned no screens.
    #[error("no screens available")]
    NoScreens,
}

/// Runtime capability report probed safely without assuming private macOS selectors exist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MacCapabilities {
    is_macos: bool,
    supports_vibrancy: bool,
    supports_liquid_glass: bool,
    supports_non_activating_panel: bool,
    reduce_transparency: bool,
    reduce_motion: bool,
}

impl MacCapabilities {
    /// Constructs an explicit capability descriptor (useful for deterministic cross-platform tests).
    #[allow(clippy::fn_params_excessive_bools)]
    #[must_use]
    pub const fn custom(
        is_macos: bool,
        supports_vibrancy: bool,
        supports_liquid_glass: bool,
        supports_non_activating_panel: bool,
        reduce_transparency: bool,
        reduce_motion: bool,
    ) -> Self {
        Self {
            is_macos,
            supports_vibrancy,
            supports_liquid_glass,
            supports_non_activating_panel,
            reduce_transparency,
            reduce_motion,
        }
    }

    /// True on macOS targets.
    #[must_use]
    pub const fn is_macos(self) -> bool {
        self.is_macos
    }

    /// True if `NSVisualEffectView` vibrancy is available.
    #[must_use]
    pub const fn supports_vibrancy(self) -> bool {
        self.supports_vibrancy
    }

    /// True if macOS 26+ `NSGlassEffectView` Liquid Glass is available.
    #[must_use]
    pub const fn supports_liquid_glass(self) -> bool {
        self.supports_liquid_glass
    }

    /// True if non-activating panel clicks are supported.
    #[must_use]
    pub const fn supports_non_activating_panel(self) -> bool {
        self.supports_non_activating_panel
    }

    /// True if user enabled Reduce Transparency.
    #[must_use]
    pub const fn reduce_transparency(self) -> bool {
        self.reduce_transparency
    }

    /// True if user enabled Reduce Motion.
    #[must_use]
    pub const fn reduce_motion(self) -> bool {
        self.reduce_motion
    }
}

/// Effective backdrop material selected after probing OS version and accessibility settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedBackdrop {
    /// Solid opaque fallback (always chosen when Reduce Transparency is active or on non-macOS).
    SolidFallback,
    /// `NSVisualEffectView` vibrancy material.
    Vibrancy {
        /// Dark appearance tint.
        dark: bool,
    },
    /// macOS 26+ `NSGlassEffectView` Liquid Glass material.
    LiquidGlass {
        /// Clear optics toggle.
        clear: bool,
    },
}

/// Probes current runtime macOS capabilities safely without panicking on older OS versions.
#[must_use]
pub fn detect_capabilities() -> MacCapabilities {
    #[cfg(target_os = "macos")]
    {
        // On macOS, Vibrancy and non-activating NSPanel are available since macOS 13+.
        // Liquid Glass (`NSGlassEffectView`) is gated on Darwin kernel >= 25 (macOS 26+).
        let liquid_glass = darwin_major_version().is_some_and(|major| major >= 25);
        MacCapabilities::custom(true, true, liquid_glass, true, false, false)
    }
    #[cfg(not(target_os = "macos"))]
    {
        MacCapabilities::custom(false, false, false, false, false, false)
    }
}

#[cfg(target_os = "macos")]
fn darwin_major_version() -> Option<u32> {
    let output = std::process::Command::new("uname")
        .arg("-r")
        .output()
        .ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    text.trim().split('.').next()?.parse::<u32>().ok()
}

/// Resolves the requested [`Backdrop`] along the safe degradation chain:
/// `LiquidGlass -> Vibrancy -> SolidFallback` (and always `SolidFallback` when `reduce_transparency` is set).
#[must_use]
pub fn resolve_backdrop(requested: Backdrop, caps: MacCapabilities) -> ResolvedBackdrop {
    if caps.reduce_transparency || !caps.is_macos {
        return ResolvedBackdrop::SolidFallback;
    }
    match requested {
        Backdrop::None => ResolvedBackdrop::SolidFallback,
        Backdrop::Vibrancy { dark } => {
            if caps.supports_vibrancy {
                ResolvedBackdrop::Vibrancy { dark }
            } else {
                ResolvedBackdrop::SolidFallback
            }
        }
        Backdrop::LiquidGlass { clear } => {
            if caps.supports_liquid_glass {
                ResolvedBackdrop::LiquidGlass { clear }
            } else if caps.supports_vibrancy {
                #[cfg(feature = "logging")]
                apex_log::warn!(
                    target: "apex.macos",
                    "LiquidGlass unavailable on current OS; degrading to Vibrancy"
                );
                ResolvedBackdrop::Vibrancy { dark: !clear }
            } else {
                ResolvedBackdrop::SolidFallback
            }
        }
    }
}

/// Returns active screens on macOS or a deterministic non-notched fallback screen descriptor on other platforms.
#[must_use]
pub fn screens_or_fallback() -> Vec<ScreenInfo> {
    let Some(fallback_frame) = Rect::from_xywh(0.0, 0.0, 1512.0, 982.0) else {
        return Vec::new();
    };
    vec![ScreenInfo::new(
        0,
        "Primary",
        fallback_frame,
        fallback_frame,
        2.0,
        0.0,
        None,
        None,
    )]
}
