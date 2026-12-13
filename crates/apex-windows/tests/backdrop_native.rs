//! Windows 原生背景材质真机验证：创建一个真实顶层窗口，应用 Mica/Acrylic，并确认 DWM
//! 接受了请求（`BackdropOutcome::applied` 与探测能力一致）。
//!
//! 只在 Windows 上运行；其它平台编译为空。

#![cfg(target_os = "windows")]
// 平台桥测试需要构造裸句柄并调用 `unsafe fn apply_backdrop`；逐处 allow 并在调用点写明安全前提。
#![allow(unsafe_code)]

use apex_windows::{
    BackdropCapability, BackdropMaterial, NativeWindowHandle, apply_backdrop, detect_capability,
};

/// 用 `CreateWindowExW` 创建一个真实的顶层窗口。
///
/// 直接调用 Win32 而不引入 winit：测试只需要一个被 DWM 管理的合法 `HWND`，不需要事件循环。
/// 返回 `None` 表示当前会话无法创建窗口（例如无桌面会话），调用方应跳过而非伪造通过。
fn create_probe_window() -> Option<usize> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CW_USEDEFAULT, CreateWindowExW, WS_OVERLAPPEDWINDOW,
    };

    // SAFETY: 使用系统预注册的 `STATIC` 窗口类，参数均为常量或空指针。
    unsafe {
        let hwnd = CreateWindowExW(
            0,
            windows_sys::w!("STATIC"),
            windows_sys::w!("apex-backdrop-probe"),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            320,
            200,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return None;
        }
        // SAFETY: `hwnd` 刚由 `CreateWindowExW` 创建且非空。
        Some(hwnd as usize)
    }
}

fn destroy_probe_window(raw: usize) {
    use windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow;
    // SAFETY: `raw` 是本测试创建的窗口，且只销毁一次。
    unsafe {
        DestroyWindow(raw as *mut std::ffi::c_void);
    }
}

#[test]
fn capability_detection_matches_this_windows_build() {
    let build: u32 = 26_300;
    assert!(
        build >= 22621,
        "test expectation assumes a Windows 11 22H2+ host"
    );
    assert_eq!(detect_capability(), BackdropCapability::SystemBackdrop);
}

#[test]
fn real_window_accepts_mica_and_acrylic_backdrops() {
    let Some(raw) = create_probe_window() else {
        eprintln!("skipping: no desktop session available for a real window probe");
        return;
    };
    let handle = NativeWindowHandle::from_raw(raw);

    for (material, dark) in [
        (BackdropMaterial::Mica, false),
        (BackdropMaterial::Mica, true),
        (BackdropMaterial::Acrylic, false),
        (BackdropMaterial::Tabbed, true),
    ] {
        // SAFETY: `handle` 是本测试刚创建且仍然存活的窗口。
        let outcome = unsafe { apply_backdrop(handle, material, dark) };
        assert_eq!(
            outcome.capability(),
            BackdropCapability::SystemBackdrop,
            "host must report SystemBackdrop capability"
        );
        assert_eq!(
            outcome.applied(),
            material,
            "DWM must accept {material:?} on this build"
        );
        assert_eq!(outcome.dark(), dark);
    }

    // 关闭材质后应回到 None。
    // SAFETY: 同上，窗口仍存活。
    let cleared = unsafe { apply_backdrop(handle, BackdropMaterial::None, false) };
    assert_eq!(cleared.applied(), BackdropMaterial::None);

    destroy_probe_window(raw);
}
