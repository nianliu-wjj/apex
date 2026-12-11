# Windows 多窗口 ID 边界阶段验收

本阶段实现由root已应用的4个apex-platform路径：共享自动/显式ID预留事务、非零自动ID、MAX一次/耗尽错误、pending/live重复精确错误、队列失败回滚、局部关闭释放和锁外回调/析构。原40artifact候选及原始base/patch/静态检查全部保留在`original-proposal`，当时的未执行声明是历史记录。当前4路径raw/LF snapshot在`owned-source`/`owned-lf`，raw与冻结676快照一致，LF与原候选一致；`final-production.patch`独立从原base重建并核对原patch标准化字节。

round-001 focused12通过，三crate回归因rustc `0xc0000005 STATUS_ACCESS_VIOLATION`退出101，完整命令/源码before-after/原输出保留。round-002七项全部退出0：focused12；三crate全目标全features 339通过、3忽略、105个程序结果；Clippy -Dwarnings；隐藏原生1通过；runtime两个示例构建；Fluent双窗示例构建；四owned格式复核。`test-summary.json`每次由原始test result行解析计数，不以命令成功替代测试总数。

Windows原生GPU/software各执行lifecycle、Ready、Frame、CloseQueue共8组，另共享Fluent双窗GPU/software各1组，全部退出0。PID-owned HWND/可见client/DPI样本、实际stdout、每窗最终FrameStats和结果/summary原字节保留。Fluent实际mounted label序列由stdout解析，记录200ms观察者callback不变；不声明零present。其局部第一窗关闭、第二窗继续更新与closed weaks标记均在原输出保留。

两套debug二进制元数据和全676源码快照、两round before/after共6份原source JSON完全相等。三个EXE留在原target，正式证据只保存binary身份/构建命令/退出码。helper原bytes/hash保留；Win32 helper还核对Fluent冻结执行guard。IDs及Fluent collector未独立记录执行时helper digest，此归档明确记录的是采集后固定helper身份。

只读入口`python -B scripts/audit-window-ids.py`核全部raw artifact锁、原40锁、4个生产路径LF、原base/finalpatch、冻结source与原始失败/成功、native8和Fluent2。`--source index`和`--source head`从真实Git读取证据原字节及4个生产路径，保护CRLF raw日志并允许生产LF标准化。默认复检不写日志、不编译、不运行UI、不重新读取三个EXE。

本次只针对Windows执行，macOS/Linux开发路径保留且实测待后续。这里证明window-ID边界与回归阶段通过；`performance_acceptance=false`、`physical_scanout_verified=false`、`pixel_reference_verified=false`、`whole_goal_acceptance=false`。没有修改严格帧率门槛，也没有增加全框架连续三次达标计数。
