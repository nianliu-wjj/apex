# 2026-12-11 用户确认的完整验收范围

本文件记录新增 MirUI 后的用户确认，不覆盖或重写此前九框架的版本、源码与实测快照。

- 十个框架全部完整覆盖：GPUI、CPUI、Floem、Fluent-Qt、NSH、MyGo、Viva、egui、Jalium.UI、MirUI。继续以截至 2026-12-11 的各项目最新稳定版为基线；“至少五个”不缩减用户已明确确认的十框架目标。
- MirUI 沿用旧台账四项排除：裸机 MCU、NuttX、ESP32、MIRX 格式。其余功能完整覆盖。专属平台或格式排除不自动排除通用渲染、布局、输入、资产、内存内 UI 或共用运行时能力；具体映射必须基于完整冻结源码。
- 组件及生态完整覆盖：Element Plus、Naive UI、shadcn/ui、Pinia、mitt、Vue Router、Less、Anime.js、Galaxy。Galaxy 使用用户已批准的公开快照 `adbd2adde0a299a3956ea288fb444ec01891ca41`，其余继续最新稳定版。
- 本轮原生实测只在 Windows 执行，开发持续支持 macOS/Linux。之后逐系统补原生验收，不能把未实测解释为已通过。
- 帧率门禁维持严格口径：连续两个提交间隔都超过 `1000 / 目标 Hz` 即失败。原生提交与物理显示分别记录，120/144/165/180 Hz 的完整场景要求继续生效。
- 用户确认当前暂时没有 ≥180 Hz 显示器；先继续功能和原生提交测试，180 Hz 物理显示保留未通过，不放宽门禁。
- 用户授权按任务或阶段用中文提交信息分批提交；现有用户文件变更保留，证据只冻结可复核的实际结果。

停止前的复检问题仍使用用户原句：“当前项目的代码是否已经完成至少覆盖5个UI框架：gpui、cpui、floem、fluent-qt、nsh、mygo、viva、egui、jalium.ui、mirui等项目的全部功能，覆盖全部ui组件：element-plus/naive-ui、ui、pinia、mitt、router、less、anime、galaxy等项目的全部功能，并且性能和帧率已经达标”。验收答案按上述十框架完整范围判断；未完成时列出缺口并继续执行。只有连续三次完整复检均达标才完成，当前为 0/3。
