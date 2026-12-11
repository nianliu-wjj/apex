# 冻结 Naive Watermark：真实 Windows 浏览器参考候选

2026-12-11，使用真实 Microsoft Edge、Vue 3.5.34 与未修改的 `naive-ui@2.45.3` 官方发布包完成六组案例 × 五档 deviceScale，共 30 组。最终 [033-real-capture-final](checks/033-real-capture-final/result.json) exit 0，173 次 CLI 操作全部成功。五个浏览器会话均停止 trace 并关闭；本地 server 的 Ctrl-C 未终止 Node 子进程，之后核验其命令行并显式终止，最终 PID 不在运行、18763 无监听。这里是独立参考，没有加载 Apex、执行 Cargo、修改生产或提交正式证据。

## 参考来源

页面直接加载官方发布包的 `dist/index.prod.js`，调用其 `naive.NWatermark`；Canvas 和 CSS 均来自该组件的实际运行。[source-identity.json](source-identity.json) 记录 npm 锁定来源、包文件、输入脚本、浏览器 executable 和 Arial 字体文件身份。六份安装文件（含 UMD、Watermark 源与声明）逐字节等于冻结 tgz 对应成员，校验在 [900-source-identity](checks/900-source-identity/result.json) 完成。

- 冻结 tgz：`../latest-2026-12-11/ecosystem/naive-ui-2.45.3.tgz`，SHA-256 `66d5641c5a47ef3422cad2fa427f404c89392a3ea5e7184f43ebe1cf01be7709`。
- 实际 UMD：2,236,743 字节，SHA-256 `990226fe05d6a6e533279a7ca6dc56c814dd6e41586db2a68de85be8637534f4`。
- Vue 3.5.34；CLI 0.1.26。CLI 锁定的传递依赖为 `playwright/playwright-core 1.66.0-alpha-2026-12-10`，工具链包含 alpha，未伪称稳定版本。Node v24.18.0、npm 11.16.0。
- [package-lock.json](package-lock.json) 固定 47 个包的版本/来源/integrity；[.npmrc](.npmrc) 与实际安装命令均设置 `ignore-scripts=true`。没有执行上游 build、postinstall 或 Rust 脚本。
- 实际浏览器 CDP 版本：`Edg/158.0.4370.61`，revision `@933a6f1fcbadb6aa7d2048f66b7228145e38e68d`。浏览器来自当前已安装的 Edge，不是锁定整个浏览器发行版。

## 案例与产物

[cases.json](cases.json) 的 text/angle/opacity/tile/gap/offset/font 字段与 `../watermark-proposed/native-example.rs` 的六组候选一致。所有案例显式使用 Arial、字号 14、行高 14、字重 400，320×192 CSS frame 和白色底层按钮。通过真实页面按钮切换案例，未替换官方算法，也未使用之前的 VM/Canvas mocks。

| 案例 | text | angle / opacity | tile | gap | offset |
| --- | --- | --- | --- | --- | --- |
| default | A | 0 / 0.3 | 32×32 | 0×0 | 0×0 |
| rotated | CONFIDENTIAL，空行，A | -22 / 0.12 | 180×80 | 20×16 | 24×28 |
| fractional | A | -22 / 0.3 | 32.1×33.2 | 2.2×3.4 | 3×8 |
| gap-ink | AAAA | 0 / 0.3 | 32×32 | 16×16 | 28×10 |
| empty | 空 | 0 / 0.3 | 32×32 | 0×0 | 0×0 |
| alpha0 | A | -22 / 0 | 32×32 | 0×0 | 0×0 |

真实产物位于工作区 `output/playwright/watermark-reference/` 的 `dpi-1`、`dpi-1.25`、`dpi-1.5`、`dpi-1.75`、`dpi-2`：

- `CASE.json`：实际 DOM inline/computed backgroundSize、backgroundImage、repeat、pointer-events、bounds、devicePixelRatio、字体加载状态、PNG dataURL、alpha histogram、变化次数和错误。
- `CASE.tile.png`：官方 Watermark 实际生成的原始 PNG，直接从挂载背景的 dataURL 保存。
- `CASE.tile.rgba`：真实浏览器把上述 PNG 解码到新 Canvas 后 `getImageData` 返回的 RGBA。原始组件 Canvas 在闭包内；该解码过程可能包含浏览器的 premultiplication/round-trip 行为，不能把 RGBA 和原始 PNG 编码色值假定为相同。两者均保留。
- `CASE.frame.png`：Playwright CLI 对实际 frame 元素的 hires 截图；物理尺寸分别为 320×192、400×240、480×288、560×336、640×384。
- `platform-fonts.json`：真实 CDP 字体探针及 Browser.getVersion；五档均返回系统 `Arial / ArialMT / isCustomFont=false`。Canvas 请求 Arial，`document.fonts.check` 成功；CDP 不独立暴露 Canvas 最终使用的字体文件，字体文件身份仅作对应证据。
- `activated-under.json`：五档均实际点击底层按钮并读取 clicks=1。完整 trace、网络、console、snapshot 及截图由 CLI 保存在同一 output 根目录，原始命令/输出/退出码在 [checks/](checks/)。

