"""Create only first-stage evidence documentation; do not rewrite an existing candidate."""
from datetime import datetime, timezone
from hashlib import sha256
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "target/reference/egui-inventory-proposed"
inventory = json.loads((OUT / "inventory.json").read_bytes())
review = json.loads((OUT / "source-review.json").read_bytes())
crate = json.loads((OUT / "published-crate-identity.json").read_bytes())
groups = [
    {"id": "E01", "title": "EmbeddedView 透明下层、遮挡与输入区域", "status": "implementation_gap",
     "upstream": "EmbeddedView 区分 Above/Below，逐帧输出可见矩形、z-index、egui_paint_areas 与 egui_input_areas；eframe Web 还把命中指针穿透到下层 DOM view。Windows 下层透明合成有 wgpu/DX12 限制，不等于任意后端支持。实际 WebView 由外部宿主创建，未把外部 egui_webview crate 计入本仓库。",
     "apex": "已有 NativeView/NativeChild 生命周期、命名 fallback 和 WindowsWebView 子窗口；visible_placement 在任何模态层或部分裁剪下整体隐藏子视图。没有该宿主 API 中的独立绘制遮挡区域、输入遮挡区域、Above/Below 下层合成合同。",
     "remaining": "建立独立可见/绘制/输入区域输出及合成顺序；验证部分裁剪、浮动覆盖、模态层、缩放、透明下层、子视图失败恢复和输入穿透。先 Windows 实测，其余平台保持可编译设计。"},
    {"id": "E02", "title": "自定义 GPU Callback 准备及同 pass 绘制", "status": "implementation_gap",
     "upstream": "egui-wgpu CallbackTrait 有 prepare、finish_prepare 与 paint；回调可写 command encoder、提交 command buffers、共享 CallbackResources 并在主 RenderPass 中绘制。",
     "apex": "Primitive::Callback/CallbackPrimitive 已存在，software_draw 可在软件 raster 中按裁剪执行；GPU QuadInstance 把 Callback 编码为全透明参数，且路径不参与通常批次。当前 CallbackPrimitive API 只有软件 closure，没有 GPU prepare/paint dispatch 合同。不能因软件 IR 已存在判定 GPU 自定义绘制通过。",
     "remaining": "实现安全的 GPU 回调注册/资源生命周期、准备次序、同 pass 有序绘制、裁剪和恢复；验证回调后 UI 状态恢复、设备丢失、重建及 software fallback。"},
    {"id": "E03", "title": "通过 AccessKit consumer 查询与动作驱动的测试 Harness", "status": "harness_contract_gap",
     "upstream": "egui_kittest 把 platform_output.accesskit_update 输入 kittest::State，实现 Queryable，并以 ActionRequest 点击/修改/聚焦语义节点；settle 时检查可见输入是否有可访问名称。",
     "apex": "已有 SceneQuery 的 role/label/bounds/hit_test 以及 Harness 的 ManualClock、合成输入与帧运行；Accessibility::perform 也存在。当前 Harness/SceneQuery 直接使用 mounted Ui/NodeId，没有消费投射后的 AccessKit tree 或由该语义树查询结果发送 action 的入口。不能沿用旧 REA 的“没有 query DSL”。",
     "remaining": "连接 Accessibility 输出、consumer 语义树查询与动作回路，保留直接 Ui 查询；覆盖 Presentation 过滤、label 引用、隐藏/disabled/focus、虚拟控件以及访问名称检查。"},
    {"id": "E04", "title": "完整浏览器 WebRunner 与 DOM 输入适配", "status": "platform_backend_gap",
     "upstream": "eframe WebRunner 在 HTMLCanvasElement 上创建 app，接入 text agent、ResizeObserver、浏览器事件和动画帧；embedded_views 路由下层 DOM 指针输入。完整仓库包含 Web examples/shaders/assets，并非 egui 单 crate 的一个 feature 声明。",
     "apex": "HostDriver 已有 WebCanvas host kind、外部 tick/input 和 software pixels；实际内部是 HeadlessWindow/ViewHost，像素暴露给调用方，CLI TargetPlatform 仍是桌面打包目标。该适配层不构成浏览器运行器、DOM/IME/clipboard/a11y、GPU Canvas renderer 和 wasm 发布工具链的完成证据。",
     "remaining": "实现并打包浏览器宿主、Canvas GPU/软件呈现、输入/IME/clipboard、ResizeObserver/DPR、DOM a11y、生命周期与嵌入视图区域；本轮只做 Windows 环境准备，不伪称浏览器或其他 OS 测试已通过。"},
    {"id": "E05", "title": "隐藏窗口的独立 logic wakeup", "status": "lifecycle_contract_gap",
     "upstream": "App::logic 可在隐藏窗口收到 request_repaint 后执行；Context::run_logic 不跑 UI pass、不解释 UI input、不推进动画、不回收控件或改变焦点，只更新窗口状态并输出平台命令。",
     "apex": "已有 FrameRequester 的窗口唤醒和多窗口生命周期；desktop Event::Redraw 遇到 occluded/non-drawable 立即返回，在此次静态快照没有进入 AppEvent::Frame。Window 事件仍可送到 app，因此不是所有隐藏工作都停止，但未提供与 UI 帧分离的被请求 logic 合同。此前普通 visible wakeup 成功不能证明隐藏 logic 等价。",
     "remaining": "补足隐藏时可请求的独立 logic callback 与平台命令，明确保留 focus/输入/动画状态；测试隐藏后后台请求、重复请求、再次显示及窗口销毁。不把单纯 redraw 跳过算成通过。"},
    {"id": "E06", "title": "glyph atlas 脏矩形到真实呈现的连通证据", "status": "integration_and_performance_not_verified",
     "upstream": "TextureAtlas::take_delta 输出 ImageDelta，egui-wgpu Renderer::update_texture 接收并更新纹理，包括 partial delta。",
     "apex": "TextSystem::take_atlas_dirty_rects、Renderer::upload_atlas_dirty_rects 和 TextureCache::upload_dirty_rects 都已实现；后者对 resident shared Mask8 page 规划写入，clean/non-resident 返回 0。选定快照的公开入口存在不等于正常 native frame 已自动消费 dirty rect，也不证明 dedicated RGBA 页的增量行为及实际带宽。",
     "remaining": "确认并连接正常文本帧的 drain/页身份/上传路径；保存真实 GPU 写入字节、首次整页/后续局部 delta、color glyph、非 resident、重建与混合缩放证据，并结合 Windows native 帧率验收。此项不能写成所有 dirty API 缺失。"},
]
corrections = [
    {"id": "C01", "title": "viewport text cache 已存在，不能直接继承旧缺失项",
     "detail": "egui Fonts 按 ViewportKey 保存 GalleyCache。Apex shape_for_viewport 已实现独立 LRU，同时当前 ViewHost 每个 mounted Ui 构造独立 TextSystem。不能仅因 shape_for_viewport 在 runtime 未被调用，推断不同窗口共用同一 cache 并相互驱逐。共享 TextSystem 场景、字体变化和实际命中率还需独立验收。"},
    {"id": "C02", "title": "bounded same-frame convergence 已存在，直接 API 等价尚未验证",
     "detail": "egui Context 的 request_discard/max_passes 显式重跑 immediate UI closure 并记录 discard reason；Apex ViewHost::sync_budgeted_at 已按 callback/time 预算执行 graph flush、reconcile、layout 后新增 virtual-row effects 的同帧收敛。不能声称 Apex 没有预算或多次收敛。显式 discard/output/Response 合同与不同渲染模型的可观察行为需要场景级比较，不能要求复制算法便作完成。"},
]

