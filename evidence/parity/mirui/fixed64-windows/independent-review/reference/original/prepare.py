"""Freeze only this proposal's inputs and generate its three-path LF patch.

This helper performs file/data operations and a read-only rg documentation
search. It does not execute any Rust source or build tool.
"""

from __future__ import annotations

import difflib
import hashlib
import json
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[3]
OUT = Path(__file__).resolve().parent
INVENTORY = ROOT / "target/reference/mirui-inventory-proposed"
SOURCE = INVENTORY / "acquisition/archive/repository-source"
COMMIT = "7fcb3b33cc083fdd9635b9a300d72854d3b7b624"
TREE = "d835b67b9e7f4c04e57d9d65f86e259bdf55f252"


def write(path: str, data: bytes) -> None:
    target = (OUT / path).resolve()
    assert target.is_relative_to(OUT.resolve())
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(data)


def dump(path: str, value: object) -> None:
    write(path, (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode())


def sha(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def identity(path: Path) -> dict[str, object]:
    data = path.read_bytes()
    normalized = data.replace(b"\r\n", b"\n")
    return {
        "path": path.relative_to(ROOT).as_posix(),
        "bytes": len(data),
        "sha256": sha(data),
        "lf_bytes": len(normalized),
        "lf_sha256": sha(normalized),
    }


def main() -> None:
    manifest_path = INVENTORY / "acquisition/archive/source-manifest.json"
    manifest = json.loads(manifest_path.read_bytes())
    assert manifest["commit"] == COMMIT and manifest["root_tree"] == TREE
    records = {item["path"]: item for item in manifest["files"]}
    selected = []
    for path in ["src/types/fixed.rs", "src/types/mod.rs", "Cargo.toml", "LICENSE", "rust-toolchain.toml"]:
        data = (SOURCE / path).read_bytes()
        record = records[path]
        blob = b"blob " + str(len(data)).encode() + b"\0" + data
        assert sha(data) == record["sha256"] and len(data) == record["bytes"]
        assert hashlib.sha1(blob).hexdigest() == record["git_sha1"]
        write("upstream/source/" + path, data)
        selected.append(record)
    dump("upstream/selected-source-manifest.json", {
        "commit": COMMIT, "root_tree": TREE,
        "full_manifest_identity": identity(manifest_path), "files": selected,
        "verification": "selected_raw_sha256_lengths_git_blob_sha1_match_frozen_manifest",
        "complete_repository_reverification_this_task": False,
    })
    for path in ["discovery/selection.json", "discovery/http-002.json", "discovery/http-002.raw", "discovery/http-005.json", "discovery/http-005.raw", "discovery/http-007.json", "discovery/http-007.raw", "objects/official-commit.raw"]:
        write("upstream/acquisition/" + path, (INVENTORY / "acquisition" / path).read_bytes())
    commit_data = (INVENTORY / "acquisition/objects/official-commit.raw").read_bytes()
    commit_hash = hashlib.sha1(b"commit " + str(len(commit_data)).encode() + b"\0" + commit_data).hexdigest()
    assert commit_hash == COMMIT
    selection = json.loads((INVENTORY / "acquisition/discovery/selection.json").read_bytes())
    release = selection["selected_release"]
    assert release["tag_name"] == "v0.61.1" and not release["draft"] and not release["prerelease"]
    assert selection["commit"] == COMMIT and selection["tree"] == TREE
    assert release["published_at"] == "2026-12-11T11:52:24Z"
    upstream_lines = (SOURCE / "src/types/fixed.rs").read_text(encoding="utf-8").splitlines()
    anchors = "\n".join(f"{n}: {line}" for n, line in enumerate(upstream_lines, 1) if 547 <= n <= 847)
    write("upstream/fixed64-lines-547-847.raw", (anchors + "\n").encode())

    base_paths = ["Cargo.toml", ".cargo/config.toml", "crates/apex-core/Cargo.toml", "crates/apex-core/src/lib.rs", "crates/apex-core/src/fixed.rs", "crates/apex-core/tests/fixed_point.rs"]
    base = []
    for path in base_paths:
        source_path = ROOT / path
        write("base/" + path, source_path.read_bytes())
        base.append(identity(source_path))
    new_paths = ["crates/apex-core/src/fixed64.rs", "crates/apex-core/tests/fixed64.rs"]
    assert all(not (ROOT / path).exists() for path in new_paths)
    lib = (ROOT / "crates/apex-core/src/lib.rs").read_bytes().replace(b"\r\n", b"\n")
    assert lib.count(b"mod fixed;\n") == 1 and lib.count(b"pub use fixed::Fixed;\n") == 1
    lib = lib.replace(b"mod fixed;\n", b"mod fixed;\nmod fixed64;\n")
    lib = lib.replace(b"pub use fixed::Fixed;\n", b"pub use fixed::Fixed;\npub use fixed64::Fixed64;\n")
    write("candidate/crates/apex-core/src/lib.rs", lib)
    patch_paths = ["crates/apex-core/src/lib.rs", *new_paths]
    patches = []
    for path in patch_paths:
        original = (OUT / "base" / path).read_bytes().replace(b"\r\n", b"\n") if (OUT / "base" / path).exists() else b""
        final = (OUT / "candidate" / path).read_bytes()
        assert b"\r" not in final and final.endswith(b"\n")
        patches.append(f"diff --git a/{path} b/{path}\n")
        if path in new_paths:
            patches.append("new file mode 100644\n")
        patches.extend(difflib.unified_diff(original.decode().splitlines(True), final.decode().splitlines(True), fromfile="/dev/null" if path in new_paths else "a/" + path, tofile="b/" + path, n=3))
    write("apex-fixed64.patch", "".join(patches).encode())
    docs_paths = ["docs/ui-docs/README.md", "docs/ui-docs/REA-ATLAS.md", "docs/ui-docs/projects-all.md"]
    docs = [identity(ROOT / path) for path in docs_paths]
    write("docs/README.original.md", (ROOT / docs_paths[0]).read_bytes())
    argv = ["rg", "-n", "-i", "--", "mirui|fixed64", str(ROOT / "docs/ui-docs")]
    result = subprocess.run(argv, cwd=ROOT, capture_output=True, check=False)
    write("docs/search.stdout.raw", result.stdout)
    write("docs/search.stderr.raw", result.stderr)
    dump("docs/search-run.json", {"argv": argv, "exit_code": result.returncode, "file_identities": docs})
    assert result.returncode in [0, 1]
    matches = result.stdout.decode("utf-8", errors="replace").splitlines()
    assert all("mirui" not in line.lower() for line in matches)
    qt_lines = (ROOT / docs_paths[2]).read_text(encoding="utf-8").splitlines()
    write("docs/qt-excerpt.raw", ("\n".join(f"{n}: {line}" for n, line in enumerate(qt_lines, 1) if 24108 <= n <= 24120) + "\n").encode())
    fixed64_public = "\n".join(upstream_lines[567:847])
    public_functions = re.findall(r"^    pub (?:const )?fn (\w+)\(", fixed64_public, re.M)
    assert len(public_functions) == 17
    dump("proposal-identity.json", {
        "repository": "W-Mai/mirui", "stable_tag": "v0.61.1", "commit": COMMIT, "root_tree": TREE,
        "requested_cutoff_date": "2026-12-11", "published_at_utc": release["published_at"],
        "frozen_acquisition_observed_at_utc": selection["observed_at_utc"],
        "current_date_does_not_move_requested_baseline": True,
        "fixed64_public_export": "src/types/mod.rs:" + str((SOURCE / "src/types/mod.rs").read_text(encoding="utf-8").splitlines().index("pub use fixed::{Fixed, Fixed64};") + 1) + " pub use fixed::{Fixed, Fixed64};",
        "fixed64_definition": "src/types/fixed.rs:568 pub struct Fixed64(i64);",
        "public_inherent_functions": public_functions, "public_constants": ["ZERO", "ONE"],
        "apex_base_files": base, "new_production_paths_absent": new_paths, "patch_paths": patch_paths,
        "existing_q24_8_files_in_patch": False,
        "rust_version_workspace": "1.96", "rust_build_or_test_execution": "not_run",
        "feature_coverage": "not_verified", "performance_acceptance": None,
    })
    print(json.dumps({"selected_upstream_files_verified": len(selected), "commit_object_verified": commit_hash,
                      "patch_paths": patch_paths, "patch_sha256": sha((OUT / "apex-fixed64.patch").read_bytes()),
                      "documentation_search_exit_code": result.returncode, "documentation_hits": len(matches),
                      "rust_execution": "not_run"}, indent=2))


if __name__ == "__main__":
    main()
