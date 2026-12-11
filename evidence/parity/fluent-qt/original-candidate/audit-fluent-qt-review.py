"""Validate UPSTREAM/Apex source locations offline; --write creates an immutable review snapshot.

This validates source identity and navigation only. It does not execute or certify
UPSTREAM/Apex behavior, tests, native backends, security mechanisms or frame rates.
"""
import argparse
from datetime import datetime, timezone
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess

assert __debug__, "do not disable validation with -O"
ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "target/reference/fluent-qt-inventory-proposed"
assert Path(__file__).resolve() == OUT / "audit-fluent-qt-review.py"
COMMIT = "33ab5725a2dfbf78f75971d55b6495f8491afd5c"
UPSTREAM = OUT / "repository-source" / f"Fluent-Qt-{COMMIT}"
SNAPSHOT = OUT / "apex-source-snapshot"
REVIEW = OUT / "source-review.json"
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--write", action="store_true", help="create first immutable snapshot; never refresh a stale review")
args = parser.parse_args()

SITES = [('F01', 'fluent-qt', 'docs/architecture/qml-bridge.md', '## Application setup', 0, 76), ('F01', 'fluent-qt', 'src/components/qmlbridge/QmlSession.h', 'class QmlSession', 4, 57), ('F01', 'fluent-qt', 'src/components/qmlbridge/QmlView.h', 'bool setContextObject(', 6, 53), ('F01', 'apex', 'crates/apex-runtime/src/native_view.rs', 'pub trait NativeChild {', 4, 32), ('F01', 'apex', 'crates/apex-runtime/src/view.rs', 'pub struct ViewHost {', 5, 61), ('F02', 'fluent-qt', 'docs/architecture/window-chrome.md', '## Native maximize-button integration', 0, 35), ('F02', 'fluent-qt', 'src/compatibility/platform/WindowChromeCompat_win.cpp', 'int toNativeHitTest(', 5, 62), ('F02', 'fluent-qt', 'src/compatibility/platform/WindowChromeCompat_win.cpp', '// Forward HTMAXBUTTON input to the Qt maximize button', 0, 145), ('F02', 'apex', 'crates/apex-platform/src/chrome.rs', 'pub struct TitleBarHitRegion {', 5, 86), ('F02', 'apex', 'crates/apex-platform/src/window.rs', 'pub(crate) fn attributes(&self)', 3, 29), ('F02', 'apex', 'crates/apex-platform/src/desktop.rs', 'fn window_event(', 3, 32), ('F03', 'fluent-qt', 'docs/architecture/window-chrome.md', '## Typed backdrop state', 0, 70), ('F03', 'fluent-qt', 'src/components/windowing/Window.cpp', 'BackdropState Window::paintedFallbackState(', 2, 24), ('F03', 'fluent-qt', 'src/components/windowing/Window.cpp', 'void Window::resolveBackdropState(', 2, 46), ('F03', 'fluent-qt', 'src/compatibility/WindowBackdropTypes.h', 'struct BackdropState {', 7, 17), ('F03', 'apex', 'crates/apex-platform/src/chrome.rs', 'pub fn resolve_surface_contract(', 4, 63), ('F03', 'apex', 'crates/apex-platform/src/chrome.rs', 'reason: String::from("solid opaque requested")', 8, 5), ('F03', 'apex', 'crates/apex-platform/src/window.rs', 'pub const fn with_style(', 4, 12), ('F04', 'fluent-qt', 'src/components/foundation/MotionPolicy.h', 'class MotionPolicy final', 12, 68), ('F04', 'fluent-qt', 'src/components/foundation/MotionPolicy.cpp', 'void MotionPolicy::setMode(', 3, 40), ('F04', 'apex', 'crates/apex-runtime/src/motion.rs', 'pub struct MotionPolicy {', 5, 85), ('F04', 'apex', 'crates/apex-runtime/src/motion.rs', 'pub fn new(policy: MotionPolicy)', 5, 44), ('F04', 'apex', 'crates/apex-components/src/config.rs', 'pub const fn reduced_motion(&self)', 5, 10), ('F04', 'apex', 'crates/apex-components/src/widgets/particle_system.rs', 'if !self.preferences.reduced_motion()', 10, 20), ('F05', 'fluent-qt', 'docs/development/accessibility-contract.md', '## Logical navigation items', 0, 30), ('F05', 'fluent-qt', 'src/components/navigation/TabView.h', 'struct TabViewItem {', 4, 42), ('F05', 'fluent-qt', 'src/components/navigation/TabView.h', 'class TabStrip : public QWidget', 5, 93), ('F05', 'apex', 'crates/apex-components/src/widgets/inputs.rs', 'pub struct TabsModel {', 4, 74), ('F05', 'apex', 'crates/apex-components/src/widgets/navigation.rs', 'pub fn pivot(', 4, 76), ('F05', 'apex', 'crates/apex-runtime/src/accessibility.rs', 'Role::Tab => AccessRole::Tab', 6, 17), ('F05', 'apex', 'crates/apex-runtime/src/accessibility.rs', 'node.set_live(if role', 4, 12), ('F05', 'apex', 'crates/apex-runtime/src/a11y_peer.rs', 'pub struct LiveRegionQueue {', 4, 51), ('F06', 'fluent-qt', 'bindings/pyside6/README.md', '## Compatibility boundary', 0, 30), ('F06', 'fluent-qt', 'bindings/pyside6/api-manifest.json', '"api_version": "1.13",', 1, 28), ('F06', 'apex', 'crates/apex-app/src/plugin.rs', 'pub enum PluginCapability {', 4, 42), ('F06', 'apex', 'crates/apex-cli/src/packager.rs', 'pub fn package_app(config:', 4, 54), ('F07', 'fluent-qt', 'docs/development/webassembly-workflow.md', '## Consumer contract', 0, 47), ('F07', 'fluent-qt', 'docs/development/webassembly-workflow.md', '## Browser smoke', 0, 33), ('F07', 'apex', 'crates/apex-app/src/host_driver.rs', 'pub struct HostDriver {', 4, 64), ('F07', 'apex', 'crates/apex-app/src/host_driver.rs', 'pub fn pixels(&self)', 4, 15), ('REA', 'apex', 'docs/ui-docs/REA-ATLAS.md', '# 01. Fluent-QT', 0, 111)]


