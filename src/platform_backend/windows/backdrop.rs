//! Fluent-Qt / Windows 11 对标：DWM Mica / Acrylic 原生背景材质。
//!
//! Windows 11 的系统级半透明背景由 DWM 提供，共有三条独立 API：
//!
//! - `DwmSetWindowAttribute(DWMWA_SYSTEMBACKDROP_TYPE)`：Win11 22H2+ 的 **SystemBackdrop**，
//!   取值 `DWMSBT_MAINWINDOW`（Mica）、`DWMSBT_TRANSIENTWINDOW`（Acrylic）、
//!   `DWMSBT_TABBEDWINDOW`（Tabbed Mica）、`DWMSBT_NONE`；
//! - `DwmSetWindowAttribute(DWMWA_USE_IMMERSIVE_DARK_MODE)`：深色标题栏与材质着色；
//! - `SetWindowCompositionAttribute(ACCENT_ENABLE_ACRYLICBLURBEHIND)`：Win10 1903+ 的
//!   旧版 Acrylic，需要同时给出 ABGR 着色。
//!
//! 三者可用性不同，因此**必须按能力探测后再应用**，不能假定调用一定成功。本模块返回
//! 实际生效的能力等级，让调用方据此选择降级路径（例如完全透明或纯色填充）。

/// 实际可用的窗口背景能力。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BackdropCapability {
    /// 无原生材质支持，调用方应回退到不透明绘制。
    Unsupported,
    /// 仅支持旧版 `ACCENT_ENABLE_ACRYLICBLURBEHIND`（Win10 1903+）。
    LegacyAcrylic,
    /// 支持 Win11 22H2+ 的 SystemBackdrop（Mica / Acrylic / Tabbed）。
    SystemBackdrop,
}

/// 请求的材质类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackdropMaterial {
    /// Mica：以桌面壁纸色调着色的半透明材质，适合主窗口。
    Mica,
    /// Acrylic：带噪点的模糊材质，适合临时窗口。
    Acrylic,
    /// Tabbed Mica：带标题栏色调的 Mica 变体。
    Tabbed,
    /// 取消材质。
    None,
}

impl BackdropMaterial {
    /// 对应的 `DWM_SYSTEMBACKDROP_TYPE` 取值。
    #[cfg(any(target_os = "windows", test))]
    const fn dwm_type(self) -> i32 {
        match self {
            Self::Mica => 2,    // DWMSBT_MAINWINDOW
            Self::Acrylic => 3, // DWMSBT_TRANSIENTWINDOW
            Self::Tabbed => 4,  // DWMSBT_TABBEDWINDOW
            Self::None => 1,    // DWMSBT_NONE
        }
    }
}

/// 一次材质应用的结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackdropOutcome {
    capability: BackdropCapability,
    applied: BackdropMaterial,
    dark: bool,
}

impl BackdropOutcome {
    /// 本机支持的最高能力等级。
    #[must_use]
    pub const fn capability(self) -> BackdropCapability {
        self.capability
    }

    /// 实际应用的材质。可能低于请求值（降级）或为 [`BackdropMaterial::None`]（不支持）。
    #[must_use]
    pub const fn applied(self) -> BackdropMaterial {
        self.applied
    }

    /// 是否已应用深色着色。
    #[must_use]
    pub const fn dark(self) -> bool {
        self.dark
    }
}

/// 播放 Windows 系统提示音（调用 `user32!MessageBeep`，安全封装，非 Windows 返回 `false`）。
///
/// `mb_type` 常用值：`0x0000_0000` (Default)、`0x0000_0010` (Error)、`0x0000_0030` (Warning)、`0x0000_0040` (Info)。
#[must_use]
pub fn play_system_beep(mb_type: u32) -> bool {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "user32")]
        #[allow(unsafe_code)]
        unsafe extern "system" {
            fn MessageBeep(utype: u32) -> i32;
        }
        // SAFETY: `MessageBeep` 接受任意 `u32` 枚举值，无指针解引用且线程安全。
        #[allow(unsafe_code)]
        unsafe {
            MessageBeep(mb_type) != 0
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = mb_type;
        false
    }
}

