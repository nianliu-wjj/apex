# Watermark Windows 原生：两轮完整失败台账

此阶段归档已执行的 Windows 实测，保留原先十一项未编译候选及其 README 的 native=0 历史声明。当前新增的 Watermark example 已改为公开 width/height builder；没有复制参考图片到应用，没有修改生产组件或放宽像素、遮挡、DPI、稳定截图与整体比较门槛。

最终实测对应 677 文件固定源码，EXE 为 release `watermark.exe`，13,488,640 字节、SHA256 `1aea6703566cef6e437ab02c166c60adbf4e4b9b036d86337d00805b56b65535`。EXE 留在原 target；正式证据保存 binary.json、完整 source.json 和真实 build 日志。当前 owned example 原字节 SHA `b42b1671a95af99aef9428466e0c1293e804816615e5ccd98d3d9267cbe077b7`；canonical LF SHA `6a2e6a83775310642937f0fe7b50a8b6f83ef1e4634588df2e72636fbe3e369a`。这不是随后 scoped 功能改动后的全域源码快照。

checks-001 实际编译因 E0616（访问 Element 私有 style）返回 101，原日志完整保留。冻结候选转 CRLF 可精确还原该轮 owned 源码哈希 `9b3c6cbb1a63337962e01735a6649f65a6a4eb287bcdf6e9240a518b99b02b42`，还原字节明确标为重建。checks-002 四命令全部 0，runtime 原日志为 197 passed、0 failed、58 test result 程序；ignore 数以独立原日志解析值为准。两轮各自 source-before/source-after 677 文件原字节相等；最终 checks-002 source 与 frozen/source.json 原字节完全一致。没有把前轮失败删除或改为成功。

| 原生轮次 | 采集有效 | 像素比较 | 整体原严格结果 |
| --- | --- | --- | --- |
| native-001 | 11/12；GPU default 遮挡拒绝 | 7 文本案例 frame/tile 差异；4 empty/alpha0 精确相等 | false；根执行报告 exit 1，独立外层 stdout/exit 当时未落盘 |
| native-002 | 12/12，均实际 clicks 0→1 | 8 文本案例 frame/tile 差异；4 empty/alpha0 精确相等 | false；原 collection-002 outer raw/exit 1 完整保存 |

native-001 GPU default 的五点 WindowFromPoint 均返回 HWND 66976，记录 292 次遮挡拒绝；根现场认定为 Chrome/PID 21312 遮挡，原采集仅存 found HWND，没有在该记录内独立保存遮挡者 PID。该案例 raw stdout 只有 clicks=0 和单帧 clean close，不能声称已完成 clicks 0→1。未生成缺失的整幅截图或透明 tile 来使该例通过。其他十一个有效案例保留真正初始、激活截图及实际 UI/帧统计。native-002 全部有效，但文本差异仍然失败。

每轮全部 PNG/RGBA、raw stdout/stderr、result、原 manifest、font environment、sources-before/after 均原字节保存，两轮 native artifact 合计 187,089,613 字节。selected reference 保存原锁 135 项约 3.5MB，包含六案例五档浏览器 DPI 的原图/Canvas RGBA/元数据，以及官方浏览器 manifest；本次只在实际 native DPI144/scale1.5 作六案例×两后端对照。此阶段没有重新验证完整 1178 个浏览器 artifact 字节，正式浏览器证据仍在前阶段目录。

`audit-watermark-native.py` 默认真正只读，支持 worktree/index/head，固定正式 manifest SHA、精确成员、原11项候选锁、两轮失败/成功 Cargo raw、677 历史来源及 owned canonicalLF；直接读取每例 raw native metadata、原 PNG/RGBA，对所有 12 个案例重新核整体 frame、整 atlas 周期、原始 tile RGBA/独立 PNG 解码和 empty/alpha0 无图像、实际 clicks0→1。首个拒绝不会截断后续十一例；拒绝例现存 atlas 只能给诊断，缺失的原比较仍保持 false。纯比较函数从锁定原 helper 仅提取四个无 IO/无原生函数，避免载入其采集入口。没有启动原生/浏览器或写文件。

默认审计 exit 0 只表示 `evidence_integrity_passed=true`；报告同时明确 `native_comparison_passed=false`。加 `--require-comparison` 会按原全12严格像素门槛返回 1，不能把默认审计成功代替原生比较成功。最终原 verifier-002 的 stdout/exit1 同样原样保存，不将其失败改为成功。两份新 scripts 不在 evidence manifest 内，由集成/提交的独立脚本身份锁绑定；本 stage target 的外层锁覆盖它们。

```powershell
python -B scripts/audit-watermark-native.py --check-source
python -B scripts/audit-watermark-native.py --storage index --check-source
python -B scripts/audit-watermark-native.py --storage head --check-source
python -B scripts/audit-watermark-native.py --require-comparison
python -B scripts/audit-watermark-native-tests.py
```

最后两个审计命令分别预期 exit1（原严格比较失败）和 pure fixture exit0；fixture 不是原生测试。当前同字体文件是否一致仍未独立证明，跨字体像素口径待用户决定，不能把文字像素差异归因于唯一因素或自动改成容差。其它 native DPI、image/cross/fullscreen/CSS-font 全能力、Windows 之外实测、FPS/物理呈现及完整全部框架目标仍未闭合。
