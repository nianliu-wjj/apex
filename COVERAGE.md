# 模块覆盖率报告

本报告基于 Windows x86_64、Rust 1.96.1 和 cargo-llvm-cov 0.9.3。本轮按 23 个 crate 及根工作台补充测试；相对 `cc1ec79`，提交差异新增或纳入了 327 个测试函数，包含整理的存量用例。

## 实际验证结果

默认 feature 和全部 feature 的覆盖率测试均通过：每轮 565 个测试、0 失败、0 跳过，覆盖 235 个测试目标（含无用例的示例编译目标，夹具子进程不重复计数）。普通全部 feature 工作区测试也是 565 个通过；文档测试另有 20 个通过。`cargo fmt --all --check`、默认/全部 feature 的严格 Clippy，以及全工作区 rustdoc 均通过。

5 项真实 GPU 用例和 1 项 Windows 隐藏原生窗口用例实际执行通过。GPU Surface 夹具使用始终隐藏的 DX12 窗口，有 30 秒子进程超时；离屏用例另检查像素结果与批处理。设备丢失用例注入状态，验证停止提交；没有将其表述为真实驱动失效。

## 覆盖率统计口径

先清理旧覆盖率产物，再执行默认与全部 feature 测试并合并本轮数据。以下数值来自成功生成的 `target/coverage.json`，采用工具默认的业务源码统计范围：排除测试代码、示例和外部依赖；没有另行排除未覆盖的业务模块。未在 Windows 上编译的平台分支不进入这个分母。

行、函数和 LLVM 区域覆盖率是执行记录，不能证明所有输入组合及所有业务分支正确。本工具链没有开启分支或 MC/DC 覆盖统计；JSON 中分支计数为 0，不代表分支覆盖率为 100%。

| 指标 | 已覆盖 / 总数 | 覆盖率 |
| --- | ---: | ---: |
| 行 | 26517 / 28072 | 94.46% |
| 函数 | 3288 / 3438 | 95.64% |
| LLVM 区域 | 40705 / 43544 | 93.48% |

采集日期：2026-12-06；业务及测试代码版本：`195d8fe`；报告包含 170 个业务源码文件。

## 按包汇总

| 包 | 已覆盖行 / 总行 | 行覆盖率 | 未覆盖行 |
| --- | ---: | ---: | ---: |
| `apex-app` | 2003 / 2061 | 97.19% | 58 |
| `apex-assets` | 228 / 238 | 95.80% | 10 |
| `apex-canvas` | 722 / 723 | 99.86% | 1 |
| `apex-cli` | 1063 / 1094 | 97.17% | 31 |
| `apex-components` | 6838 / 6984 | 97.91% | 146 |
| `apex-core` | 67 / 67 | 100.00% | 0 |
| `apex-editor` | 885 / 896 | 98.77% | 11 |
| `apex-inspector` | 543 / 551 | 98.55% | 8 |
| `apex-layout` | 146 / 148 | 98.65% | 2 |
| `apex-log` | 990 / 1030 | 96.12% | 40 |
| `apex-macos` | 425 / 426 | 99.77% | 1 |
| `apex-macros` | 1086 / 1125 | 96.53% | 39 |
| `apex-markdown` | 821 / 828 | 99.15% | 7 |
| `apex-platform` | 846 / 1225 | 69.06% | 379 |
| `apex-reactive` | 314 / 321 | 97.82% | 7 |
| `apex-render` | 1430 / 1482 | 96.49% | 52 |
| `apex-runtime` | 2729 / 3247 | 84.05% | 518 |
| `apex-scene` | 765 / 775 | 98.71% | 10 |
| `apex-software` | 407 / 417 | 97.60% | 10 |
| `apex-terminal` | 851 / 867 | 98.15% | 16 |
| `apex-test` | 361 / 364 | 99.18% | 3 |
| `apex-text` | 439 / 448 | 97.99% | 9 |
| `apex-virtual` | 224 / 226 | 99.12% | 2 |
| `apex-workbench` | 2334 / 2529 | 92.29% | 195 |

## 按源码模块明细

