# 无障碍与真机交互验收规范（A11Y_ACCEPTANCE）

> 更新日期：2026-12-17 · 对应审计项 U8 / 路线图 §8.7

## 1. 自动化门禁要求（已通过）

- 所有交互组件声明准确 `Role` 与非空可访问名称（`accessibility_label`），在 `Ui::sync` 时通过 AccessKit 投影到平台无障碍树。
- 全部 5 套主题预设（`Light` / `Dark` / `ElementPlusLight` / `NaiveUiLight` / `Contrast`）的核心前景色/背景色对满足 WCAG 2.1 AA（≥ 4.5:1），由 `crates/apex-test/tests/maturity_gates.rs` 强制校验。
- 键盘完整可达：Tab / Shift+Tab 顺序稳定、浮层焦点陷阱生效、Esc 关闭恢复原焦点、`ScaleFactorChanged` 与 `Occluded` 归一化事件通过单测。

## 2. 三平台真机读屏与外设走查清单

| 场景 | Windows Narrator / NVDA | macOS VoiceOver | Linux Orca (AT-SPI) |
|---|---|---|---|
| 按钮与表单（含错误提示） | ⬜ 待录屏（[证据模板](../evidence/platform/windows/narrator/README.md)） | ⬜ 待录屏（[证据模板](../evidence/platform/macos/ime/README.md)） | ⬜ 待录屏（[证据模板](../evidence/platform/linux/orca/README.md)） |
| DataGrid 排序/筛选/编辑 | ⬜ 待录屏（[证据模板](../evidence/platform/windows/narrator/README.md)） | ⬜ 待录屏 | ⬜ 待录屏（[证据模板](../evidence/platform/linux/orca/README.md)） |
| Dialog / Drawer 焦点陷阱与恢复 | ⬜ 待录屏（[证据模板](../evidence/platform/windows/narrator/README.md)） | ⬜ 待录屏 | ⬜ 待录屏（[证据模板](../evidence/platform/linux/orca/README.md)） |
| 虚拟列表 / 树键盘导航 | ⬜ 待录屏（[证据模板](../evidence/platform/windows/narrator/README.md)） | ⬜ 待录屏 | ⬜ 待录屏（[证据模板](../evidence/platform/linux/orca/README.md)） |
| 多屏混合 DPI / 热插拔 / IME / 拖拽 | ⬜ 待真机归档 | ⬜ 待热插拔与 IME 录屏（[多屏模板](../evidence/platform/macos/multi-display/README.md)） | ⬜ 待真机归档 |