def write(name, raw):
    path = OUT / name
    assert not path.exists(), f"preserve existing candidate: {name}"
    path.write_bytes(raw.encode() if isinstance(raw, str) else raw)

record = {"created_at_utc": datetime.now(timezone.utc).isoformat(), "repository_commit": inventory["commit"],
    "source_review_sha256": sha256((OUT / "source-review.json").read_bytes()).hexdigest(),
    "apex_git_head_at_review": review["apex_git_head"], "apex_source_is_dirty_snapshot": review["apex_source_is_dirty_snapshot"],
    "groups": groups, "old_rea_corrections": corrections,
    "group_count_is_not_feature_denominator": True, "full_parity": "not_verified",
    "performance": "not_measured_in_this_source_inventory", "upstream_executed": False,
    "cargo_executed": False, "native_executed": False}
write("apex-map.json", json.dumps(record, ensure_ascii=False, indent=2) + "\n")
lines = ["# egui 0.38.0 当前 Apex 源码差距", "", "本表是选定合同的静态定位和后续任务，六组不是全部功能分母，也不是完成率。所有源定位、原始文件 SHA 和片段均在 source-review.json；当时 Apex 是 dirty snapshot，后续语义修改必须使原审阅失效，不能重录哈希冒充旧快照通过。", ""]
for group in groups:
    lines += [f"## {group['id']} — {group['title']}", "", f"状态：`{group['status']}`。", "", "上游：" + group["upstream"], "", "Apex：" + group["apex"], "", "未完成：" + group["remaining"], "", "| 项目 | 原始定位 | 锚点行 |", "| --- | --- | --- |"]
    for site in review["sites"]:
        if site["group"] == group["id"]:
            lines.append(f"| {site['project']} | `{site['path']}` | {site['anchor_line']} |")
    lines.append("")