| 源码文件 | 已覆盖行 / 总行 | 行覆盖率 | 未覆盖行 |
| --- | ---: | ---: | ---: |
| [crates/apex-app/src/bus.rs](crates/apex-app/src/bus.rs) | 56 / 56 | 100.00% | 0 |
| [crates/apex-app/src/commands.rs](crates/apex-app/src/commands.rs) | 118 / 125 | 94.40% | 7 |
| [crates/apex-app/src/host_driver.rs](crates/apex-app/src/host_driver.rs) | 77 / 77 | 100.00% | 0 |
| [crates/apex-app/src/i18n.rs](crates/apex-app/src/i18n.rs) | 209 / 210 | 99.52% | 1 |
| [crates/apex-app/src/instance.rs](crates/apex-app/src/instance.rs) | 157 / 169 | 92.90% | 12 |
| [crates/apex-app/src/ipc.rs](crates/apex-app/src/ipc.rs) | 101 / 106 | 95.28% | 5 |
| [crates/apex-app/src/mobile_web.rs](crates/apex-app/src/mobile_web.rs) | 199 / 200 | 99.50% | 1 |
| [crates/apex-app/src/navigator.rs](crates/apex-app/src/navigator.rs) | 166 / 172 | 96.51% | 6 |
| [crates/apex-app/src/persist.rs](crates/apex-app/src/persist.rs) | 266 / 278 | 95.68% | 12 |
| [crates/apex-app/src/plugin.rs](crates/apex-app/src/plugin.rs) | 86 / 90 | 95.56% | 4 |
| [crates/apex-app/src/recovery.rs](crates/apex-app/src/recovery.rs) | 401 / 405 | 99.01% | 4 |
| [crates/apex-app/src/store.rs](crates/apex-app/src/store.rs) | 49 / 51 | 96.08% | 2 |
| [crates/apex-app/src/workspace.rs](crates/apex-app/src/workspace.rs) | 118 / 122 | 96.72% | 4 |
| [crates/apex-assets/src/animated.rs](crates/apex-assets/src/animated.rs) | 129 / 135 | 95.56% | 6 |
| [crates/apex-assets/src/decode.rs](crates/apex-assets/src/decode.rs) | 25 / 27 | 92.59% | 2 |
| [crates/apex-assets/src/loader.rs](crates/apex-assets/src/loader.rs) | 74 / 76 | 97.37% | 2 |
| [crates/apex-canvas/src/charts.rs](crates/apex-canvas/src/charts.rs) | 196 / 196 | 100.00% | 0 |
| [crates/apex-canvas/src/path.rs](crates/apex-canvas/src/path.rs) | 258 / 258 | 100.00% | 0 |
| [crates/apex-canvas/src/scene.rs](crates/apex-canvas/src/scene.rs) | 141 / 141 | 100.00% | 0 |
| [crates/apex-canvas/src/svg.rs](crates/apex-canvas/src/svg.rs) | 87 / 88 | 98.86% | 1 |
| [crates/apex-canvas/src/transform.rs](crates/apex-canvas/src/transform.rs) | 40 / 40 | 100.00% | 0 |
| [crates/apex-cli/src/bench_gate.rs](crates/apex-cli/src/bench_gate.rs) | 211 / 217 | 97.24% | 6 |
| [crates/apex-cli/src/cli.rs](crates/apex-cli/src/cli.rs) | 276 / 277 | 99.64% | 1 |
| [crates/apex-cli/src/dev_reload.rs](crates/apex-cli/src/dev_reload.rs) | 94 / 102 | 92.16% | 8 |
| [crates/apex-cli/src/docs_gen.rs](crates/apex-cli/src/docs_gen.rs) | 31 / 31 | 100.00% | 0 |
| [crates/apex-cli/src/main.rs](crates/apex-cli/src/main.rs) | 10 / 10 | 100.00% | 0 |
| [crates/apex-cli/src/packager.rs](crates/apex-cli/src/packager.rs) | 110 / 120 | 91.67% | 10 |
| [crates/apex-cli/src/scaffold.rs](crates/apex-cli/src/scaffold.rs) | 34 / 37 | 91.89% | 3 |
| [crates/apex-cli/src/signer.rs](crates/apex-cli/src/signer.rs) | 202 / 202 | 100.00% | 0 |
| [crates/apex-cli/src/updater.rs](crates/apex-cli/src/updater.rs) | 95 / 98 | 96.94% | 3 |
| [crates/apex-components/src/component.rs](crates/apex-components/src/component.rs) | 184 / 184 | 100.00% | 0 |
| [crates/apex-components/src/config.rs](crates/apex-components/src/config.rs) | 188 / 192 | 97.92% | 4 |
| [crates/apex-components/src/css/animation.rs](crates/apex-components/src/css/animation.rs) | 141 / 142 | 99.30% | 1 |
| [crates/apex-components/src/css/media.rs](crates/apex-components/src/css/media.rs) | 81 / 81 | 100.00% | 0 |
| [crates/apex-components/src/css/selector.rs](crates/apex-components/src/css/selector.rs) | 363 / 375 | 96.80% | 12 |
| [crates/apex-components/src/css/stylesheet.rs](crates/apex-components/src/css/stylesheet.rs) | 395 / 407 | 97.05% | 12 |
| [crates/apex-components/src/drag.rs](crates/apex-components/src/drag.rs) | 42 / 42 | 100.00% | 0 |
| [crates/apex-components/src/edit.rs](crates/apex-components/src/edit.rs) | 255 / 259 | 98.46% | 4 |
| [crates/apex-components/src/element.rs](crates/apex-components/src/element.rs) | 238 / 238 | 100.00% | 0 |
| [crates/apex-components/src/focus.rs](crates/apex-components/src/focus.rs) | 261 / 267 | 97.75% | 6 |
| [crates/apex-components/src/form.rs](crates/apex-components/src/form.rs) | 223 / 227 | 98.24% | 4 |
| [crates/apex-components/src/overlay.rs](crates/apex-components/src/overlay.rs) | 277 / 282 | 98.23% | 5 |
| [crates/apex-components/src/paint.rs](crates/apex-components/src/paint.rs) | 439 / 460 | 95.43% | 21 |
| [crates/apex-components/src/pointer.rs](crates/apex-components/src/pointer.rs) | 176 / 177 | 99.44% | 1 |
| [crates/apex-components/src/primitives.rs](crates/apex-components/src/primitives.rs) | 142 / 144 | 98.61% | 2 |
| [crates/apex-components/src/props.rs](crates/apex-components/src/props.rs) | 18 / 18 | 100.00% | 0 |
| [crates/apex-components/src/table.rs](crates/apex-components/src/table.rs) | 287 / 295 | 97.29% | 8 |
| [crates/apex-components/src/theme.rs](crates/apex-components/src/theme.rs) | 211 / 217 | 97.24% | 6 |
| [crates/apex-components/src/tree.rs](crates/apex-components/src/tree.rs) | 676 / 693 | 97.55% | 17 |
| [crates/apex-components/src/virtual_list.rs](crates/apex-components/src/virtual_list.rs) | 285 / 302 | 94.37% | 17 |
| [crates/apex-components/src/virtual_tree.rs](crates/apex-components/src/virtual_tree.rs) | 212 / 217 | 97.70% | 5 |
| [crates/apex-components/src/widgets/display.rs](crates/apex-components/src/widgets/display.rs) | 186 / 190 | 97.89% | 4 |
| [crates/apex-components/src/widgets/inputs.rs](crates/apex-components/src/widgets/inputs.rs) | 932 / 942 | 98.94% | 10 |
| [crates/apex-components/src/widgets/layout.rs](crates/apex-components/src/widgets/layout.rs) | 379 / 385 | 98.44% | 6 |
| [crates/apex-components/src/widgets/mod.rs](crates/apex-components/src/widgets/mod.rs) | 113 / 114 | 99.12% | 1 |
| [crates/apex-components/src/widgets/navigation.rs](crates/apex-components/src/widgets/navigation.rs) | 96 / 96 | 100.00% | 0 |
| [crates/apex-components/src/widgets/window.rs](crates/apex-components/src/widgets/window.rs) | 38 / 38 | 100.00% | 0 |
| [crates/apex-core/src/color.rs](crates/apex-core/src/color.rs) | 26 / 26 | 100.00% | 0 |
| [crates/apex-core/src/geometry.rs](crates/apex-core/src/geometry.rs) | 41 / 41 | 100.00% | 0 |
| [crates/apex-editor/src/changeset.rs](crates/apex-editor/src/changeset.rs) | 149 / 149 | 100.00% | 0 |
| [crates/apex-editor/src/decoration.rs](crates/apex-editor/src/decoration.rs) | 52 / 52 | 100.00% | 0 |
| [crates/apex-editor/src/features.rs](crates/apex-editor/src/features.rs) | 190 / 190 | 100.00% | 0 |
| [crates/apex-editor/src/rope.rs](crates/apex-editor/src/rope.rs) | 222 / 224 | 99.11% | 2 |
| [crates/apex-editor/src/state.rs](crates/apex-editor/src/state.rs) | 272 / 281 | 96.80% | 9 |
| [crates/apex-inspector/src/diagnose.rs](crates/apex-inspector/src/diagnose.rs) | 97 / 99 | 97.98% | 2 |
| [crates/apex-inspector/src/panel.rs](crates/apex-inspector/src/panel.rs) | 110 / 110 | 100.00% | 0 |
| [crates/apex-inspector/src/profiler.rs](crates/apex-inspector/src/profiler.rs) | 152 / 152 | 100.00% | 0 |
| [crates/apex-inspector/src/snapshot.rs](crates/apex-inspector/src/snapshot.rs) | 184 / 190 | 96.84% | 6 |
| [crates/apex-layout/src/tree.rs](crates/apex-layout/src/tree.rs) | 146 / 148 | 98.65% | 2 |
| [crates/apex-log/src/callsite.rs](crates/apex-log/src/callsite.rs) | 52 / 54 | 96.30% | 2 |
| [crates/apex-log/src/config.rs](crates/apex-log/src/config.rs) | 149 / 153 | 97.39% | 4 |
| [crates/apex-log/src/error.rs](crates/apex-log/src/error.rs) | 9 / 9 | 100.00% | 0 |
| [crates/apex-log/src/level.rs](crates/apex-log/src/level.rs) | 43 / 43 | 100.00% | 0 |
| [crates/apex-log/src/record.rs](crates/apex-log/src/record.rs) | 103 / 103 | 100.00% | 0 |
| [crates/apex-log/src/runtime.rs](crates/apex-log/src/runtime.rs) | 174 / 183 | 95.08% | 9 |
| [crates/apex-log/src/sink.rs](crates/apex-log/src/sink.rs) | 306 / 329 | 93.01% | 23 |
| [crates/apex-log/src/span.rs](crates/apex-log/src/span.rs) | 154 / 156 | 98.72% | 2 |
| [crates/apex-macos/src/blur.rs](crates/apex-macos/src/blur.rs) | 30 / 30 | 100.00% | 0 |
| [crates/apex-macos/src/bridge.rs](crates/apex-macos/src/bridge.rs) | 65 / 66 | 98.48% | 1 |
| [crates/apex-macos/src/controller.rs](crates/apex-macos/src/controller.rs) | 138 / 138 | 100.00% | 0 |
| [crates/apex-macos/src/geometry.rs](crates/apex-macos/src/geometry.rs) | 192 / 192 | 100.00% | 0 |
| [crates/apex-macros/src/bean.rs](crates/apex-macros/src/bean.rs) | 253 / 262 | 96.56% | 9 |
| [crates/apex-macros/src/component.rs](crates/apex-macros/src/component.rs) | 71 / 88 | 80.68% | 17 |
| [crates/apex-macros/src/lib.rs](crates/apex-macros/src/lib.rs) | 85 / 85 | 100.00% | 0 |
| [crates/apex-macros/src/style.rs](crates/apex-macros/src/style.rs) | 26 / 26 | 100.00% | 0 |
| [crates/apex-macros/src/syntax.rs](crates/apex-macros/src/syntax.rs) | 43 / 43 | 100.00% | 0 |
| [crates/apex-macros/src/template.rs](crates/apex-macros/src/template.rs) | 182 / 183 | 99.45% | 1 |
| [crates/apex-macros/src/validate.rs](crates/apex-macros/src/validate.rs) | 282 / 293 | 96.25% | 11 |
| [crates/apex-macros/src/view.rs](crates/apex-macros/src/view.rs) | 144 / 145 | 99.31% | 1 |
| [crates/apex-markdown/src/diagram.rs](crates/apex-markdown/src/diagram.rs) | 138 / 139 | 99.28% | 1 |
| [crates/apex-markdown/src/incremental.rs](crates/apex-markdown/src/incremental.rs) | 192 / 192 | 100.00% | 0 |
| [crates/apex-markdown/src/math.rs](crates/apex-markdown/src/math.rs) | 121 / 121 | 100.00% | 0 |
| [crates/apex-markdown/src/parser.rs](crates/apex-markdown/src/parser.rs) | 241 / 247 | 97.57% | 6 |
| [crates/apex-markdown/src/sanitize.rs](crates/apex-markdown/src/sanitize.rs) | 129 / 129 | 100.00% | 0 |
| [crates/apex-platform/src/clipboard.rs](crates/apex-platform/src/clipboard.rs) | 0 / 15 | 0.00% | 15 |
| [crates/apex-platform/src/desktop.rs](crates/apex-platform/src/desktop.rs) | 53 / 124 | 42.74% | 71 |
| [crates/apex-platform/src/dispatcher.rs](crates/apex-platform/src/dispatcher.rs) | 43 / 49 | 87.76% | 6 |
| [crates/apex-platform/src/event.rs](crates/apex-platform/src/event.rs) | 35 / 39 | 89.74% | 4 |
| [crates/apex-platform/src/multi_window.rs](crates/apex-platform/src/multi_window.rs) | 50 / 212 | 23.58% | 162 |
| [crates/apex-platform/src/services.rs](crates/apex-platform/src/services.rs) | 324 / 435 | 74.48% | 111 |
| [crates/apex-platform/src/surface_ext.rs](crates/apex-platform/src/surface_ext.rs) | 195 / 195 | 100.00% | 0 |
| [crates/apex-platform/src/window.rs](crates/apex-platform/src/window.rs) | 146 / 156 | 93.59% | 10 |
| [crates/apex-reactive/src/graph.rs](crates/apex-reactive/src/graph.rs) | 111 / 115 | 96.52% | 4 |
| [crates/apex-reactive/src/owner.rs](crates/apex-reactive/src/owner.rs) | 50 / 51 | 98.04% | 1 |
| [crates/apex-reactive/src/reactive.rs](crates/apex-reactive/src/reactive.rs) | 153 / 155 | 98.71% | 2 |
| [crates/apex-render/src/frame_gate.rs](crates/apex-render/src/frame_gate.rs) | 38 / 38 | 100.00% | 0 |
| [crates/apex-render/src/paths.rs](crates/apex-render/src/paths.rs) | 147 / 148 | 99.32% | 1 |
| [crates/apex-render/src/quads.rs](crates/apex-render/src/quads.rs) | 260 / 270 | 96.30% | 10 |
| [crates/apex-render/src/recovery.rs](crates/apex-render/src/recovery.rs) | 48 / 48 | 100.00% | 0 |
| [crates/apex-render/src/residency.rs](crates/apex-render/src/residency.rs) | 109 / 112 | 97.32% | 3 |
| [crates/apex-render/src/retained.rs](crates/apex-render/src/retained.rs) | 283 / 287 | 98.61% | 4 |
| [crates/apex-render/src/surface.rs](crates/apex-render/src/surface.rs) | 393 / 427 | 92.04% | 34 |
| [crates/apex-render/src/textures.rs](crates/apex-render/src/textures.rs) | 152 / 152 | 100.00% | 0 |
| [crates/apex-runtime/src/accessibility.rs](crates/apex-runtime/src/accessibility.rs) | 279 / 288 | 96.88% | 9 |
| [crates/apex-runtime/src/animation.rs](crates/apex-runtime/src/animation.rs) | 228 / 236 | 96.61% | 8 |
| [crates/apex-runtime/src/clipboard.rs](crates/apex-runtime/src/clipboard.rs) | 28 / 30 | 93.33% | 2 |
| [crates/apex-runtime/src/desktop.rs](crates/apex-runtime/src/desktop.rs) | 8 / 169 | 4.73% | 161 |
| [crates/apex-runtime/src/dnd/activation.rs](crates/apex-runtime/src/dnd/activation.rs) | 32 / 32 | 100.00% | 0 |
| [crates/apex-runtime/src/dnd/collision.rs](crates/apex-runtime/src/dnd/collision.rs) | 74 / 75 | 98.67% | 1 |
| [crates/apex-runtime/src/dnd/feedback.rs](crates/apex-runtime/src/dnd/feedback.rs) | 82 / 82 | 100.00% | 0 |
| [crates/apex-runtime/src/dnd/manager.rs](crates/apex-runtime/src/dnd/manager.rs) | 172 / 184 | 93.48% | 12 |
| [crates/apex-runtime/src/dnd/modifier.rs](crates/apex-runtime/src/dnd/modifier.rs) | 23 / 23 | 100.00% | 0 |
| [crates/apex-runtime/src/dnd/operation.rs](crates/apex-runtime/src/dnd/operation.rs) | 85 / 85 | 100.00% | 0 |
| [crates/apex-runtime/src/dnd/registry.rs](crates/apex-runtime/src/dnd/registry.rs) | 118 / 118 | 100.00% | 0 |
| [crates/apex-runtime/src/dnd/sortable.rs](crates/apex-runtime/src/dnd/sortable.rs) | 36 / 36 | 100.00% | 0 |
| [crates/apex-runtime/src/headless.rs](crates/apex-runtime/src/headless.rs) | 69 / 70 | 98.57% | 1 |
| [crates/apex-runtime/src/hotswap.rs](crates/apex-runtime/src/hotswap.rs) | 72 / 74 | 97.30% | 2 |
| [crates/apex-runtime/src/input.rs](crates/apex-runtime/src/input.rs) | 92 / 116 | 79.31% | 24 |
| [crates/apex-runtime/src/keyboard.rs](crates/apex-runtime/src/keyboard.rs) | 185 / 217 | 85.25% | 32 |
| [crates/apex-runtime/src/keymap.rs](crates/apex-runtime/src/keymap.rs) | 248 / 260 | 95.38% | 12 |
| [crates/apex-runtime/src/pacer.rs](crates/apex-runtime/src/pacer.rs) | 108 / 115 | 93.91% | 7 |
| [crates/apex-runtime/src/presence.rs](crates/apex-runtime/src/presence.rs) | 95 / 96 | 98.96% | 1 |
| [crates/apex-runtime/src/presenter.rs](crates/apex-runtime/src/presenter.rs) | 0 / 96 | 0.00% | 96 |
| [crates/apex-runtime/src/snapshot.rs](crates/apex-runtime/src/snapshot.rs) | 225 / 225 | 100.00% | 0 |
| [crates/apex-runtime/src/stats.rs](crates/apex-runtime/src/stats.rs) | 58 / 58 | 100.00% | 0 |
| [crates/apex-runtime/src/task_scope.rs](crates/apex-runtime/src/task_scope.rs) | 122 / 128 | 95.31% | 6 |
| [crates/apex-runtime/src/transition.rs](crates/apex-runtime/src/transition.rs) | 146 / 148 | 98.65% | 2 |
| [crates/apex-runtime/src/view.rs](crates/apex-runtime/src/view.rs) | 144 / 286 | 50.35% | 142 |
| [crates/apex-scene/src/bitmap.rs](crates/apex-scene/src/bitmap.rs) | 92 / 92 | 100.00% | 0 |
| [crates/apex-scene/src/damage.rs](crates/apex-scene/src/damage.rs) | 73 / 74 | 98.65% | 1 |
| [crates/apex-scene/src/graph.rs](crates/apex-scene/src/graph.rs) | 201 / 205 | 98.05% | 4 |
| [crates/apex-scene/src/path.rs](crates/apex-scene/src/path.rs) | 366 / 371 | 98.65% | 5 |
| [crates/apex-scene/src/quad.rs](crates/apex-scene/src/quad.rs) | 33 / 33 | 100.00% | 0 |
| [crates/apex-software/src/framebuffer.rs](crates/apex-software/src/framebuffer.rs) | 100 / 103 | 97.09% | 3 |
| [crates/apex-software/src/raster.rs](crates/apex-software/src/raster.rs) | 307 / 314 | 97.77% | 7 |
| [crates/apex-terminal/src/cell.rs](crates/apex-terminal/src/cell.rs) | 53 / 53 | 100.00% | 0 |
| [crates/apex-terminal/src/circular.rs](crates/apex-terminal/src/circular.rs) | 47 / 47 | 100.00% | 0 |
| [crates/apex-terminal/src/grid.rs](crates/apex-terminal/src/grid.rs) | 286 / 289 | 98.96% | 3 |
| [crates/apex-terminal/src/input.rs](crates/apex-terminal/src/input.rs) | 41 / 41 | 100.00% | 0 |
| [crates/apex-terminal/src/parser.rs](crates/apex-terminal/src/parser.rs) | 320 / 327 | 97.86% | 7 |
| [crates/apex-terminal/src/pump.rs](crates/apex-terminal/src/pump.rs) | 104 / 110 | 94.55% | 6 |
| [crates/apex-test/src/fuzz.rs](crates/apex-test/src/fuzz.rs) | 155 / 155 | 100.00% | 0 |
| [crates/apex-test/src/golden.rs](crates/apex-test/src/golden.rs) | 95 / 95 | 100.00% | 0 |
| [crates/apex-test/src/harness.rs](crates/apex-test/src/harness.rs) | 71 / 73 | 97.26% | 2 |
| [crates/apex-test/src/query.rs](crates/apex-test/src/query.rs) | 40 / 41 | 97.56% | 1 |
| [crates/apex-text/src/atlas.rs](crates/apex-text/src/atlas.rs) | 220 / 227 | 96.92% | 7 |
| [crates/apex-text/src/shape.rs](crates/apex-text/src/shape.rs) | 219 / 221 | 99.10% | 2 |
| [crates/apex-virtual/src/column_layout.rs](crates/apex-virtual/src/column_layout.rs) | 65 / 65 | 100.00% | 0 |
| [crates/apex-virtual/src/keyed_anchor.rs](crates/apex-virtual/src/keyed_anchor.rs) | 53 / 53 | 100.00% | 0 |
| [crates/apex-virtual/src/size_table.rs](crates/apex-virtual/src/size_table.rs) | 106 / 108 | 98.15% | 2 |
| [src/app.rs](src/app.rs) | 487 / 604 | 80.63% | 117 |
| [src/main.rs](src/main.rs) | 39 / 44 | 88.64% | 5 |
| [src/state.rs](src/state.rs) | 375 / 387 | 96.90% | 12 |
| [src/telemetry.rs](src/telemetry.rs) | 619 / 644 | 96.12% | 25 |
| [src/ui/component_lab.rs](src/ui/component_lab.rs) | 120 / 120 | 100.00% | 0 |
| [src/ui/fps_bar.rs](src/ui/fps_bar.rs) | 274 / 289 | 94.81% | 15 |
| [src/ui/header.rs](src/ui/header.rs) | 65 / 66 | 98.48% | 1 |
| [src/ui/mod.rs](src/ui/mod.rs) | 116 / 125 | 92.80% | 9 |
| [src/ui/stress_lab.rs](src/ui/stress_lab.rs) | 155 / 163 | 95.09% | 8 |
| [src/ui/virtual_table.rs](src/ui/virtual_table.rs) | 84 / 87 | 96.55% | 3 |

