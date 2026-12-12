"""One-shot preparation archive; never builds or starts native/browser programs."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
import runpy
import subprocess


HERE = Path(__file__).resolve().parent
ROOT = next(path for path in HERE.parents if (path / "Cargo.toml").is_file())


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def identity(path, root=ROOT):
    raw = path.read_bytes()
    return {"path": path.relative_to(root).as_posix(), "bytes": len(raw), "sha256": sha(raw),
            "lf_sha256": sha(raw.replace(b"\r\n", b"\n"))}


def write(path, raw):
    with path.open("xb") as stream:
        stream.write(raw)


def write_json(path, value):
    write(path, (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode())


def main():
    example = HERE / "native-example.rs"
    raw = example.read_bytes()
    lines = raw.decode().splitlines()
    destination = "crates/apex-runtime/examples/watermark.rs"
    blob = hashlib.sha1(b"blob " + str(len(raw)).encode() + b"\0" + raw).hexdigest()
    patch = (f"diff --git a/{destination} b/{destination}\nnew file mode 100644\n"
             f"index 0000000000000000000000000000000000000000..{blob}\n"
             f"--- /dev/null\n+++ b/{destination}\n@@ -0,0 +1,{len(lines)} @@\n"
             + "".join("+" + line + "\n" for line in lines))
    write(HERE / "native-example.patch", patch.encode())
    ns = runpy.run_path(str(HERE / "check-watermark-windows.py"))
    python_sources = ("check-watermark-windows.py", "verify-watermark-native.py", "prepare-freeze.py")
    for name in python_sources:
        compile((HERE / name).read_bytes(), str(HERE / name), "exec")
    formal = ns["REFERENCE"]
    manifest_raw = (formal / "manifest.json").read_bytes()
    assert sha(manifest_raw) == ns["REFERENCE_MANIFEST_SHA256"]
    members = {entry["path"]: entry for entry in json.loads(manifest_raw)["artifacts"]}
    initial = ["original/source-identity.json", "raw-target/index.html", "raw-target/reference.js",
               "raw-target/reference.css", "raw-target/cases.json"]
    names = list(initial)
    for scale in ns["SCALES"]:
        names += [f"raw-output/dpi-{scale}/platform-fonts.json", f"raw-output/dpi-{scale}/activated-under.json"]
        for case in ns["CASES"]:
            names += [f"raw-output/dpi-{scale}/{case}{suffix}" for suffix in (".json", ".tile.png", ".tile.rgba", ".frame.png")]
    entries = [members[name] for name in names]
    assert len(entries) == 135
    # During the parent's frame-rate measurement, verify only four newly locked
    # small provenance files. Do not re-read the already checked large PNG/RGBA set.
    for name in initial[:4]:
        data = (formal / name).read_bytes()
        assert len(data) == members[name]["bytes"] and sha(data) == members[name]["sha256"]
    lock = {"scope": "30 existing official browser references; no newly started browser",
            "manifest": {"path": "manifest.json", "bytes": len(manifest_raw), "sha256": sha(manifest_raw)},
            "artifacts": entries, "cases": list(ns["CASES"]), "browser_dpi_scales": list(ns["SCALES"]),
            "native_dpi_scope": "only actual GetDpiForWindow=144 and Apex scale=1.5; never fake the other four scales"}
    write_json(HERE / "reference-lock.json", lock)
    studied = [name for name in ns["SOURCE_PATHS"] if name != destination]
    assert all((ROOT / name).is_file() for name in studied), "all researched source files exist"
    write_json(HERE / "sources-studied.json", {
        "scope": "historical preparation source identity, not proof of a later built executable",
        "git_head": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
        "source_files": [identity(ROOT / name) for name in studied],
        "old_native_candidate": identity(ROOT / "target/reference/watermark-proposed/native-example.rs"),
        "final_native_candidate": identity(example)})
    check = subprocess.run(["git", "apply", "--check", str(HERE / "native-example.patch")], cwd=ROOT,
                           stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    write(HERE / "patch-check.stdout.txt", check.stdout)
    write(HERE / "patch-check.stderr.txt", check.stderr)
    checks = {"scope": "preparation only; no Cargo/native/browser/npm or actual pixel capture",
              "python_syntax": list(python_sources), "python_syntax_passed": True,
              "comparator_self_test": ns["self_test"](), "patch_check_exit_code": check.returncode,
              "small_new_reference_provenance_files_verified": initial[:4],
              "reference_manifest_sha256": sha(manifest_raw),
              "full_reference_check_during_preparation": {"cases": 30, "artifacts": 131, "exit_code": 0,
                  "boundary": "performed before adding four small provenance locks; not a final native build or run"},
              "current_full_135_input_verification_pending": True,
              "boundary": "parent performance sampling active; final full read-only verifier is deferred to its serial window",
              "production_applied": False, "native_compiled": False, "native_runs": 0,
              "passed": check.returncode == 0}
    write_json(HERE / "preparation-checks.json", checks)
    entries = [identity(path, HERE) for path in sorted(HERE.iterdir()) if path.is_file()]
    write_json(HERE / "candidate-manifest.json", {
        "schema": 1, "scope": "uncompiled six-case native Watermark candidate and strict independent comparison helpers",
        "artifact_count": len(entries), "artifact_bytes": sum(entry["bytes"] for entry in entries),
        "artifacts": entries, "native_example_destination": destination,
        "production_applied": False, "native_runs": 0, "full_native_verification_completed": False})
    print(json.dumps({"patch_check_exit_code": check.returncode,
                      "manifest": identity(HERE / "candidate-manifest.json", HERE),
                      "artifact_count": len(entries), "artifact_bytes": sum(entry["bytes"] for entry in entries)}, indent=2))
    return check.returncode


if __name__ == "__main__":
    raise SystemExit(main())
