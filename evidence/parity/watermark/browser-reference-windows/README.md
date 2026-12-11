# Naive Watermark：Windows 真实浏览器参考（2026-12-11）

此阶段完成未修改的 `naive-ui@2.45.3`、Vue 3.5.34 在真实 Microsoft Edge 中运行的六组 Watermark 案例 × 五档 deviceScale，共 **30 组参考捕获、173 次成功 CLI 操作、514 项最终记录检查**。页面直接调用发布包的 `naive.NWatermark`，Canvas 与 CSS 来自实际组件运行。没有加载 Apex、替换官方算法或使用 VM/Canvas mocks，尚未进行 Apex 像素对照。

## 原始证据与正式路径

原 `artifact-manifest.json` 有 **1,169 项、12,647,979 字节**，SHA-256 为 `f43ac8b4ee4504d2b0df4fb0fcb70c7f3f2252e9303bbc1a68eb63ee47920ae5`，保存在 `original/artifact-manifest.json`，未改写原字段或字节。原 `verification.json`、`source-identity.json` 和 `package-lock.json` 也各有完整原字节副本；它们与 `raw-target/` 中对应文件一致。

870 项原参考目录文件逐项复制到 `raw-target/`，299 项原 `output/playwright/watermark-reference/` 文件复制到 `raw-output/`。其中八个已列入原清单的依赖资产是 Naive 的六个发布成员、Vue UMD 和 CLI 入口；其原 `node_modules/` 前缀仅映射为 `raw-target/assets/`，保留文件原字节及后续相对路径。没有复制 node_modules 目录或未列依赖。`origins.json` 明确记录全部原 scope/path → 正式路径映射，正式 manifest 额外覆盖本 README、只读 verifier、映射与原始清单副本；正式总数与原 1,169 项分别统计。

本次归档只复制并复核既有字节，没有重启浏览器/server、执行 npm/Cargo/native 或更新原 target/output。生成 helper 位于 `target/reference/watermark-browser-formal-integration/`，没有向已冻结的原候选新增文件。旧 `text-tiles-windows` 实现证据也未刷新。

## 真实发布包与工具链

页面加载 `dist/index.prod.js` 并调用 `naive.NWatermark`。`raw-target/source-identity.json` 保存六个安装成员与冻结 tgz 成员的逐字节相等检查及依赖身份：

- 冻结 Naive tgz SHA-256：`66d5641c5a47ef3422cad2fa427f404c89392a3ea5e7184f43ebe1cf01be7709`；包版本为 2.45.3。
- 实际 Naive UMD：2,236,743 字节，SHA-256 `990226fe05d6a6e533279a7ca6dc56c814dd6e41586db2a68de85be8637534f4`。
- Vue 3.5.34、CLI 0.1.26；CLI 传递依赖 `playwright/playwright-core 1.66.0-alpha-2026-12-10`。**传递工具链包含 alpha，未将其称为稳定版本。**
- package-lock 固定 47 个包的版本、来源与 integrity；实际安装命令和 `.npmrc` 均使用 `ignore-scripts=true`。未执行上游 build、postinstall 或 Rust 脚本。执行记录为 Node v24.18.0、npm 11.16.0。
- 实际 CDP 浏览器版本 `Edg/158.0.4370.61`，revision `@933a6f1fcbadb6aa7d2048f66b7228145e38e68d`；保留安装的 Edge executable 身份，但没有锁定整个浏览器发行版。

归档 verifier 只验证保存的身份和资产副本，不重新读取如今安装的浏览器、字体、npm 或 tgz。系统文件身份是采集时的记录，不能把它们当成当前机器环境仍相同的证明。

## 六组案例与五档 deviceScale

原 `cases.json` 的 text、angle、opacity、tile、gap、offset、font 字段与当时 target 原生示例候选共享，但参考图全部来自独立的官方组件。所有案例显式使用 Arial、字号 14、行高 14、字重 400；实际 frame 为 320×192 CSS 像素，底层为白色按钮。真实页面按钮负责切换案例。

| 案例 | text | angle / opacity | tile | gap | offset |
| --- | --- | --- | --- | --- | --- |
| default | A | 0 / 0.3 | 32×32 | 0×0 | 0×0 |
| rotated | CONFIDENTIAL、空行、A | -22 / 0.12 | 180×80 | 20×16 | 24×28 |
| fractional | A | -22 / 0.3 | 32.1×33.2 | 2.2×3.4 | 3×8 |
| gap-ink | AAAA | 0 / 0.3 | 32×32 | 16×16 | 28×10 |
| empty | 空文本 | 0 / 0.3 | 32×32 | 0×0 | 0×0 |
| alpha0 | A | -22 / 0 | 32×32 | 0×0 | 0×0 |

deviceScale 为 1、1.25、1.5、1.75、2。`raw-output/dpi-*/` 保存每组实际 DOM inline/computed `backgroundSize`、`backgroundImage`、repeat、pointer-events、bounds、devicePixelRatio、字体加载、PNG dataURL、alpha histogram、变化次数和组件错误列表。

每组 `.tile.png` 是官方 Watermark 实际背景 dataURL 的原始 PNG；`.tile.rgba` 是真实浏览器把该 PNG 解码到新 Canvas 后通过 `getImageData` 返回的 RGBA。官方组件的原 Canvas 留在闭包内，解码可能包含浏览器 premultiplication/round-trip 行为，因此不假定解码 RGBA 等于 PNG 编码中的直接色值。两类产物均完整保留。