def canonical(raw):
    return raw.replace(b"\r\n", b"\n")


def digest(raw):
    return {"bytes": len(raw), "sha256": sha256(raw).hexdigest(), "canonical_lf_sha256": sha256(canonical(raw)).hexdigest()}


if args.write:
    assert not REVIEW.exists(), "do not refresh/overwrite an archived source review"
    head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT).decode().strip()
    status = subprocess.check_output(["git", "status", "--porcelain=v1", "--untracked-files=no"], cwd=ROOT).decode()
    files, sites, snapshot_bytes = {}, [], {}
    for group, project, relative, anchor, before, after in SITES:
        root = UPSTREAM if project == "fluent-qt" else ROOT
        path = (root / relative).resolve()
        assert path.is_relative_to(root) and not path.is_symlink()
        key = project + ":" + relative
        raw = path.read_bytes()
        if key in files:
            assert files[key]["sha256"] == sha256(raw).hexdigest(), "source changed while capturing"
        files[key] = {"project": project, "path": relative, **digest(raw)}
        lines = canonical(raw).decode("utf-8").splitlines(keepends=True)
        matches = [index for index, line in enumerate(lines) if anchor in line]
        assert len(matches) == 1, (key, anchor, matches)
        start, end = max(0, matches[0] - before), min(len(lines), matches[0] + after + 1)
        excerpt = "".join(lines[start:end])
        sites.append({"group": group, "project": project, "path": relative, "anchor": anchor,
            "anchor_line": matches[0] + 1, "start_line": start + 1, "end_line": end,
            "excerpt_canonical_lf_sha256": sha256(excerpt.encode()).hexdigest(), "excerpt": excerpt})
        if project == "apex":
            snapshot_bytes[relative] = raw
    for relative, raw in snapshot_bytes.items():
        assert (ROOT / relative).read_bytes() == raw, "Apex source changed during capture"
    assert subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT).decode().strip() == head
    record = {"created_at_utc": datetime.now(timezone.utc).isoformat(), "fluent_qt_commit": COMMIT,
        "fluent_qt_source_manifest_sha256": "fc297a893e28f323fbb484348e34880df0ac3114b6c4ad704746bea638469db0",
        "apex_git_head": head, "apex_source_is_dirty_snapshot": bool(status),
        "apex_git_status_at_capture": status, "source_files": list(files.values()), "sites": sites,
        "status": "source_identity_and_locations_reviewed_not_behavior_tested", "full_parity": "not_verified",
        "source_identity_policy": "raw SHA256 recorded; a Git checkout-only CRLF difference is accepted only if canonical LF bytes are identical; semantic changes make this immutable review stale",
        "upstream_executed": False, "cargo_executed": False, "native_executed": False}
    for relative, raw in snapshot_bytes.items():
        destination = (SNAPSHOT / relative).resolve()
        assert destination.is_relative_to(SNAPSHOT) and not destination.is_symlink()
        destination.parent.mkdir(parents=True, exist_ok=True)
        assert not destination.exists(), "immutable snapshot destination already exists"
        destination.write_bytes(raw)
    REVIEW.write_bytes((json.dumps(record, ensure_ascii=False, indent=2) + "\n").encode())
