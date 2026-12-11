"""Validate EGUI/Apex source locations offline; --write creates an immutable review snapshot.

This validates source identity and navigation only. It does not execute or certify
EGUI/Apex behavior, tests, native backends, security mechanisms or frame rates.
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
OUT = ROOT / "target/reference/egui-inventory-proposed"
assert Path(__file__).resolve() == OUT / "audit-egui-review.py"
COMMIT = "41b4e10d14ab9f0ca6cf19c0074a9c1f13813f9e"
EGUI = OUT / "repository-source" / f"egui-{COMMIT}"
SNAPSHOT = OUT / "apex-source-snapshot"
REVIEW = OUT / "source-review.json"
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--write", action="store_true", help="create first immutable snapshot; never refresh a stale review")
args = parser.parse_args()

SITES = [('E01', 'egui', 'crates/egui/src/embedded_view.rs', 'pub enum EmbeddedViewPlacement {', 4, 30), ('E01', 'egui', 'crates/egui/src/embedded_view.rs', 'pub struct EmbeddedViewOutput {', 5, 48), ('E01', 'egui', 'crates/egui/src/embedded_view.rs', 'self.visible.subtract(&self.egui_input_areas)', 12, 5), ('E01', 'egui', 'crates/eframe/src/embedded_view.rs', 'pub struct EmbeddedViews {', 12, 32), ('E01', 'apex', 'crates/apex-runtime/src/native_view.rs', 'pub struct NativeView {', 5, 40), ('E01', 'apex', 'crates/apex-runtime/src/native_view.rs', 'fn visible_placement(ui: &Ui', 3, 17), ('E01', 'apex', 'crates/apex-runtime/src/native_view.rs', 'pub fn new(window: &Window, html:', 9, 24), ('E02', 'egui', 'crates/egui-wgpu/src/renderer.rs', 'pub trait CallbackTrait: Send + Sync {', 4, 38), ('E02', 'egui', 'crates/egui-wgpu/src/renderer.rs', 'user_cmd_bufs.extend(callback.finish_prepare(', 6, 18), ('E02', 'apex', 'crates/apex-scene/src/callback.rs', 'pub struct CallbackPrimitive {', 7, 43), ('E02', 'apex', 'crates/apex-software/src/raster.rs', 'callback.run_software(pixels.pixels, size, scale, clip_rect);', 8, 6), ('E02', 'apex', 'crates/apex-render/src/quads.rs', 'Primitive::Callback(cb) => (cb.bounds(),', 4, 6), ('E03', 'egui', 'crates/egui_kittest/src/lib.rs', "pub struct Harness<'a, State = ()> {", 9, 39), ('E03', 'egui', 'crates/egui_kittest/src/lib.rs', "impl<'tree, 'node, State> Queryable<'tree, 'node, Node<'tree>>", 3, 15), ('E03', 'egui', 'crates/egui_kittest/src/accessibility.rs', 'pub fn unnamed_widgets(&self) -> Vec<String> {', 7, 34), ('E03', 'egui', 'crates/egui_kittest/src/node.rs', 'pub fn click_accesskit(&self) {', 6, 42), ('E03', 'apex', 'crates/apex-test/src/query.rs', "pub struct SceneQuery<'a> {", 3, 30), ('E03', 'apex', 'crates/apex-test/src/query.rs', 'pub fn find_by_role(&self, role: Role)', 4, 19), ('E03', 'apex', 'crates/apex-test/src/harness.rs', 'pub struct Harness {', 3, 43), ('E03', 'apex', 'crates/apex-runtime/src/accessibility.rs', 'pub fn perform(&self, ui: &mut Ui', 4, 36), ('E04', 'egui', 'crates/eframe/src/web/web_runner.rs', 'pub struct WebRunner {', 9, 67), ('E04', 'egui', 'crates/eframe/src/web/embedded_views.rs', 'fn route_input(', 6, 45), ('E04', 'apex', 'crates/apex-app/src/host_driver.rs', 'pub struct HostDriver {', 9, 50), ('E04', 'apex', 'crates/apex-app/src/host_driver.rs', 'pub fn pixels(&self)', 5, 4), ('E04', 'apex', 'crates/apex-cli/src/packager.rs', 'pub enum TargetPlatform {', 3, 25), ('E05', 'egui', 'crates/eframe/src/epi.rs', 'fn logic(&mut self, ctx: &egui::Context, frame: &mut Frame)', 20, 6), ('E05', 'egui', 'crates/egui/src/context.rs', 'pub fn run_logic(&self, new_input: &RawInput', 25, 38), ('E05', 'apex', 'crates/apex-runtime/src/desktop.rs', 'if !self.drawable || self.occluded ||', 7, 23), ('E06', 'egui', 'crates/epaint/src/texture_atlas.rs', 'pub fn take_delta(&mut self)', 5, 19), ('E06', 'egui', 'crates/egui-wgpu/src/renderer.rs', 'pub fn update_texture(', 7, 46), ('E06', 'apex', 'crates/apex-text/src/shape.rs', 'pub fn take_atlas_dirty_rects(&mut self)', 5, 14), ('E06', 'apex', 'crates/apex-render/src/surface.rs', 'pub fn upload_atlas_dirty_rects(', 3, 18), ('E06', 'apex', 'crates/apex-render/src/textures.rs', 'pub(super) fn upload_dirty_rects(', 7, 47), ('C01', 'egui', 'crates/epaint/src/text/fonts.rs', 'pub struct ViewportKey(u64);', 8, 27), ('C01', 'egui', 'crates/epaint/src/text/fonts.rs', 'pub fn begin_pass(&mut self, options: TextOptions', 5, 22), ('C01', 'apex', 'crates/apex-text/src/shape.rs', 'pub fn shape_for_viewport(', 5, 35), ('C01', 'apex', 'crates/apex-runtime/src/view.rs', 'TextSystem::new(),', 7, 13), ('C02', 'egui', 'crates/egui/src/context.rs', 'let max_passes = self.write(|ctx|', 8, 63), ('C02', 'egui', 'crates/egui/src/context.rs', 'pub fn request_discard(&self, reason:', 25, 22), ('C02', 'apex', 'crates/apex-runtime/src/view.rs', 'fn sync_budgeted_at(', 3, 94), ('REA', 'apex', 'docs/ui-docs/REA-ATLAS.md', '# 08. egui', 0, 30)]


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
        root = EGUI if project == "egui" else ROOT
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
    record = {"created_at_utc": datetime.now(timezone.utc).isoformat(), "egui_commit": COMMIT,
        "egui_source_manifest_sha256": "0873a18cba96fdc927feeb08c899c5e008bb448bdc0e5315ce72060a7ba2f260",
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
assert record["egui_commit"] == COMMIT and record["full_parity"] == "not_verified"
assert sha256((OUT / "source-manifest.sha256").read_bytes()).hexdigest() == record["egui_source_manifest_sha256"]
raw_differences = []
for entry in record["source_files"]:
    root = EGUI if entry["project"] == "egui" else ROOT
    current = (root / entry["path"]).read_bytes()
    assert sha256(canonical(current)).hexdigest() == entry["canonical_lf_sha256"], f"semantic source review stale: {entry['project']}:{entry['path']}"
    if sha256(current).hexdigest() != entry["sha256"]:
        assert entry["project"] == "apex", "official EGUI source raw bytes changed"
        raw_differences.append(entry["path"])
    if entry["project"] == "apex":
        saved = (SNAPSHOT / entry["path"]).read_bytes()
        assert digest(saved) == {key: entry[key] for key in ("bytes", "sha256", "canonical_lf_sha256")}
        assert canonical(saved) == canonical(current)
for site in record["sites"]:
    root = EGUI if site["project"] == "egui" else ROOT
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
