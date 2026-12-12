"""Seal this target-only candidate; no native/Cargo execution or Git mutation."""
from hashlib import sha256
import importlib.util
import json
from pathlib import Path
import shutil

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
CANDIDATE = HERE / "candidate"
PREFIX = "evidence/parity/floem/scoped-windows"
OUT = CANDIDATE / PREFIX


def put(name, raw):
    target = OUT / name
    if target.exists():
        raise ValueError("must not overwrite: " + name)
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(raw)


def json_put(name, value):
    put(name, (json.dumps(value, indent=2, ensure_ascii=False) + "\n").encode())


def copy_tree(relative, destination):
    source = ROOT / relative
    if not source.is_dir():
        raise ValueError("missing source tree: " + relative)
    for child in sorted(source.rglob("*")):
        if child.is_symlink() or not child.resolve().is_relative_to(source.resolve()):
            raise ValueError("source tree symlink/escape")
        if child.is_file():
            put(destination + "/" + child.relative_to(source).as_posix(), child.read_bytes())


if CANDIDATE.exists():
    raise ValueError("sealed candidate must not be refreshed")
shutil.copytree(HERE / "captured", OUT)
copy_tree("target/reference/floem-scoped-native-captures/native-001", "native/scoped-multi")
copy_tree("target/reference/cpui-fluent-multi-view-checks/native-101", "native/fluent-multi")
copy_tree("target/reference/floem-scoped-native-captures/collection-001", "outer/collection-001")
copy_tree("target/reference/floem-scoped-native-captures/fluent-collection-101", "outer/fluent-collection-101")
fluent_name = "crates/apex-app/examples/fluent_multi_view.rs"
fluent_raw = (ROOT / fluent_name).read_bytes()
frozen = json.loads((OUT / "frozen/fluent-multi/source.json").read_bytes())
if sha256(fluent_raw).hexdigest() != frozen[fluent_name]:
    raise ValueError("Fluent source changed from fixed input")
put("native-example-source/" + fluent_name, fluent_raw)
helpers = []
for filename, source in (("scoped-outer-capture.py", ROOT / "target/reference/floem-scoped-native-captures/run.py"),
                         ("assemble.py", HERE / "assemble.py")):
    raw = source.read_bytes()
    put("helpers/" + filename, raw)
    helpers.append({"file": filename, "original_path": source.relative_to(ROOT).as_posix(),
                    "bytes": len(raw), "sha256": sha256(raw).hexdigest()})
json_put("archive-identity.json", {"date": "2026-12-12", "owned_capture_refreshed": False,
    "extra_helpers": helpers, "fluent_collector_execution_time_digest_recorded": True,
    "execution_time_digest_evidence": "outer/fluent-collection-101/result.json collector_sha256 + collector_unchanged",
    "current_complete_worktree_claimed": False, "frozen_source_file_count": 682,
    "production_written": False, "git_mutated": False, "native_executed_by_archive": False,
    "cargo_executed_by_archive": False, "binary_payload_copied": False})
spec = importlib.util.spec_from_file_location("scoped_audit", HERE / "audit-floem-scoped-windows.py")
audit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(audit)
reader = audit.Reader(CANDIDATE)
owned = json.loads(reader.read("owned-source-identity.json"))["owned_paths"]
put("final-production.patch", audit.final_patch(reader, owned))
json_put("test-summary.json", audit.derive(reader))
put("README.md", """# Scoped Windows functional evidence

This archive records the scoped action/channel and queued cleanup implementation, scoped signals, and two real Windows views for each GPU and software backend, using the frozen Floem 0.2.0 reference and repository commit 574638db95a4cf898f6156fa1db375de7a1d49c3. It is a functional stage only. Full Floem, all ten frameworks, pixels, FPS, performance acceptance, physical scanout and whole-goal acceptance remain unverified; complete dimensions remain 0/3.

The final round-006 contains six successful commands on one unchanged 682-file source snapshot, with 535 regression tests passed and one ignored. The five earlier failed attempts and their complete raw streams and separate unchanged source snapshots remain in checks/round-001 through round-005. Those source identities differ from the final source and are never presented as final successful checks.

All 115 artifacts from the channel (63), review (34) and native (18) proposals and all three original manifests are preserved byte for byte. owned-source stores the ten final current files before later work began, owned-lf records LF storage identities, and final-production.patch is independently reconstructed against the five original raw base files and five new paths. Some final files differ from the static proposal because compilation and Clippy corrections were applied in the retained rounds.

native/scoped-multi and native/fluent-multi preserve both backend records, stdout, stderr and complete summaries. outer preserves both complete collection wrappers, stdout/stderr and unchanged 682-file source snapshots. frozen stores source and binary JSON identities; EXE bytes are excluded. The execution-time collector digest is present in both outer result records and checked against the captured helpers. archive-identity supplements the earlier capture contract in helper-identity without rewriting that snapshot.

The auditor derives mounted label order, FIFO including duplicate equal payloads, close/rejection ordering, idle callback equality, raw counters and closed-weaks markers from stdout. It recomputes scoped simultaneous and first-destroyed/second-visible witnesses from every sample. Fluent positive visible samples independently witness distinct owned HWNDs and later second-only chronology; that collector does not store negative IsWindow observations. The final markers, captured source assertions and frozen executable identities support weak closure, with no new native execution by this archive.

Run python scripts/audit-floem-scoped-windows.py for current evidence and the ten owned LF production identities. --source index reads actual staged Git blobs with git show :path and git ls-files --stage; --source head reads actual HEAD blobs with git show HEAD:path and git ls-tree. No mode runs Cargo, native programs, browsers, collectors, or a complete current source scan. Later unrelated source changes do not refresh the frozen validation snapshot. For target-only review use --root target/reference/floem-scoped-archive-v2/candidate --production-root . .
""".encode())
records = []
for path in sorted(OUT.rglob("*")):
    if path.is_file():
        raw = path.read_bytes()
        records.append({"path": path.relative_to(OUT).as_posix(), "bytes": len(raw), "sha256": sha256(raw).hexdigest()})
json_put("artifact-manifest.json", {"schema": 1, "prefix": PREFIX, "files": records,
    "artifact_count": len(records), "artifact_bytes": sum(row["bytes"] for row in records),
    "original_proposal_artifact_count": 115, "owned_paths": 10, "native_records": 4,
    "source_file_count": 682, "source_snapshot_sha256": audit.SOURCE_SHA,
    "performance_acceptance": False, "pixel_reference_verified": False, "full_floem_verified": False,
    "full_ten_frameworks_verified": False, "complete_dimensions": "0/3", "whole_goal_acceptance": False})
digest = sha256((OUT / "artifact-manifest.json").read_bytes()).hexdigest()
scripts = CANDIDATE / "scripts"
scripts.mkdir()
raw_audit = (HERE / "audit-floem-scoped-windows.py").read_bytes()
(scripts / "audit-floem-scoped-windows.py").write_bytes(raw_audit.replace(b'MANIFEST_SHA = "UNSEALED"', ('MANIFEST_SHA = "' + digest + '"').encode()))
print(json.dumps({"artifact_count_excluding_manifest": len(records), "artifact_count_including_manifest": len(records) + 1,
    "artifact_bytes_excluding_manifest": sum(row["bytes"] for row in records), "manifest_sha256": digest,
    "final_patch_sha256": sha256((OUT / "final-production.patch").read_bytes()).hexdigest(),
    "audit_sha256": sha256((scripts / "audit-floem-scoped-windows.py").read_bytes()).hexdigest()}, indent=2))
