//! 浏览器桥：无 `wasm-bindgen` 依赖的裸 C ABI 导出，供 JS 直接调用。
//!
//! 全部 `extern "C"` 导出均经 `std::panic::catch_unwind` 隔离，禁止 panic 跨越 FFI 边界。

use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use apex::components::{ColorToken, Element, Theme};

use crate::web::host::WebHost;

thread_local! {
    static HOST: RefCell<Option<WebHost>> = const { RefCell::new(None) };
}

fn with_host<T>(f: impl FnOnce(&mut WebHost) -> T) -> Option<T> {
    HOST.with(|host| host.borrow_mut().as_mut().map(f))
}

/// 创建内置演示视图（计数按钮 + 明暗切换），返回是否成功。
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn apex_web_create_demo(width: u32, height: u32, scale: f32) -> bool {
    catch_unwind(AssertUnwindSafe(|| {
        let counter = Rc::new(Cell::new(0_u32));
        let dark = Rc::new(Cell::new(false));
        let view_counter = Rc::clone(&counter);
        let view_dark = Rc::clone(&dark);
        let build = move || {
            let theme = if view_dark.get() {
                Theme::DARK
            } else {
                Theme::LIGHT
            };
            let increment = Rc::clone(&view_counter);
            let toggle = Rc::clone(&view_dark);
            Element::column([
                Element::text(format!("Clicks: {}", view_counter.get()))
                    .font_size(24.0)
                    .foreground_token(ColorToken::Text),
                Element::button("Increment", move || {
                    increment.set(increment.get() + 1);
                })
                .key("increment")
                .padding(12.0)
                .radius(8.0),
                Element::button("Toggle theme", move || {
                    toggle.set(!toggle.get());
                })
                .key("toggle-theme")
                .padding(12.0)
                .radius(8.0),
            ])
            .classes("w-full h-full p-6 gap-4")
            .theme(theme)
            .background_token(ColorToken::Canvas)
        };
        match WebHost::new(width, height, scale, build) {
            Ok(host) => {
                HOST.with(|slot| *slot.borrow_mut() = Some(host));
                true
            }
            Err(_) => false,
        }
    }))
    .unwrap_or(false)
}

/// 渲染脏帧；成功后可读取 [`apex_web_frame_ptr`]/[`apex_web_frame_len`]。
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn apex_web_render() -> bool {
    catch_unwind(AssertUnwindSafe(|| {
        with_host(|host| host.render().is_ok()).unwrap_or(false)
    }))
    .unwrap_or(false)
}

/// 当前帧 RGBA 起址（仅在 wasm 线性内存内有效，下一次渲染可能移动）。
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn apex_web_frame_ptr() -> *const u8 {
    catch_unwind(AssertUnwindSafe(|| {
        with_host(|host| {
            host.render()
                .map_or(std::ptr::null(), |frame| frame.as_ptr())
        })
        .unwrap_or(std::ptr::null())
    }))
    .unwrap_or(std::ptr::null())
}

/// 当前帧字节长度。
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn apex_web_frame_len() -> usize {
    catch_unwind(AssertUnwindSafe(|| {
        with_host(|host| host.render().map_or(0, |frame| frame.len())).unwrap_or(0)
    }))
    .unwrap_or(0)
}

/// 指针事件：0 移动、1 按下、2 抬起、3 离开。
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn apex_web_pointer(kind: u32, x: f32, y: f32) -> bool {
    catch_unwind(AssertUnwindSafe(|| {
        with_host(|host| {
            match kind {
                0 => host.pointer_move(x, y),
                1 => host.pointer_down(x, y),
                2 => host.pointer_up(x, y),
                3 => host.pointer_leave(),
                _ => return false,
            }
            .is_ok()
        })
        .unwrap_or(false)
    }))
    .unwrap_or(false)
}

/// 在逻辑坐标处滚动。
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn apex_web_scroll(x: f32, y: f32, dy: f32) -> bool {
    catch_unwind(AssertUnwindSafe(|| {
        with_host(|host| host.scroll(x, y, dy).is_ok()).unwrap_or(false)
    }))
    .unwrap_or(false)
}

/// 推进动画逻辑时钟（毫秒）。
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn apex_web_tick(delta_millis: f64) -> bool {
    catch_unwind(AssertUnwindSafe(|| {
        with_host(|host| {
            host.tick(delta_millis);
            true
        })
        .unwrap_or(false)
    }))
    .unwrap_or(false)
}

/// 调整画布物理尺寸。
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn apex_web_resize(width: u32, height: u32) -> bool {
    catch_unwind(AssertUnwindSafe(|| {
        with_host(|host| {
            host.resize(width, height);
            true
        })
        .unwrap_or(false)
    }))
    .unwrap_or(false)
}

/// 从线性内存复制字体数据并注册。
///
/// # Safety
/// 调用方须保证：
/// 1. 若 `ptr` 非空且 `len > 0`，`ptr` 指向 wasm 线性内存中长度至少为 `len` 字节的已初始化只读缓冲区；
/// 2. 本函数在返回前完成深拷贝，不保留 `ptr` 借用，也不接管其释放所有权。
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn apex_web_register_font(ptr: *const u8, len: usize) -> bool {
    catch_unwind(AssertUnwindSafe(|| {
        if ptr.is_null() || len == 0 {
            return false;
        }
        // SAFETY: 调用方已按 `# Safety` 契约保证 `[ptr, ptr + len)` 为有效可读字节切片。
        #[allow(unsafe_code)]
        let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
        with_host(|host| host.register_font(bytes.to_vec()).is_ok()).unwrap_or(false)
    }))
    .unwrap_or(false)
}

/// 释放宿主。
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn apex_web_destroy() {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        HOST.with(|slot| *slot.borrow_mut() = None);
    }));
}