record = json.loads(REVIEW.read_bytes())
assert record["fluent_qt_commit"] == COMMIT and record["full_parity"] == "not_verified"
assert sha256((OUT / "repository-manifest.sha256").read_bytes()).hexdigest() == record["fluent_qt_source_manifest_sha256"]
raw_differences = []
for entry in record["source_files"]:
    root = UPSTREAM if entry["project"] == "fluent-qt" else ROOT
    current = (root / entry["path"]).read_bytes()
    assert sha256(canonical(current)).hexdigest() == entry["canonical_lf_sha256"], f"semantic source review stale: {entry['project']}:{entry['path']}"
    if sha256(current).hexdigest() != entry["sha256"]:
        assert entry["project"] == "apex", "official UPSTREAM source raw bytes changed"
        raw_differences.append(entry["path"])
    if entry["project"] == "apex":
        saved = (SNAPSHOT / entry["path"]).read_bytes()
        assert digest(saved) == {key: entry[key] for key in ("bytes", "sha256", "canonical_lf_sha256")}
        assert canonical(saved) == canonical(current)
for site in record["sites"]:
    root = UPSTREAM if site["project"] == "fluent-qt" else ROOT
    lines = canonical((root / site["path"]).read_bytes()).decode().splitlines(keepends=True)
    assert site["anchor"] in lines[site["anchor_line"] - 1]
    excerpt = "".join(lines[site["start_line"] - 1:site["end_line"]])
    assert excerpt == site["excerpt"]
    assert sha256(excerpt.encode()).hexdigest() == site["excerpt_canonical_lf_sha256"]
print(json.dumps({"status": record["status"], "source_file_count": len(record["source_files"]),
    "source_site_count": len(record["sites"]), "apex_git_head_at_capture": record["apex_git_head"],
    "apex_source_is_dirty_snapshot": record["apex_source_is_dirty_snapshot"],
    "canonical_only_checkout_differences": raw_differences,
    "source_review_sha256": sha256(REVIEW.read_bytes()).hexdigest(), "full_parity": "not_verified"}, indent=2))
