"""Validate VIVA/Apex source locations offline; --write creates an immutable review snapshot.

This validates source identity and navigation only. It does not execute or certify
VIVA/Apex behavior, tests, native backends, security mechanisms or frame rates.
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
OUT = ROOT / "target/reference/viva-inventory-proposed"
assert Path(__file__).resolve() == OUT / "audit-viva-review.py"
COMMIT = "92ab4d138411f2c306450e58c820b96bfad12473"
VIVA = OUT / "repository-source" / f"viva-{COMMIT}"
SNAPSHOT = OUT / "apex-source-snapshot"
REVIEW = OUT / "source-review.json"
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--write", action="store_true", help="create first immutable snapshot; never refresh a stale review")
args = parser.parse_args()

SITES = [
    ("V01", "viva", "components/dock.go", "func Dock(bounds gfx.Rect", 22, 42),
    ("V01", "viva", "components/dock.go", "func DockDropAt(bounds gfx.Rect", 5, 14),
    ("V01", "viva", "components/dock.go", "func DockPreview(bounds gfx.Rect", 2, 20),
    ("V01", "apex", "crates/apex-components/src/datagrid.rs", "pub struct DockWorkspace {", 2, 43),
    ("V01", "apex", "crates/apex-components/src/widgets/views_v2.rs", "pub struct DockView {", 2, 45),
    ("V02", "viva", "base/table.go", "type TableState struct {", 4, 24),
    ("V02", "viva", "base/table.go", "func (s *TableState) SortBy(column int)", 6, 30),
    ("V02", "viva", "base/table.go", "func (s *TableState) Key(event gfx.KeyEvent)", 11, 32),
    ("V02", "viva", "base/table_check.go", "func (t *TableDecl) ToggleRow", 5, 32),
    ("V02", "viva", "ui/table_paint.go", "func paintTableHeaderRow", 2, 61),
    ("V02", "apex", "crates/apex-components/src/datagrid.rs", "pub struct DataGridModel<K, R> {", 4, 23),
    ("V02", "apex", "crates/apex-components/src/widgets/views_v2.rs", "pub struct DataGridView<K, R> {", 4, 55),
    ("V02", "apex", "crates/apex-components/src/table.rs", "pub struct TableQuery<'a> {", 3, 51),
    ("V02", "apex", "crates/apex-runtime/src/accessibility.rs", "pub fn perform(&self, ui: &mut Ui", 4, 35),
    ("V02", "apex", "crates/apex-runtime/src/a11y_peer.rs", "pub struct SelectionPattern {", 3, 35),
    ("V03", "viva", "internal/devreload/dev.go", "func Run(ctx context.Context, options Options)", 5, 48),
    ("V03", "viva", "internal/devreload/supervisor.go", "func (value *supervisor) swap(candidate *workerProcess)", 2, 50),
    ("V03", "viva", "internal/devreload/supervisor.go", "func compatibleWindow(current, next", 2, 16),
    ("V03", "apex", "crates/apex-runtime/src/hotswap.rs", "pub trait HotSwapModule {", 2, 28),
    ("V03", "apex", "crates/apex-runtime/src/hotswap.rs", "pub fn swap(", 8, 34),
    ("V03", "apex", "crates/apex-cli/src/dev_reload.rs", "pub struct SnapshotSession {", 2, 32),
    ("V03", "apex", "crates/apex-cli/src/cli.rs", "pub enum Command {", 2, 52),
    ("V04", "viva", "internal/platform/web/render_gl_js.go", "func newGLRenderer(runtime *runtime", 2, 42),
    ("V04", "viva", "internal/platform/web/render_warp_js.go", "func (runtime *runtime) drawWarpedLabel", 2, 35),
    ("V04", "viva", "internal/platform/web/accessibility_js.go", "func newAccessibilityMirror", 3, 45),
    ("V04", "apex", "crates/apex-app/src/host_driver.rs", "pub struct HostDriver {", 3, 46),
    ("V04", "apex", "crates/apex-app/src/host_driver.rs", "pub fn pixels(&self)", 4, 5),
    ("V04", "apex", "crates/apex-cli/src/packager.rs", "pub enum TargetPlatform {", 3, 25),
    ("V05", "viva", "app/secret.go", "ErrSecretStoreFull =", 7, 4),
    ("V05", "viva", "app/secret.go", "func StoreSecret(service, account string", 8, 15),
    ("V05", "viva", "app/user_data.go", "func ProtectUserData(data []byte)", 11, 23),
    ("V05", "viva", "internal/platform/windows/user_data_windows.go", "func userDataCall(proc *syscall.LazyProc", 10, 39),
    ("V05", "apex", "crates/apex-app/src/plugin.rs", "pub enum PluginCapability {", 3, 25),
    ("V06", "viva", "app/web.go", "type WebViewConfig struct {", 4, 68),
    ("V06", "viva", "app/web.go", "func (host *WebHost) Open(config WebViewConfig)", 9, 54),
    ("V06", "viva", "app/web.go", "func (view *WebView) PostMessage(text string)", 9, 16),
    ("V06", "viva", "gfx/native_view.go", "func (canvas *Canvas) NativeView(id NativeViewID", 10, 19),
    ("V06", "apex", "crates/apex-runtime/src/native_view.rs", "pub struct NativeView {", 4, 65),
    ("V06", "apex", "crates/apex-runtime/src/native_view.rs", "pub fn new(window: &Window, html:", 10, 20),
    ("V07", "viva", "internal/render/store.go", "func (store *Store) Apply(changes []scene.Change)", 8, 35),
    ("V07", "apex", "crates/apex-render/src/paths.rs", "pub struct PathGeometryCache {", 4, 52),
    ("V07", "apex", "crates/apex-render/src/paths.rs", "let cached = self.geometry_cache.get_or_tessellate", 7, 22),
    ("V07", "apex", "docs/ui-docs/REA-ATLAS.md", "# 15. viva", 0, 26),
]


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
        root = VIVA if project == "viva" else ROOT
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
    record = {"created_at_utc": datetime.now(timezone.utc).isoformat(), "viva_commit": COMMIT,
        "viva_source_manifest_sha256": "b002d51ff324961eaad5be1142c05639a550d727a1ef5a1fa1707fbc73ba82d7",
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
assert record["viva_commit"] == COMMIT and record["full_parity"] == "not_verified"
assert sha256((OUT / "source-manifest.sha256").read_bytes()).hexdigest() == record["viva_source_manifest_sha256"]
raw_differences = []
for entry in record["source_files"]:
    root = VIVA if entry["project"] == "viva" else ROOT
    current = (root / entry["path"]).read_bytes()
    assert sha256(canonical(current)).hexdigest() == entry["canonical_lf_sha256"], f"semantic source review stale: {entry['project']}:{entry['path']}"
    if sha256(current).hexdigest() != entry["sha256"]:
        assert entry["project"] == "apex", "official VIVA source raw bytes changed"
        raw_differences.append(entry["path"])
    if entry["project"] == "apex":
        saved = (SNAPSHOT / entry["path"]).read_bytes()
        assert digest(saved) == {key: entry[key] for key in ("bytes", "sha256", "canonical_lf_sha256")}
        assert canonical(saved) == canonical(current)
for site in record["sites"]:
    root = VIVA if site["project"] == "viva" else ROOT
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