[capture-results.json](capture-results.json) 汇总 30 组及其 173 次实际 CLI 操作；[verification.json](verification.json) 与 [artifact-manifest.json](artifact-manifest.json) 记录最终验证和文件身份。

观察到的参考结果：

| deviceScale | fractional 的真实 PNG 像素尺寸 | 实际 CSS backgroundSize | gap-ink 中 x ≥ 32×DPI 的非透明像素 |
| --- | --- | --- | --- |
| 1 | 34×36 | 34.3px auto | 88 |
| 1.25 | 42×45 | 34.3px auto | 145 |
| 1.5 | 51×54 | 34.3px auto | 182 |
| 1.75 | 60×64 | 34.3px auto | 244 |
| 2 | 68×73 | 34.3px auto | 302 |

empty 与 alpha0 每档的 RGBA 全零，两者该档的 PNG/截图身份也相同；其他四案例均有实际非透明像素。gap 区域确实允许墨迹进入。这些结果没有设置 epsilon、像素容差或 Apex 等价阈值。

## 复跑

在**新的工作区副本**保留相同相对目录，复制本候选、其 package-lock 与上面的冻结 tgz，避免覆盖本次 output。当前脚本会拒绝已存在的 `dpi-*` 目录。Windows 保持 `C:/nodejs` 和安装的 Edge；若更换路径或浏览器，记录新的身份。

在候选目录执行：

```powershell
C:/nodejs/node.exe C:/nodejs/node_modules/npm/bin/npm-cli.js ci --ignore-scripts --no-audit --no-fund
python prepare-configs.py
C:/nodejs/node.exe server.mjs 18763
```

等 server 打印 `server-ready` 后，在第二个终端进入同一候选目录：

```powershell
python capture-cases.py
python source-identity.py
```

捕获完成后关闭 server 并核验新 PID 与端口；若采用后台工具，工具会话结束不能替代进程退出确认。本次 [audit-reference.py](audit-reference.py) 检查的是已记录的参考证据，复跑应重新记录 server/PID/端口清理身份后再归档。脚本只通过 `npx --no-install playwright-cli` 执行 open/snapshot/click/eval/screenshot/tracing/close；`run-code --filename` 仅用于读取 CDP 字体与版本，未绕过页面交互。

## 保留失败与边界

初始 010 CDP 代码未包装成函数而解析失败，012 改为函数通过。013 把 Python 路径写错，未启动子进程；其 tool-returned traceback 与来源说明单独保留，未伪称原始 child stderr。014/023 的 Windows 多行 CLI 参数解析失败，改为 `--filename`；026 的 snapshot 解析漏掉 `[active]` 标记，修复后 033 完成 30 组。033 的 DPI1 沿用已开始的 trace，default 的 changed 次数因此为 2，其他档从 1 开始；实际值保留。903 配置检查只因既有 JSON 的 CRLF 与生成 LF 不同失败，904 改为验证完整 JSON 值并保留原始配置字节。所有失败另开编号，未覆盖成功或失败日志；失败 trace 也保留。

原始 [906-reference-integrity](checks/906-reference-integrity/result.json) 的 512 项检查包含 server 清理 metadata 字段，未独立确认进程退出；最终确认补入 [verification.json](verification.json)。保留第一次清理失败和过早 OpenProcess 判断；可打开的 process handle 不表示进程仍在运行，最终 GetExitCodeProcess=4294967295、active=false，Win32_Process 为空且端口监听数为 0。浏览器列表在 [905-session-list](checks/905-session-list/stdout.log) 为 `[]`。

每个页面 console 存在已知 favicon 404；组件捕获的运行错误列表为空。参考是 Windows headless 浏览器 context 的 deviceScale 仿真，不是系统显示器 DPI/物理刷新率验收。尚未进行 Apex 原生 GPU/software 截图对照、完整 Watermark 功能验收、帧率验收或 macOS/Linux 测试，也不能由这些浏览器参考宣布总体功能覆盖完成。
