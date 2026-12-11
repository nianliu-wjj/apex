# MirUI 尚未完成的验收

全部共享/桌面/网页能力需建立实际语义清单、对应 Apex 实现与独立测试。当前14组只是完整源码查找入口，不能作为完整功能分母：core storage/reactive/model/i18n/timing；ECS systems/events/entities；UI layout/style/widgets/input/text/navigation/accessibility；render/surfaces/damage/effects/vectors；animation/audio/resources/persistence；app/platform/desktop/web backends；Miril HIR/inference/THIR；Mircc compiler/bindgen/lowering；MRVM validation/execution/budgets/sandbox/hot-swap；Schema API/ABI；preview/Studio；live protocol/mirroring/transports；sprite-stack assets/terrain/raster/viewport/widgets；tests/fixtures/examples/logging/diagnostics。

选定六项契约的 Apex 实现状态与执行证据全部 pending。未核实的 README 技术陈述不自动视为实现要求已拆解或通过；其余模块、宏生成、cfg、错误路径、交互与平台差异仍需逐项源码复核。

Windows 原生真实 UI、GPU/software、完整场景与严格帧率门槛均尚未在本目录采样。macOS/Linux 保持开发支持，实际测试另行执行。四项专属排除以外的能力及性能仍未达标。
