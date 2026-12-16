# 无障碍验收规范（A11Y_ACCEPTANCE）

> 更新日期：2026-12-16 · 对应路线图 §8.7

## 1. 自动化门禁要求

- 所有交互组件必须声明准确的 `Role` 与非空可访问名称（`accessibility_label`），在 `Ui::sync` 时通过 AccessKit 投影到平台无障碍树。
- 全部主题预设（`Light` / `Dark` / `ElementPlusLight` / `NaiveUiLight` / `Contrast`）的核心前景色/背景色对需满足 WCAG 2.1 AA（≥ 4.5:1）对比度，焦点环 ≥ 3:1。
- 键盘完整可达：Tab / Shift+Tab 顺序稳定、浮层打开时焦点陷阱生效、Esc 关闭后恢复原焦点、Enter/Space/方向键完成控件操作。

## 2. 三平台真机读屏走查清单

| 场景 | Windows Narrator / NVDA | macOS VoiceOver | Linux Orca (AT-SPI) |
|---|---|---|---|
| 按钮与表单（含错误提示） | 待真机录屏归档 | 待真机录屏归档 | 待真机录屏归档 |
| DataGrid 排序/筛选/编辑 | 待真机录屏归档 | 待真机录屏归档 | 待真机录屏归档 |
| Dialog / Drawer 焦点陷阱与恢复 | 待真机录屏归档 | 待真机录屏归档 | 待真机录屏归档 |
| 虚拟列表 / 树键盘导航 | 待真机录屏归档 | 待真机录屏归档 | 待真机录屏归档 |