`.frame.png` 是 CLI 对实际 frame 元素的 hires 截图，五档物理像素尺寸分别为 320×192、400×240、480×288、560×336、640×384。`raw-output/` 还完整保留 trace、network、console、snapshot 和截图；173 次操作的原始命令、输出和退出码在 `raw-target/checks/`。

## 像素与字体的实际观察

| deviceScale | fractional 原始 PNG 尺寸 | 实际 CSS backgroundSize | gap-ink 中 x ≥ 32×DPI 的非透明像素数 |
| --- | --- | --- | ---: |
| 1 | 34×36 | 34.3px auto | 88 |
| 1.25 | 42×45 | 34.3px auto | 145 |
| 1.5 | 51×54 | 34.3px auto | 182 |
| 1.75 | 60×64 | 34.3px auto | 244 |
| 2 | 68×73 | 34.3px auto | 302 |

真实 CSS 只给出 background width，height 为 auto，不能改称双轴精确映射。长文本越过名义 32 宽 tile 边界，在包含 gap 的实际 Canvas 内仍出现墨迹；不能人为收紧为“gap 恒透明”。上述整数计数是原 RGBA 的实际 alpha 非零数，没有设置 epsilon 或像素容差。

empty 和 alpha0 在每档的 RGBA 全零，二者该档的 PNG 与 frame 截图也相同；另外四组均有实际非透明像素。五档均在 alpha0 挂载后真实点击底层按钮并读取 `clicks=1`，记录在 `activated-under.json`。该点击没有单独覆盖 empty 挂载后的另一轮交互。实际 mounted Watermark 的 `pointer-events=none` 亦保存。

五份 `platform-fonts.json` 的真实 CDP DOM 字体探针均返回 `Arial / ArialMT / isCustomFont=false`，31 个 glyph；Canvas 请求 Arial 且 `document.fonts.check` 成功。Windows 字体 registry 与文件身份已记录，但 CDP **没有独立暴露 Canvas 最终选中的字体文件**，不能由 DOM 的 ArialMT 结论补造 Canvas 精确文件身份。

## 失败、变化与清理

原失败均另开编号，没有覆盖：010 的 CDP 代码未包装函数而解析失败，012 修正；013 的 Python 路径错误没有启动子进程，其 bootstrap traceback 和来源单独保留；014/023 的 Windows 多行 CLI 参数失败后改为 `--filename`；026 的 snapshot 解析漏掉 `[active]` 标记，033 最终完成全部三十组。DPI 1 沿用已开始的 trace，default 的 changed 次数为 2，其他档从 1 开始，原值不改。903 因 CRLF/LF 字节差异检查失败，904 改为完整 JSON 值检查，原配置字节保留。

033 最终 173 次 CLI 操作全部退出 0，五个具名 browser session 均停止 trace 并关闭。每页 console 有已知 favicon 404，组件捕获的运行错误列表为空。`checks/905-session-list/stdout.log` 的 browser 列表为 `[]`。

最初 server 的 Ctrl-C 仅结束工具会话，未终止 Node PID 36636；该失败和过早 process-handle 判断保留。随后核验该 PID 命令行并显式终止。最终 `cleanup-confirmation-final.json` 记录 GetExitCodeProcess=4294967295、`process_active=false`；独立 `cleanup-listener-verification.json` 中 Win32_Process 不存在、18763 监听数为 0。可以打开 process handle 本身不能证明进程仍在运行。

原 906 的 512 项检查包含仅依据 server metadata 的字段检查；`verification-before-confirmation.json` 保留该范围。907 只追加两项最终进程/端口确认，并修正此前清理字段所依赖的证据，得到原字节保留的 514 项记录检查。它复用已经完整核验的捕获检查与未变输出 hash，没有把 metadata 补充伪称重新捕获三十组。

## 只读复核与边界

```powershell
python -B evidence/parity/watermark/browser-reference-windows/verify.py
python -B evidence/parity/watermark/browser-reference-windows/verify.py --storage index
python -B evidence/parity/watermark/browser-reference-windows/verify.py --storage head
```

默认仅读正式工作树证据，不写文件、不重采、不执行原 `audit-reference.py`（原 audit 会新增日志）或 npm/browser/Cargo/native。它验证正式 manifest 自身字节、精确 membership、所有原 1,169 项的 SHA-256 和字节数、原 manifest/verification/source-lock 副本、PNG/dataURL/RGBA 对应、截图尺寸及保留的实际运行与清理记录。index/head 模式通过 Git 读取实际 blob、原 manifest 和全部证据，stage/commit 之前相应模式缺失文件会明确失败；不依赖原 target/output 或系统安装目录。

原 `raw-target/README.md` 仍为历史候选文档，其中相对 output、node_modules 与 tgz 链接按原样保存，需通过 `origins.json` 映射查阅正式路径。复跑应另开工作区副本、按原 package-lock/ignore-scripts 和 CLI-first 步骤产生新的身份与输出，不能覆盖本证据。

这五档是 Windows headless 浏览器 context 的 deviceScale 仿真，**不是 Apex 原生五档 DPI 测试、系统显示器 DPI 或物理刷新率验收**。尚未完成 Apex GPU/software 像素对照、完整 Watermark 功能、120/144/165/180Hz 严格连续掉帧、物理显示或 macOS/Linux 验收，也不表示九个框架与全部生态功能已经覆盖。