/// 探测当前系统的材质能力。
///
/// 以 `DwmSetWindowAttribute` 是否接受 `DWMWA_SYSTEMBACKDROP_TYPE`（属性 38）为准：
/// 调用返回 `S_OK` 视为支持 SystemBackdrop，否则退回旧版 Acrylic 探测。旧版探测本身依赖
/// 实际窗口句柄，因此这里只依据 Windows 版本号做保守判断。
#[must_use]
pub fn detect_capability() -> BackdropCapability {
    imp::detect_capability()
}

/// 原生窗口句柄。Windows 上是 `HWND` 的数值；其它平台保留为不透明指针。
///
/// 独立于 `apex-platform` 的 `Window` 类型，避免平台桥 crate 反向依赖上层。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeWindowHandle(usize);

impl NativeWindowHandle {
    /// 由裸句柄数值构造。
    #[must_use]
    pub const fn from_raw(raw: usize) -> Self {
        Self(raw)
    }

    /// 原始句柄数值。
    #[must_use]
    pub const fn raw(self) -> usize {
        self.0
    }
}

/// 给窗口应用原生背景材质。
///
/// `window` 必须是一个真实的可视窗口句柄（`HWND`）。返回值描述实际生效的等级，调用方
/// 应据此决定是否还需要额外的透明/不透明处理。
///
/// # Safety
/// 调用方必须保证 `window` 是一个有效且由本进程持有的 Win32 `HWND`，并在调用期间保持
/// 存活。句柄是裸数值，因此本函数以 `unsafe` 暴露。
#[allow(unsafe_code)]
pub unsafe fn apply_backdrop(
    window: NativeWindowHandle,
    material: BackdropMaterial,
    dark: bool,
) -> BackdropOutcome {
    // SAFETY: 由调用方保证句柄有效性。
    unsafe { imp::apply(window, material, dark) }
}

