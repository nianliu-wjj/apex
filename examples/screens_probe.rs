//! macOS 屏幕、安全区与能力探测主线程探针示例（非 macOS 同样输出确定性降级结果）。

extern crate apex as apex_desktop;
use std::io::{self, Write};

fn main() -> io::Result<()> {
    let caps = apex_desktop::macos::detect_capabilities();
    let screens = apex_desktop::macos::screens_or_fallback();
    let frontmost = apex_desktop::macos::is_frontmost_application();
    let mut out = io::stdout().lock();
    writeln!(
        out,
        "apex-macos probe: is_macos={} vibrancy={} liquid_glass={} reduce_transparency={} reduce_motion={} frontmost={} screens={}",
        caps.is_macos(),
        caps.supports_vibrancy(),
        caps.supports_liquid_glass(),
        caps.reduce_transparency(),
        caps.reduce_motion(),
        frontmost,
        screens.len()
    )?;
    for screen in &screens {
        writeln!(
            out,
            "  screen[{}] name={:?} frame={:?} work_area={:?} scale={} safe_top={}",
            screen.id(),
            screen.name(),
            screen.frame().edges(),
            screen.work_area().edges(),
            screen.scale(),
            screen.safe_area_top()
        )?;
    }
    Ok(())
}
