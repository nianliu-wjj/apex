"""Create first target-only evidence texts from verified actual Fluent-Qt data."""
from hashlib import sha256
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
OUT = Path(__file__).resolve().parent
SOURCE = OUT / "repository-source/Fluent-Qt-33ab5725a2dfbf78f75971d55b6495f8491afd5c"
metadata = json.loads((OUT / "repository-metadata.json").read_bytes())
review = json.loads((OUT / "source-review.json").read_bytes())
declared = json.loads((OUT / "official-declared-contracts.json").read_bytes())
assert metadata["repository"] == "calvinhxx/Fluent-Qt" and metadata["version"] == "1.13.2"
assert not (OUT / "artifact-lock.json").exists(), "finish all files before first immutable lock"


def save(name, raw):
    destination = (OUT / name).resolve()
    assert destination.is_relative_to(OUT) and not destination.is_symlink()
    if destination.exists():
        assert destination.read_bytes() == raw, "never refresh previously saved evidence"
    else:
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_bytes(raw)


def save_json(name, value):
    save(name, (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode())


texts = {
    "F01": ("QML 会话、上下文与 GPU 纹理宿主", "implementation_incomplete",
        "冻结上游包含调用者所有权、应用级 graphics API、activate/deactivate/reload、context object、纹理字节预算/失效/释放及真实输入转发合同。Apex NativeChild/ViewHost 提供原生子视图宿主，审阅范围内没有 QML 页面解释或对应会话/纹理运行时；WebView2 不能自动算作这些行为完成。旧 13 个 QML 排除不继承。"),
    "F02": ("Win11 Snap 原生消息与标题栏行为", "implementation_incomplete",
        "Apex 已有 TitleBarHitRegion 及 physical/logical 几何分类；当前 WindowOptions/winit event 路径未接入该模型的 WM_NCHITTEST/HTMAXBUTTON 非客户区转发、捕获/取消与可用性规则。几何单测不证明系统 Snap flyout。Windows 原生行为仍需独立验收。"),
    "F03": ("七元组材质回退与真实应用语义", "implementation_incomplete",
        "Apex 已有 SurfaceContract 和透明清除守卫，但 resolve_surface_contract 失败/不支持路径将 effective_effect 置为 None，Solid/None 分支 platform_applied=true。冻结上游 Window::paintedFallbackState 保留请求 Mica/Acrylic，标记 PaintedMaterial/Emulated/PaintedOpaque；默认 platformApplied=false，只在实际透明 apply 成功后标记。还需真实 DWM/Cocoa/X11 能力、绘制回退和原生材质切换提交边界；本阶段只定位，不修改生产。"),
    "F04": ("全局运动策略的现有实现与接入验收", "integration_unverified",
        "Apex MotionPolicy 已有 Full/Reduced/Disabled 和 50ms 短过渡策略，AnimationScheduler 已使用 policy；Ui 的 reduced-motion 偏好已暂停可见粒子。不能把运动策略或粒子整体重报为缺失。上游应用级 modeChanged、localAnimationEnabled 优先级及所有持续/过渡控件在运行时切换策略的统一传播仍需逐行为清点和 Windows 验证。"),
    "F05": ("TabView 完整交互与逻辑无障碍项目", "implementation_incomplete",
        "Apex TabsModel/pivot 已有选中、禁用与键盘导航，AccessKit 已映射 Tab/TabPanel 并提供 Alert/Status live 属性，LiveRegionQueue 也存在。当前 TabsModel 仅保存 tabs/active，缺上游单项 closable/accessibility name、add/close/move 请求、拖拽重排、宽度/close overlay/overflow 模式与对应逻辑 child actions。已有 live 支持和基础 tabs 不重复标为全缺失。"),
    "F06": ("显式绑定 API 与设计器/生成器生态", "implementation_incomplete",
        "官方显式 api-manifest、wheel matrix、component catalogs、onboarding blocks/starters、Qt Designer 路径已按原字节保存。Apex 插件能力与打包器是已有基础，但审阅范围内尚无这些声明的 Python/原生对象方法和 form descriptor 的功能等价验收；语言名或词法名称本身不是完成证据。需要把实际声明逐条映射到 Apex 可调用行为，区分可复用能力与未实现互操作。"),
    "F07": ("浏览器/平台宿主的实际运行边界", "implementation_incomplete",
        "冻结上游包含 opt-in WebAssembly 实际 host、显示窗口/寿命、真实浏览器输入与 smoke 合同。Apex HostDriver 有 WebCanvas/Android 等宿主模式及内存像素输出，不能以该模型宣称真实 DOM/浏览器/移动端运行完成。本轮只允许 Windows 实测，macOS/Linux 开发支持保持；其他系统测试延期不自动排除功能。"),
    "REA": ("旧 REA 图集与本次固定版本边界", "navigation_only",
        "REA-ATLAS 的 Fluent-QT 章节是 1.13.0，旧 COVERAGE-FLUENTQT 的 278 行及 13 个 QML 排除不能当作本次 1.13.2 全功能分母、通过率或验收范围。显式官方 catalogs/声明提供复核导航，仍需人审完整行为分母。"),
}
groups = [{"id": group, "title": text[0], "status": text[1], "assessment": text[2],
    "source_locations": [site for site in review["sites"] if site["group"] == group]}
    for group, text in texts.items()]
assert sum(len(group["source_locations"]) for group in groups) == len(review["sites"])
gaps = {"repository": metadata["repository"], "version": metadata["version"], "commit": metadata["commit"],
    "source_review_sha256": sha256((OUT / "source-review.json").read_bytes()).hexdigest(),
    "source_snapshot_file_count": sum(row["project"] == "apex" for row in review["source_files"]),
    "groups": groups, "source_subset_exclusions": [], "old_13_qml_exclusions_inherited": False,
    "selected_gaps_are_not_a_complete_functional_denominator": True,
    "functional_denominator": "not_established", "full_parity": "not_verified", "performance": "not_measured"}
save_json("gaps.json", gaps)
license_paths = [path.relative_to(SOURCE).as_posix() for path in SOURCE.rglob("*")
    if path.is_file() and "license" in path.name.lower()]
licenses = []
for name in sorted(license_paths):
    raw = (SOURCE / name).read_bytes()
    archived = "official-license-sources/" + name
    save(archived, raw)
    licenses.append({"path": name, "archived_raw_path": archived, "bytes": len(raw), "sha256": sha256(raw).hexdigest(),
        "license_text_preserved_no_automatic_legal_conclusion": True})
save_json("license-evidence.json", {"project_root_license": "LICENSE", "declared_project_license": "MIT",
    "sources": licenses, "source_count": len(licenses)})
identity_names = ["repository-audit-inputs.json", "repository-manifest.sha256", "repository-git-blobs.tsv", "public-api-candidates.tsv",
    "repository-metadata.json", "documentation-contract-navigation.json", "build-domain-navigation.json", "official-declared-contracts.json",
    "source-review.json", "frozen-version-identity.json", "repository-tree-identity.json", "archive-receipt.json",
    "source-navigation.py", "audit-fluent-qt.py", "audit-fluent-qt-docs.py", "audit-fluent-qt-contracts.py",
    "audit-fluent-qt-review.py", "audit-fluent-qt-artifacts.py"]
inventory = {"repository": metadata["repository"], "version": metadata["version"], "tag": metadata["tag"],
    "commit": metadata["commit"], "git_tree": metadata["tree"], "repository_file_count": metadata["repository_file_count"],
    "repository_source_bytes": metadata["repository_uncompressed_bytes"], "tree_object_count": metadata["git_tree_object_count"],
    "archive_bytes": metadata["archive_bytes"], "archive_sha256": metadata["archive_sha256"],
    "public_api_candidate_count": metadata["public_api_candidate_count"], "candidate_count_not_functional_denominator": True,
    "source_classification_counts": metadata["source_classification_counts"], "markdown_count": metadata["markdown_count"],
    "markdown_template_count": metadata["markdown_template_count"], "cmake_file_count": metadata["cmake_file_count"],
    "cargo_manifest_count": metadata["cargo_manifest_count"], "package_manifest_count": metadata["package_manifest_count"],
    "qml_source_count": metadata["qml_source_count"], "qt_xml_count": metadata["qt_xml_count"],
    "declared_contract_source_count": declared["source_count"], "declared_contract_source_bytes": sum(row["bytes"] for row in declared["sources"]),
    "source_review_file_count": len(review["source_files"]), "source_review_site_count": len(review["sites"]),
    "apex_snapshot_file_count": gaps["source_snapshot_file_count"], "apex_git_head_at_capture": review["apex_git_head"],
    "apex_source_is_dirty_snapshot": review["apex_source_is_dirty_snapshot"],
    "artifact_identities": {name: {"bytes": len((OUT / name).read_bytes()), "sha256": sha256((OUT / name).read_bytes()).hexdigest()} for name in identity_names},
    "source_subset_exclusions": [], "old_rea_version": "1.13.0", "old_13_qml_exclusions_inherited": False,
    "functional_denominator": "not_established", "full_parity": "not_verified", "performance": "not_measured",
    "upstream_executed": False, "cargo_executed": False, "native_executed": False}
save_json("inventory.json", inventory)
save_json("exploration-history.json", {"web_tool_requests": [
    {"url": "https://github.com/calvinhxx/Fluent-Qt/tree/33ab5725a2dfbf78f75971d55b6495f8491afd5c", "tool": "web.run.open", "reported_content": "", "http_status_observed": False},
    {"url": "https://github.com/calvinhxx/Fluent-Qt", "tool": "web.run.open", "reported_content": "", "http_status_observed": False}],
    "web_tool_content_was_insufficient": True, "authoritative_identity": "retained official release JSON/tag list plus raw official Git objects and complete codeload archive",
    "manual_exploratory_failures": [
        {"description": "Some old guessed Apex/FluentQt document paths returned not found; existing implementation searches used actual rg --files paths", "original_shell_stream_not_persisted": True},
        {"description": "Exploratory JSON shape summary assumed dict for playground root; AttributeError list.items; corrected to preserve dict/list shapes", "original_shell_stream_not_persisted": True}],
    "scanner_failed_runs": [{"name": "review-preparation", "original_streams": "checks/review-preparation.*", "original_script": "historical-scripts/prepare-review-first-failed.py", "cause": "Nested optional_modules repeated classes anchors; changed to unique api_version source locator", "fixed_log": "checks/review-preparation-corrected.*"}],
    "original_failed_streams_never_refreshed": True, "upstream_executed": False})
readme = f'''# Fluent-Qt 1.13.2 全仓候选身份与差距审阅

本目录仅保存 `calvinhxx/Fluent-Qt` 的固定全仓身份和复核导航，不能证明 Apex 全功能或性能达标。用户当前要求的完整 QML 范围保留，旧台账 13 项排除不继承。

固定版本由 `evidence/parity/framework-versions-2026-12-11.json` 的官方 release/tag 原始输入确认：`v1.13.2`，release 473741295，2026-12-08T13:00:11Z 发布，annotated tag `908e001616696405e215fcc1bc336433c1cfa1f5` → commit `{metadata['commit']}`，Git tree `{metadata['tree']}`。tag、commit 和全部 {metadata['git_tree_object_count']} 个递归 tree 对象的 Git SHA1 均核验；ZIP 每个 blob 对照完整树，{metadata['repository_file_count']}/{metadata['repository_file_count']}，无 submodule。

完整 ZIP {metadata['archive_bytes']:,} B / SHA256 `{metadata['archive_sha256']}`；全仓解压字节 {metadata['repository_uncompressed_bytes']:,} B；manifest SHA256 `{inventory['artifact_identities']['repository-manifest.sha256']['sha256']}`。`repository-metadata.json` 保存实际语言、模板、平台、Qt XML/QML、CMake、npm、Python、着色器、示例、测试、vendor 全范围导航。计数由实际文件数组派生，含生成模板：66 CMake、1 npm、0 Cargo、12 QML、19 Qt XML、173 Markdown + 6 Markdown 模板。43,653 条 C++/Python/QML 等词法候选含 private/internal/tests/generated，不是公开 API 或功能分母。

另保存 12 份官方显式清单原字节，共 1,954,231 B：Python API manifest（131 classes/13 enums/27 functions，methods/optional_modules 为独立嵌套域）、104 component/186 public-header API catalog、104 component/130 route AI catalog、104 component accessibility inventory、103 playground entries、wheel/设计器/生成器/策略 schemas。不同清单领域重叠，不能相加充当“全部功能”。参见 `official-declared-contracts.json` 与 `official-contract-sources/`；许可证原字节见 `license-evidence.json`。

`source-review.json` 记录 {len(review['source_files'])} 个源文件、{len(review['sites'])} 处语义定位与 {gaps['source_snapshot_file_count']} 份 Apex raw 快照，capture HEAD `{review['apex_git_head']}`，dirty snapshot。仅 Git checkout 的 CRLF 差异可在 canonical LF 字节完全相同时接受；真实语义变化令旧审阅失效，禁止换成当前源码刷新旧成功日志。`gaps.json` / `apex-map.md` 保存七项选定行为域及旧 REA 边界，不能当作完整分母。

可复跑的默认命令只读、离线、不写缓存或重新采样，不运行上游 CMake/Qt/QML/Python/宏/生成器/构建/例子：

```powershell
python -B target/reference/fluent-qt-inventory-proposed/audit-fluent-qt.py
python -B target/reference/fluent-qt-inventory-proposed/audit-fluent-qt-docs.py
python -B target/reference/fluent-qt-inventory-proposed/audit-fluent-qt-contracts.py
python -B target/reference/fluent-qt-inventory-proposed/audit-fluent-qt-review.py
python -B target/reference/fluent-qt-inventory-proposed/audit-fluent-qt-artifacts.py
```

首次输出只能由显式 `--write` 创建，惰性源码物化还需 `--extract`；原始 log、失败与脚本字节均保留。whole/docs/contracts/review 首次成功和默认 stdout 逐字节相同，见 `checks/readonly-bytecmp.json`。审阅 preparation 首轮因 API manifest 嵌套五个 classes locator 不唯一 exit 1，原脚本与 366 B stderr 保留；使用唯一 api_version locator 后 exit 0。网页工具两次未返回内容，不能据此报告 HTTP 状态；实际身份由保存的官方 release/tag/Git/codeload raw 验证。探索性旧路径/JSON 根形状错误有明确历史记录，没有伪造当时未保存的 raw streams。

`artifact-lock.json` 首次生成后固定 exact membership（ZIP/source/bare Git 和六个 artifact self-log 路径明确排除），默认读取锁定成员，新增 helper 会失败；集成 helper 必须放 `target/reference/fluent-qt-formal-integration/`。最终 lock SHA 与成员数由 artifact stdout 提供，不回写本 README。正式集成建议保留本候选原字节到 `original-candidate`，五个审计脚本分别调整 formal OUT 与固定 target CACHE，源快照不重采样，增加 formal lock 与实际 Git index/HEAD blob 校验；原始字节用局部 `-text` 属性，正式 scripts/docs LF。

本阶段无生产修改、Cargo/native/其他平台测试或性能采样；性能、完整行为分母及跨系统验收未完成，连续完整达标复检仍为 0/3。
'''
save("README.md", readme.encode())
lines = ["# Apex 实际行为差距与已有能力\n\n", "以下是选定语义审阅，不是全部功能分母。源码身份、公开声明、实现、Windows 行为和实际性能分别保留边界。\n\n"]
for group in groups:
    lines.append("## " + group["id"] + " — " + group["title"] + "\n\n" + group["assessment"] + "\n\n")
    lines.append("定位：" + "；".join("`" + site["project"] + ":" + site["path"] + ":" + str(site["anchor_line"]) + "`" for site in group["source_locations"]) + "。\n\n")
save("apex-map.md", "".join(lines).encode())
print(json.dumps({"inventory_sha256": sha256((OUT / "inventory.json").read_bytes()).hexdigest(),
    "gaps_sha256": sha256((OUT / "gaps.json").read_bytes()).hexdigest(), "source_review_sha256": gaps["source_review_sha256"],
    "source_files": len(review["source_files"]), "source_sites": len(review["sites"]),
    "apex_snapshots": gaps["source_snapshot_file_count"], "license_sources": len(licenses),
    "functional_denominator": "not_established", "full_parity": "not_verified"}, indent=2))