## 尚未完成的覆盖

当前没有达到全业务代码 100% 覆盖。上表保留了全部报告源码文件及未覆盖行数；主要缺口包括：

- `apex-runtime` 的原生 Presenter 初始化、真实 GPU/软件呈现切换、`run_view` 原生窗口回调，以及部分桌面事件路径。无头视图、预算续跑、键盘、动画、拖拽和卸载另有独立业务测试。
- `apex-platform` 的真实系统剪贴板、系统对话框/通知服务以及真实多窗口创建生命周期。隐藏窗口测试验证窗口方法、事件路由、调度、控制消息与关闭，但不能替代全部系统服务。
- GPU 原生 surface 的超时、丢失、格式/设备不支持等实际驱动故障分支；已验证正常绘制、缓存、稀疏脏区、尺寸变化、提交背压和状态注入后的停止提交。
- 部分宏消费者别名及编译失败配置、内部节点失效、布局预算耗尽、无法由合法公共编辑动作构造的私有错误范围，以及部分操作系统 I/O 或竞态失败路径。
- Linux/macOS 原生行为和 macOS 专用 AppKit/屏幕桥尚未在本机实测；工作区已有三平台 CI 矩阵，其结果应由对应平台运行确认。

本机覆盖率构建出现过 rustc 进程异常退出。保留已编译产物、使用单任务串行重试后完成采集，没有修改生产配置或源代码；失败构建没有进入测试，最终报告只使用成功运行的数据。

## 复现

模块测试入口、常用验证命令和平台条件见 [TESTING.md](TESTING.md)。本轮覆盖率命令为：

```sh
cargo llvm-cov clean --workspace
cargo llvm-cov --workspace --all-targets -j 1 --no-report -- --include-ignored --test-threads=1
cargo llvm-cov --workspace --all-targets --all-features --no-clean -j 1 --json --output-path target/coverage.json -- --include-ignored --test-threads=1
```

两轮之间保留 profile 以合并 feature 配置，开始新一轮时先清理，避免旧代码或旧用例影响结果。原始 JSON 和执行日志在 `target/` 下，不纳入版本控制。
