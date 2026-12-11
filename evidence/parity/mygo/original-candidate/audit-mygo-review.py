"""Validate MYGO/Apex source locations offline; --write creates an immutable review snapshot.

This validates source identity and navigation only. It does not execute or certify
MYGO/Apex behavior, tests, native backends, security mechanisms or frame rates.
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
OUT = ROOT / "target/reference/mygo-inventory-proposed"
assert Path(__file__).resolve() == OUT / "audit-mygo-review.py"
COMMIT = "a6b1443931c10e6308c5fec726ec9544ee54bba5"
MYGO = OUT / "repository-source" / f"mygo-{COMMIT}"
SNAPSHOT = OUT / "apex-source-snapshot"
REVIEW = OUT / "source-review.json"
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--write", action="store_true", help="create first immutable snapshot; never refresh a stale review")
args = parser.parse_args()

SITES = [('M01', 'mygo', 'docs/ui/text-input-client.md', '## Client contract', 2, 28), ('M01', 'mygo', 'ui/text_input_client.go', 'type TextInputClient interface {', 18, 13), ('M01', 'mygo', 'ui/text_input_client.go', 'func (a *textInputAdapter) client()', 4, 28), ('M01', 'apex', 'crates/apex-platform/src/chrome.rs', 'pub struct SurroundingTextReply {', 7, 48), ('M01', 'apex', 'crates/apex-platform/src/chrome.rs', 'pub struct ImeReplaceRequest {', 3, 28), ('M01', 'apex', 'crates/apex-platform/src/window.rs', 'pub fn set_ime_cursor_area', 15, 13), ('M01', 'apex', 'crates/apex-runtime/src/input.rs', 'Event::Ime(ime) if ui.accepts_text()', 3, 52), ('M02', 'mygo', 'docs/ui/web-view.md', '## What shows over it', 3, 31), ('M02', 'mygo', 'docs/ui/web-view.md', '## Keys the page leaves', 4, 45), ('M02', 'apex', 'crates/apex-runtime/src/native_view.rs', 'pub trait NativeChild {', 3, 17), ('M02', 'apex', 'crates/apex-runtime/src/native_view.rs', 'fn visible_placement', 3, 17), ('M02', 'apex', 'crates/apex-runtime/src/native_view.rs', 'pub fn new(window: &Window, html:', 9, 20), ('M03', 'mygo', 'docs/bindings.md', '## The generated client', 3, 38), ('M03', 'mygo', 'docs/bindings.md', '## Who may call', 2, 22), ('M03', 'mygo', 'ipc.go', 'func Bind(services ...any)', 9, 25), ('M03', 'mygo', 'ipc.go', 'func handleCall(w *Window', 3, 46), ('M03', 'mygo', 'typescript.go', 'func GenerateTypeScript()', 8, 40), ('M03', 'apex', 'crates/apex-app/src/ipc.rs', 'pub fn write_frame(', 7, 30), ('M03', 'apex', 'crates/apex-app/src/plugin.rs', 'pub enum PluginCapability {', 2, 31), ('M04', 'mygo', 'docs/ui/shaders.md', '## The language', 2, 42), ('M04', 'mygo', 'ui/shader/shader.go', 'func Compile(src string)', 4, 44), ('M04', 'mygo', 'internal/shaderir/interp/interp.go', 'func New(p *shaderir.Program)', 4, 33), ('M04', 'apex', 'crates/apex-render/src/effects_v6.rs', 'pub fn evaluate_cpu_twin', 3, 36), ('M04', 'apex', 'crates/apex-render/src/shadertoy.rs', 'pub struct ShaderToyGraph {', 4, 24), ('M05', 'mygo', 'audio/audio.go', 'func DecodeSound(data []byte)', 3, 23), ('M05', 'mygo', 'audio/audio.go', 'func OpenStream(r io.ReadSeeker)', 4, 17), ('M05', 'mygo', 'audio/output.go', 'func run()', 3, 43), ('M05', 'mygo', 'ui/video/video.go', 'func OpenData(data []byte)', 4, 18), ('M05', 'mygo', 'ui/video/matrix_test.go', '{file: "ts_h264_aac.ts"', 5, 21), ('M05', 'apex', 'crates/apex-assets/src/media_pdf.rs', 'pub struct MediaViewModel {', 5, 51), ('M06', 'mygo', 'docs/distribution.md', '### Signing and notarization', 2, 31), ('M06', 'mygo', 'docs/distribution.md', '## Linux', 2, 64), ('M06', 'mygo', 'cmd/mygo/build.go', 'func writeLinuxPackages(', 3, 39), ('M06', 'apex', 'crates/apex-cli/src/packager.rs', 'pub enum TargetPlatform {', 3, 30), ('M06', 'apex', 'crates/apex-cli/src/packager.rs', 'pub fn package_app(config:', 4, 70), ('M06', 'apex', 'crates/apex-cli/src/updater.rs', 'pub fn apply_verified_update(', 9, 26), ('M07', 'mygo', 'docs/mobile/building.md', '## Building', 0, 29), ('M07', 'mygo', 'docs/ui/browsers.md', '## What works', 2, 36), ('M07', 'apex', 'crates/apex-app/src/host_driver.rs', 'pub struct HostDriver {', 4, 37), ('M07', 'apex', 'crates/apex-app/src/host_driver.rs', 'pub fn pixels(&self)', 5, 9), ('M08', 'mygo', 'docs/ui/accessibility.md', '## Announcements', 2, 25), ('M08', 'apex', 'crates/apex-runtime/src/accessibility.rs', '(Action::SetTextSelection, Some(', 3, 49), ('M08', 'apex', 'crates/apex-runtime/src/accessibility.rs', 'node.set_live(if role', 3, 13), ('M08', 'apex', 'crates/apex-runtime/src/a11y_peer.rs', 'pub struct LiveRegionQueue {', 3, 57), ('M08', 'apex', 'docs/ui-docs/REA-ATLAS.md', '# 14. mygo', 0, 100)]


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
        root = MYGO if project == "mygo" else ROOT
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
    record = {"created_at_utc": datetime.now(timezone.utc).isoformat(), "mygo_commit": COMMIT,
        "mygo_source_manifest_sha256": "b2accfbe0601a56b9e7ffcd17fa459dbc92ff0cd302b665aa29108a4fa6094a2",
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
assert record["mygo_commit"] == COMMIT and record["full_parity"] == "not_verified"
assert sha256((OUT / "source-manifest.sha256").read_bytes()).hexdigest() == record["mygo_source_manifest_sha256"]
raw_differences = []
for entry in record["source_files"]:
    root = MYGO if entry["project"] == "mygo" else ROOT
    current = (root / entry["path"]).read_bytes()
    assert sha256(canonical(current)).hexdigest() == entry["canonical_lf_sha256"], f"semantic source review stale: {entry['project']}:{entry['path']}"
    if sha256(current).hexdigest() != entry["sha256"]:
        assert entry["project"] == "apex", "official MYGO source raw bytes changed"
        raw_differences.append(entry["path"])
    if entry["project"] == "apex":
        saved = (SNAPSHOT / entry["path"]).read_bytes()
        assert digest(saved) == {key: entry[key] for key in ("bytes", "sha256", "canonical_lf_sha256")}
        assert canonical(saved) == canonical(current)
for site in record["sites"]:
    root = MYGO if site["project"] == "mygo" else ROOT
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