#[cfg(target_os = "windows")]
mod imp {
    use std::ffi::c_void;
    use std::mem::size_of;

    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};

    use super::{BackdropCapability, BackdropMaterial, BackdropOutcome, NativeWindowHandle};

    /// `DWMWA_USE_IMMERSIVE_DARK_MODE`（Win10 2004+ 为 20，更早为 19）。
    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    /// `DWMWA_SYSTEMBACKDROP_TYPE`（Win11 22H2+）。
    const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
    /// `WCA_ACCENT_POLICY`。
    const WCA_ACCENT_POLICY: i32 = 19;
    /// `ACCENT_ENABLE_ACRYLICBLURBEHIND`。
    const ACCENT_ENABLE_ACRYLICBLURBEHIND: i32 = 4;

    #[repr(C)]
    struct AccentPolicy {
        accent_state: i32,
        accent_flags: i32,
        gradient_color: u32,
        animation_id: i32,
    }

    fn hwnd(window: NativeWindowHandle) -> *mut c_void {
        window.raw() as *mut c_void
    }

    pub(super) fn detect_capability() -> BackdropCapability {
        // 只依据构建号判断：Windows 11 build 22621（22H2）起支持 SystemBackdrop。
        let build = windows_build();
        if build >= 22621 {
            BackdropCapability::SystemBackdrop
        } else if build >= 18362 {
            // Win10 1903 起支持 ACCENT_ENABLE_ACRYLICBLURBEHIND。
            BackdropCapability::LegacyAcrylic
        } else {
            BackdropCapability::Unsupported
        }
    }

    fn windows_build() -> u32 {
        // 通过 RtlGetVersion 获取真实构建号，避免 GetVersionEx 的兼容性谎言。
        #[repr(C)]
        struct OsVersionInfo {
            size: u32,
            major: u32,
            minor: u32,
            build: u32,
            platform: u32,
            service_pack: [u16; 128],
        }
        let mut info = OsVersionInfo {
            size: size_of::<OsVersionInfo>() as u32,
            major: 0,
            minor: 0,
            build: 0,
            platform: 0,
            service_pack: [0; 128],
        };
        #[link(name = "ntdll")]
        #[allow(unsafe_code)]
        unsafe extern "system" {
            fn RtlGetVersion(info: *mut OsVersionInfo) -> i32;
        }
        // SAFETY: `info` 是栈上正确初始化的结构，`size` 已设为实际大小。
        #[allow(unsafe_code)]
        let status = unsafe { RtlGetVersion(&mut info) };
        if status < 0 { 0 } else { info.build }
    }

    /// # Safety
    /// `window` 必须是有效的本进程 HWND。
    #[allow(unsafe_code)]
    pub(super) unsafe fn apply(
        window: NativeWindowHandle,
        material: BackdropMaterial,
        dark: bool,
    ) -> BackdropOutcome {
        let handle = hwnd(window);
        let capability = detect_capability();
        // 深色模式与材质类型是相互独立的属性，先设置着色。
        let dark_flag: i32 = i32::from(dark);
        // SAFETY: 调用方契约保证 `handle` 为本进程存活的有效 `HWND`，`dark_flag` 位于当前栈帧且长度匹配 `i32`。
        #[allow(unsafe_code)]
        unsafe {
            let _ = DwmSetWindowAttribute(
                handle,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                ptr_i32(&dark_flag),
                size_of::<i32>() as u32,
            );
        }
        match capability {
            BackdropCapability::SystemBackdrop => {
                // 扩展 DWM 玻璃帧到整个客户区（MARGINS = -1），让 Mica/Acrylic 透出窗口背景。
                #[repr(C)]
                struct DwmMargins {
                    cx_left: i32,
                    cx_right: i32,
                    cy_top: i32,
                    cy_bottom: i32,
                }
                #[link(name = "dwmapi")]
                #[allow(unsafe_code)]
                unsafe extern "system" {
                    fn DwmExtendFrameIntoClientArea(
                        hwnd: *mut c_void,
                        margins: *const DwmMargins,
                    ) -> i32;
                }
                if material != BackdropMaterial::None {
                    let margins = DwmMargins {
                        cx_left: -1,
                        cx_right: -1,
                        cy_top: -1,
                        cy_bottom: -1,
                    };
                    // SAFETY: `handle` 为有效 HWND，`margins` 为栈上有效 C 布局结构。
                    #[allow(unsafe_code)]
                    unsafe {
                        let _ = DwmExtendFrameIntoClientArea(handle, &margins);
                    }
                }
                let value = material.dwm_type();
                // SAFETY: 句柄有效，属性与数据大小匹配 `DWMWA_SYSTEMBACKDROP_TYPE`。
                #[allow(unsafe_code)]
                let result = unsafe {
                    DwmSetWindowAttribute(
                        handle,
                        DWMWA_SYSTEMBACKDROP_TYPE,
                        ptr_i32(&value),
                        size_of::<i32>() as u32,
                    )
                };
                if result >= 0 {
                    return BackdropOutcome {
                        capability,
                        applied: material,
                        dark,
                    };
                }
                // 属性被拒绝：退回旧版 Acrylic。
                apply_legacy_acrylic(handle, material != BackdropMaterial::None)
            }
            BackdropCapability::LegacyAcrylic => {
                apply_legacy_acrylic(handle, material != BackdropMaterial::None)
            }
            BackdropCapability::Unsupported => BackdropOutcome {
                capability,
                applied: BackdropMaterial::None,
                dark,
            },
        }
    }

    #[allow(unsafe_code)]
    /// `SetWindowCompositionAttribute` 未在 windows-sys 中公开导出，必须用
    /// `GetProcAddress` 从 `user32.dll` 动态解析。
    type SetCompositionAttr =
        unsafe extern "system" fn(*mut c_void, *mut WindowCompositionAttribData) -> i32;

    #[repr(C)]
    struct WindowCompositionAttribData {
        attrib: i32,
        pv_data: *mut c_void,
        cb_data: u32,
    }

    fn resolve_set_composition_attr() -> Option<SetCompositionAttr> {
        // SAFETY: `user32.dll` 由系统加载，`GetModuleHandleW` 只读查询句柄；
        // `GetProcAddress` 返回的函数指针仅在确认非空后转换。
        #[allow(unsafe_code)]
        unsafe {
            let module = GetModuleHandleW(wide("user32.dll").as_ptr());
            if module.is_null() {
                return None;
            }
            let address = GetProcAddress(module, c"SetWindowCompositionAttribute".as_ptr().cast());
            address.map(|function| std::mem::transmute::<_, SetCompositionAttr>(function))
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn apply_legacy_acrylic(handle: *mut c_void, enable: bool) -> BackdropOutcome {
        let Some(set_attribute) = resolve_set_composition_attr() else {
            return BackdropOutcome {
                capability: BackdropCapability::Unsupported,
                applied: BackdropMaterial::None,
                dark: false,
            };
        };
        let mut policy = AccentPolicy {
            accent_state: if enable {
                ACCENT_ENABLE_ACRYLICBLURBEHIND
            } else {
                0
            },
            accent_flags: 2,
            // 极淡的白色着色；真实色调由窗口内容决定。
            gradient_color: 0x40FF_FFFF,
            animation_id: 0,
        };
        let mut data = WindowCompositionAttribData {
            attrib: WCA_ACCENT_POLICY,
            pv_data: (&mut policy as *mut AccentPolicy).cast(),
            cb_data: size_of::<AccentPolicy>() as u32,
        };
        // SAFETY: 函数指针来自 `user32.dll` 的真实导出；`data.pv_data` 指向栈上 `policy`，
        // 在本调用期间有效。
        #[allow(unsafe_code)]
        let applied = unsafe { set_attribute(handle, &mut data) } != 0;
        BackdropOutcome {
            capability: if applied {
                BackdropCapability::LegacyAcrylic
            } else {
                BackdropCapability::Unsupported
            },
            applied: if applied {
                BackdropMaterial::Acrylic
            } else {
                BackdropMaterial::None
            },
            dark: false,
        }
    }

    fn ptr_i32(value: &i32) -> *const c_void {
        (value as *const i32).cast()
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {

    use super::{BackdropCapability, BackdropMaterial, BackdropOutcome, NativeWindowHandle};

    pub(super) fn detect_capability() -> BackdropCapability {
        BackdropCapability::Unsupported
    }

    /// # Safety
    /// 非 Windows 平台不读取句柄，始终返回不支持。
    #[allow(unsafe_code)]
    pub(super) unsafe fn apply(
        _window: NativeWindowHandle,
        _material: BackdropMaterial,
        dark: bool,
    ) -> BackdropOutcome {
        BackdropOutcome {
            capability: BackdropCapability::Unsupported,
            applied: BackdropMaterial::None,
            dark,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn material_maps_to_dwm_system_backdrop_types() {
        assert_eq!(BackdropMaterial::Mica.dwm_type(), 2);
        assert_eq!(BackdropMaterial::Acrylic.dwm_type(), 3);
        assert_eq!(BackdropMaterial::Tabbed.dwm_type(), 4);
        assert_eq!(BackdropMaterial::None.dwm_type(), 1);
    }

    #[test]
    fn capability_detection_is_total_and_ordered() {
        let capability = detect_capability();
        // 所有平台都必须返回确定结果，不 panic。
        assert!(matches!(
            capability,
            BackdropCapability::Unsupported
                | BackdropCapability::LegacyAcrylic
                | BackdropCapability::SystemBackdrop
        ));
        // 序关系反映能力强弱。
        assert!(BackdropCapability::SystemBackdrop > BackdropCapability::LegacyAcrylic);
        assert!(BackdropCapability::LegacyAcrylic > BackdropCapability::Unsupported);
    }

    #[test]
    fn outcome_exposes_what_was_actually_applied() {
        let outcome = BackdropOutcome {
            capability: BackdropCapability::SystemBackdrop,
            applied: BackdropMaterial::Mica,
            dark: true,
        };
        assert_eq!(outcome.capability(), BackdropCapability::SystemBackdrop);
        assert_eq!(outcome.applied(), BackdropMaterial::Mica);
        assert!(outcome.dark());
    }
}