for item in corrections:
    lines += [f"## {item['id']} — {item['title']}", "", item["detail"], ""]
lines += ["## REA 边界和验收", "", "docs/ui-docs/REA-ATLAS.md 第 08 章已标 0.38.0，但 33 个深读文件和有限模块抽样不等于本次 936 文件全仓身份，也不构成全部 API/feature/平台/宏/生成目标的验收分母。完整仓库另有 eframe、egui-wgpu/glow/winit、epaint、测试 Harness、示例、Web、shader、字体与 CI/build/generation 来源。", "", "本阶段没有运行上游、Cargo、native 或 frame benchmark。Windows 性能遵从根代理的独立验收；120/144/165/180 Hz 的连续两个提交间隔超过 1000/目标 Hz 即失败，物理显示与原生提交分开记录。九框架与全部组件生态的完整覆盖仍未证实，连续完整复检 streak 仍是 0/3。", ""]
write("gaps.md", "\n".join(lines))
write("README.md", f"""# egui 0.38.0 全仓固定来源候选

仅 target/reference 候选，未改生产、正式 scripts/evidence、Cargo 或 Git 提交。完整功能分母未建立，源码身份成功不代表功能或性能通过。

## 固定身份

- 官方仓库：emilk/egui；标签 `0.38.0`（无 v），release 465087616，2026-12-01T16:52:42Z，非 draft/prerelease。
- 标签 commit：`{inventory['commit']}`；annotated tag `661c50d83de6d5aa5a6fb87225d4f9a52c5a37a1`；root tree `{inventory['git_tree']}`。
- 官方完整 ZIP：{inventory['archive_bytes']:,} B，SHA256 `{inventory['archive_sha256']}`。
- 全仓 {inventory['file_count']} blobs / {inventory['tree_object_count']} tree objects / {inventory['source_bytes']:,} B / {inventory['rust_file_count']} Rust。所有树对象按 Git SHA1 核验，从 root 重建递归树；全部 ZIP member 逐 blob 与官方 Git 对照，不以 crate 子集替代全仓。
- source-manifest SHA256 `{inventory['manifest_sha256']}`；公开 API 词法候选 SHA256 `{inventory['candidate_sha256']}`。候选不展开宏、解析 cfg/reexport reachability 或判定功能，数量不是全部功能分母。
- 50 Cargo.toml 均静态解析，workspace/feature/target-dependencies/lib/bin/example/test/bench/build 来源保留于 features-and-targets.json。4 WGSL、2 GLSL、267 PNG、6 TTF，以及 Web/example/test/tool/CI/build/generation 路径全部保留；没有生成或执行上游目标。许可以已核身份的 LICENSE-MIT、LICENSE-APACHE 及各文件声明为准。

## 单独的发布 crate

已冻结 registry egui 0.38.0：{crate['archive_bytes']:,} B，SHA256 `{crate['archive_sha256']}`，152 regular files / {crate['source_bytes']:,} B。
其 .cargo_vcs_info.json 固定源 commit `{crate['source_commit']}`（path_in_vcs=crates/egui），与仓库标签 commit 不同。官方 release commit 的 raw parent 指向该发布源 commit，这只说明父子关系，不能推断仓库与 crate 行为/文件等价。package conformance 与 whole-framework conformance 分开保留。

## 可复核范围

source-review.json：{len(review['source_files'])} 原文件 / {len(review['sites'])} 唯一定位；Apex HEAD `{review['apex_git_head']}`，dirty snapshot=true；SHA256 `{record['source_review_sha256']}`。其中 Apex 原字节保存于 apex-source-snapshot，官方源来自完整固定 ZIP。raw SHA 与 canonical LF SHA 均保存，仅 Git checkout CRLF 差异可兼容，任何语义变化使审阅自然失效，不重采样旧日志。
apex-map.json/gaps.md 给出六组真实合同差距/待验收，以及旧 REA 的 cache、dirty atlas、软件 Callback、query、bounded convergence 纠正；六组不是全功能清单。

在 D:/apex 离线运行（默认只读、不联网、不调用 Cargo）：

```powershell
python -B target/reference/egui-inventory-proposed/audit-egui.py
python -B target/reference/egui-inventory-proposed/audit-egui-library.py
python -B target/reference/egui-inventory-proposed/audit-egui-review.py
python -B target/reference/egui-inventory-proposed/audit-egui-artifacts.py
```

前三项原始默认 stdout/stderr 和 exit0 已保存 checks/verification.json；initial review --write 原始流另存，不能再次运行 record-checks.py。--write 只允许首次创建，不覆盖现有快照/锁。ZIP/bare Git/完整源保留 target cache，不纳入拟提交原始 artifact。artifact lock 只排除自身及其三份最终验证流/记录；新增 helper 必须放新 integration 目录，不能扩展原候选锁成员后重写锁。

## 准备错误原样说明

首次 freeze 准备曾因模板残留 `eguiui/egui` repo assertion exit1，在任何网络/raw freeze 写入之前终止。实际取得来源的 Git fetch 和 codeload URL 都是 emilk/egui+固定 commit。取得后 repository-tree-identity.json 描述字符串仍残留 repo/tag；该原字节未覆写，明确更正另存 repository-tree-identity-corrected.json 并记录原 SHA256 `2494b3d857fb21f32564659da702fcafbce3c4afa09485cc1318e1045bf90cc2`，原 commit/tree/listing/bundle/读命令不变。
prepare-review.py 初次读取 Unicode 源文件用了 Windows 默认 GBK，exit1，尚未创建 review/snapshot；改为显式 UTF-8 后 41 anchors 全部唯一，首次 review 和默认复核成功。两次准备失败的原 subprocess streams 当时未持久化，preparation-incidents.json 只保存真实摘要，不伪造“原始失败日志”。REST 获取本次返回 200，原 response/headers 已保留。

此候选未执行上游或宏/脚本/例子、未编译 Apex、未运行 Windows native 或帧率测试，不宣称全功能/全平台/性能达标。整体验收仍未完成，streak=0/3。
""")
write("preparation-incidents.json", json.dumps({"incidents": [
    {"operation": "initial acquire-egui freeze preparation", "exit_code": 1,
     "cause": "copied template repo assertion expected eguiui/egui; aborted before network/raw metadata writes",
     "original_stdout_stderr_persisted": False,
     "correction": "official URLs fixed before actual acquisition; original descriptor retained and explicit correction saved"},
    {"operation": "post-acquisition descriptor static review", "original_descriptor_sha256": "2494b3d857fb21f32564659da702fcafbce3c4afa09485cc1318e1045bf90cc2",
     "cause": "repository/tag descriptive strings still eguiui/egui and v0.38.0; actual fetch/codeload identities correct",
     "original_descriptor_preserved": True, "correction_record": "repository-tree-identity-corrected.json"},
    {"operation": "initial prepare-review source-anchor preparation", "exit_code": 1,
     "cause": "UnicodeDecodeError from Windows GBK default read_text, no review/snapshot created",
     "original_stdout_stderr_persisted": False,
     "correction": "explicit UTF-8 file reading; 41 unique anchors validated before first immutable capture"}],
    "raw_failure_streams_not_reconstructed": True, "full_parity": "not_verified"}, ensure_ascii=False, indent=2) + "\n")
print(json.dumps({"groups": len(groups), "old_rea_corrections": len(corrections), "review_files": len(review["source_files"]), "full_parity": "not_verified"}))
