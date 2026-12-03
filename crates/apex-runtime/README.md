# Apex Runtime

Apex 是原生 Rust UI 框架。源码、示例和测试均在 `crates/`。开发工具链由根目录 `rust-toolchain.toml` 锁定。

## 快速验证：M0 窗口和第一帧

```sh
cargo run --locked -p apex-runtime --example hello
cargo run --locked -p apex-runtime --example hello -- --gpu --idle-check
cargo run --locked -p apex-runtime --example hello -- --software --idle-check
cargo run --locked -p apex-runtime --example hello -- --headless
```

默认打开原生窗口，优先使用 GPU，初始化或绘制发生不可恢复错误时改用软件呈现。`--gpu` 和 `--software` 将后端对照实验固定在指定路径。鼠标左键或空格键切换背景，Esc 或关闭按钮退出。调整窗口大小或移动到不同缩放比例的屏幕可检查尺寸与 DPI 处理。`--idle-check` 运行期间请不要操作窗口；它在首帧之后先等 1 秒让窗口完成映射，再测量 10 秒；若测量期间帧计数或 GPU 提交次数增长则退出失败。无头示例不要求窗口服务器或 GPU。

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-targets --locked
cargo test --workspace --doc --locked
cargo doc --workspace --no-deps --locked
```

## 验收台账

阶段依据 `docs/APEX-DESIGN-BLUEPRINT.pdf` 的 M0–M7，以及 `APEX-REQUIREMENTS-ANALYSIS.pdf` 和 `APEX-SYSTEM-DESIGN.pdf` 的详细设计与统一验收。实现、测试与平台实测分别记录；没有证据的项目不算通过。

| 阶段 | 已验证 | 待完成或待验收 |
| --- | --- | --- |
| M0 窗口与第一帧 | Windows 150% DPI：DX12 和软件窗口均完成首帧，10 秒无额外帧或 GPU 提交；无头像素与空闲测试通过 | WSLg/Wayland 软件与 Vulkan 均已出图，并有通过 10 秒空闲检查的记录；软件也曾因额外重绘失败。原生 Linux/X11、macOS、DPI 切换、故障注入仍未验收 |
| M1 场景、绘制与布局 | 保留场景 ID / 剪裁 / 层顺序；SDF 圆角、渐变、阴影；100 张卡片 2 批；场景、颜色位图和字形遮罩 CPU/GPU 像素比对；Taffy Flex/Grid/Block、内容失效、基线对齐和 DPI 取整 | 图像文件解码、文本、属性级 CPU 更新、GPU 背压，以及完整性能门禁 |
| M2 响应式与组件模型 | — | 响应式、宏、样式和基础组件 |
| M3 输入与无障碍 | — | 命中、焦点、编辑、IME、剪贴板和无障碍 |
| M4 组件库 | — | 组件库与示例、复杂控件与性能验收 |
| M5 工程化 | — | 检查器、性能监控、CI、打包和更新 |
| M6 应用框架 | — | 路由、状态、多窗口、国际化、持久化与真实应用 |
| M7 发布与生态 | — | 生态、移植可行性、第二个真实应用与统一验收 |

Windows 样本：NVIDIA RTX 4060 Laptop GPU、DX12、debug 构建，640×400 逻辑像素对应 960×600 物理像素。GPU 首帧约 530 ms，共 1 帧 / 1 次 GPU 提交；软件首帧约 94 ms，共 1 帧 / 0 次 GPU 提交。单次本机测量不是发布版性能基准。

## 保留场景与 100 卡片示例

```sh
cargo run --locked -p apex-runtime --example static_cards
cargo run --locked -p apex-runtime --example static_cards -- --software
cargo run --locked -p apex-runtime --example static_cards -- --headless
cargo run --locked -p apex-runtime --example static_cards -- --check-gpu
cargo test --locked -p apex-render -- --ignored
```

`Scene` 保留节点身份和树结构，各后端按相同层序、树序和矩形裁剪绘制。`--check-gpu` 首帧绘制 100 个阴影和 100 张渐变卡片，随后仅更新第一张卡片并退出。Windows DX12 和 WSLg Vulkan（llvmpipe）均实测 2 次绘制调用，实例上传从 16,000 字节降至 80 字节。GPU 离屏测试读取真实像素，与软件路径逐通道比对，窗口 DPI 为 1.5 的圆角、渐变、阴影与裁剪夹具在本机通过 ±3/255 的阈值。`<3 ms` 发布版基准尚未验收。

## 保留布局与响应式网格

```sh
cargo run --locked -p apex-runtime --example responsive
cargo run --locked -p apex-runtime --example responsive -- --headless
cargo test --locked -p apex-layout
```

窗口宽度跨过 400 逻辑像素时，两个面板在单列和双列间切换，保留场景节点的身份。无头示例检查切换前后的像素与空闲行为；布局测试覆盖分数尺寸、共享边界取整、显式 RTL、基线对齐，以及宽度不变时重用测量结果。方向继承及样式到布局节点的自动同步尚未接通。

## 颜色位图与图集子区域

```sh
cargo test --locked -p apex-software --test images
cargo test --locked -p apex-render -- --ignored
```

`Bitmap::new` 接收紧密排列的 RGBA8 sRGB 颜色或 8 位遮罩。`ImageQuad` 共享位图，可裁取图集区域、设置前景色并参与场景裁剪。Windows DX12 与 WSLg Vulkan 离屏测试将 GPU 逐通道像素与软件结果比较（容差 ±3/255），并验证同页相邻绘制合批、首帧上传 22 字节纹理、重绘时静态纹理和实例均不再上传。当前仅支持原始像素输入；文件解码与独立 GPU 驻留预算不在本次验证范围内。
