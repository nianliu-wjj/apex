# 三平台桌面能力对齐矩阵（PLATFORM_PARITY）

> 更新日期：2026-12-16 · 对应路线图 §12.3

| 能力域 | Windows（Tier 1） | macOS（Tier 1） | Linux（Tier 1） |
|---|---|---|---|
| **GPU 渲染** | wgpu DX12（+ 软件回退） | wgpu Metal（+ 软件回退） | wgpu Vulkan（Wayland/X11 + 软件回退） |
| **软件渲染** | `apex-software` + `softbuffer` 确定性 CPU 光栅 | 同左 | 同左 |
| **文本引擎** | Parley + Fontique + Swash（`TextBackend` 可插拔） | 同左 | 同左 |
| **DPI / 多屏** | `PerMonitorV2` manifest + `ScaleFactorChanged` | Retina 1x/2x/3x + `apex-macos` 屏幕/安全区桥 | Wayland 分数缩放 / X11 DPI |
| **无障碍** | AccessKit Windows UIA | AccessKit NSAccessibility | AccessKit AT-SPI |
| **窗口生命周期** | `DesktopApp` + `Dispatcher::request_reopen` + 关闭拦截 | 同左（`ApplicationHandler::reopen` 死方法已移除） | 同左 |
| **打包产物** | `.exe` + `installer.nsi` + `PerMonitorV2` `app.manifest` | `.app` + 完整 `Info.plist` + `codesign`/`notarytool`/`stapler` | `.AppDir` + `.desktop` + `DEBIAN/control` + RPM/PKGBUILD |
