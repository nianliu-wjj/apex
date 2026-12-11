"""Validate NSH/Apex source locations offline; --write creates an immutable review snapshot.

This validates source identity and navigation only. It does not execute or certify
NSH/Apex behavior, tests, native backends, security mechanisms or frame rates.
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
OUT = ROOT / "target/reference/nsh-inventory-proposed"
assert Path(__file__).resolve() == OUT / "audit-nsh-review.py"
COMMIT = "24aaed6cad66d4456cbaae5145694dd9c1aafae0"
NSH = OUT / "repository-source" / f"nsh-{COMMIT}"
SNAPSHOT = OUT / "apex-source-snapshot"
REVIEW = OUT / "source-review.json"
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--write", action="store_true", help="create first immutable snapshot; never refresh a stale review")
args = parser.parse_args()

SITES = [
    ("N01", "nsh", "crates/nsh-js/src/host.rs", "pub struct Host {", 1, 28),
    ("N01", "nsh", "crates/nsh-js/src/host.rs", "pub fn with_options(options: HostOptions)", 2, 48),
    ("N01", "nsh", "crates/nsh-js/src/sandbox.rs", "pub(crate) fn harden", 3, 17),
    ("N01", "nsh", "crates/nsh-core/src/access.rs", "pub struct Capabilities {", 3, 45),
    ("N01", "apex", "crates/apex-app/src/plugin.rs", "pub enum PluginCapability {", 2, 24),
    ("N02", "nsh", "crates/nsh-bundler/src/types.rs", "pub fn type_definitions()", 3, 34),
    ("N02", "nsh", "crates/nsh-js/src/hot.rs", "//! Hot module replacement", 0, 26),
    ("N02", "nsh", "crates/nsh-engine/src/lib.rs", "pub fn hot_update(&self, update: HotUpdate)", 8, 18),
    ("N02", "apex", "crates/apex-macros/src/reflect.rs", "pub fn typescript_interface()", 3, 15),
    ("N02", "apex", "crates/apex-runtime/src/hotswap.rs", "pub trait HotSwapModule {", 2, 30),
    ("N02", "apex", "crates/apex-cli/src/dev_reload.rs", "pub struct DevWatcher {", 2, 33),
    ("N02", "apex", "crates/apex-cli/src/cli.rs", "pub enum Command {", 2, 52),
    ("N03", "nsh", "crates/nsh-platform-tui/src/app.rs", "pub fn render(&mut self, frame: &mut Frame, area: Rect)", 2, 36),
    ("N03", "nsh", "crates/nsh-platform-tui/src/run.rs", "pub fn run_app<B: Backend>", 8, 30),
    ("N03", "apex", "crates/apex-terminal/src/lib.rs", "//! High-density terminal emulator kernel", 0, 41),
    ("N03", "apex", "crates/apex-app/src/host_driver.rs", "pub enum HostSurfaceKind {", 2, 22),
    ("N04", "nsh", "crates/nsh-package/src/trust.rs", "pub fn update_revocations", 3, 23),
    ("N04", "nsh", "crates/nsh-package/src/trust.rs", "pub fn verify(&self, bytes:", 6, 22),
    ("N04", "nsh", "crates/nsh-package/src/trust.rs", "pub fn accept_receipt", 9, 28),
    ("N04", "nsh", "crates/nsh-package/src/package.rs", "pub struct VerifiedPackage {", 3, 40),
    ("N04", "apex", "crates/apex-cli/src/signer.rs", "pub fn sign_manifest(", 5, 35),
    ("N04", "apex", "crates/apex-cli/src/updater.rs", "pub fn apply_verified_update(", 6, 32),
    ("N05", "nsh", "crates/nsh-cli/src/run.rs", "pub(crate) enum Target {", 3, 40),
    ("N05", "nsh", "crates/gpui/nsh-platform-gpui/src/app.rs", "impl Render for AppView {", 2, 32),
    ("N05", "apex", "crates/apex-app/src/host_driver.rs", "pub fn tick(&mut self)", 3, 33),
    ("N05", "apex", "crates/apex-runtime/src/desktop.rs", "pub struct FrameRequester(", 3, 21),
    ("N05", "apex", "crates/apex-platform/src/lib.rs", "//! Desktop window lifecycle", 0, 42),
    ("N05", "apex", "crates/apex-cli/src/packager.rs", "pub enum TargetPlatform {", 2, 33),
    ("N06", "nsh", "crates/nsh-bundler/src/bundle.rs", "fn theme_json(", 3, 37),
    ("N06", "nsh", "crates/nsh-base/src/theme.rs", "pub fn from_json(json:", 4, 23),
    ("N06", "apex", "crates/apex-components/src/theme.rs", "pub struct Theme {", 3, 25),
    ("N06", "apex", "crates/apex-components/src/css/runtime.rs", "pub fn parse(css:", 4, 42),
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
        root = NSH if project == "nsh" else ROOT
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
    record = {"created_at_utc": datetime.now(timezone.utc).isoformat(), "nsh_commit": COMMIT,
        "nsh_source_manifest_sha256": "2226d4f5541c981e69d2e6793120059ca6a4cfc6fc5084d030b176f0c918cb48",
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
assert record["nsh_commit"] == COMMIT and record["full_parity"] == "not_verified"
assert sha256((OUT / "source-manifest.sha256").read_bytes()).hexdigest() == record["nsh_source_manifest_sha256"]
raw_differences = []
for entry in record["source_files"]:
    root = NSH if entry["project"] == "nsh" else ROOT
    current = (root / entry["path"]).read_bytes()
    assert sha256(canonical(current)).hexdigest() == entry["canonical_lf_sha256"], f"semantic source review stale: {entry['project']}:{entry['path']}"
    if sha256(current).hexdigest() != entry["sha256"]:
        assert entry["project"] == "apex", "official NSH source raw bytes changed"
        raw_differences.append(entry["path"])
    if entry["project"] == "apex":
        saved = (SNAPSHOT / entry["path"]).read_bytes()
        assert digest(saved) == {key: entry[key] for key in ("bytes", "sha256", "canonical_lf_sha256")}
        assert canonical(saved) == canonical(current)
for site in record["sites"]:
    root = NSH if site["project"] == "nsh" else ROOT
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
