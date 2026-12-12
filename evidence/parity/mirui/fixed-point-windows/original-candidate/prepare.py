"""Freeze local source and prepare a patch; never compile or run upstream code."""

from pathlib import Path
import difflib
import hashlib
import json
import sys

ROOT = Path(__file__).resolve().parents[3]
OUT = Path(__file__).resolve().parent
UPSTREAM = ROOT / "target/reference/mirui-inventory-proposed/acquisition/archive/repository-source"
MANIFEST = ROOT / "evidence/parity/mirui/source-manifest.json"


def digest(raw):
    lf = raw.replace(b"\r\n", b"\n")
    return {
        "bytes_raw": len(raw),
        "sha256_raw": hashlib.sha256(raw).hexdigest(),
        "bytes_lf": len(lf),
        "sha256_lf": hashlib.sha256(lf).hexdigest(),
        "git_blob_sha1_raw": hashlib.sha1(b"blob " + str(len(raw)).encode() + b"\0" + raw).hexdigest(),
    }


def write(relative, raw):
    destination = (OUT / relative).resolve()
    assert destination.is_relative_to(OUT), destination
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_bytes(raw)


def write_json(relative, value):
    write(relative, (json.dumps(value, indent=2, ensure_ascii=False) + "\n").encode())


manifest_raw = MANIFEST.read_bytes()
manifest = json.loads(manifest_raw)
assert manifest["commit"] == "7fcb3b33cc083fdd9635b9a300d72854d3b7b624"
assert manifest["root_tree"] == "d835b67b9e7f4c04e57d9d65f86e259bdf55f252"
entries = {entry["path"]: entry for entry in manifest["files"]}
if "--refresh-proposal" in sys.argv:
    source_identities = json.loads((OUT / "full-upstream-source-identity.json").read_bytes())
    assert len(source_identities) == len(entries)
else:
    source_identities = []
    for relative, entry in entries.items():
        raw = (UPSTREAM / relative).read_bytes()
        identity = digest(raw)
        assert identity["bytes_raw"] == entry["bytes"], relative
        assert identity["sha256_raw"] == entry["sha256"], relative
        assert identity["git_blob_sha1_raw"] == entry["git_sha1"], relative
        source_identities.append({"path": relative, "mode": entry["mode"], **identity})
    write_json("full-upstream-source-identity.json", source_identities)
write("reference/source-manifest.json", manifest_raw)

selected = [
    "src/types/fixed.rs", "src/types/mod.rs", "src/lib.rs", "Cargo.toml", "LICENSE",
    "extensions/live/src/wire/types.rs", "extensions/live/src/wire/codec.rs",
    "extensions/live/src/device/mod.rs",
    "mirui-macros/src/native_attr.rs",
]
selected_identities = []
for relative in selected:
    raw = (UPSTREAM / relative).read_bytes()
    assert digest(raw)["sha256_raw"] == entries[relative]["sha256"], relative
    write("reference/source/" + relative, raw)
    selected_identities.append({"path": relative, **digest(raw)})

apex_paths = ["crates/apex-core/src/lib.rs", "crates/apex-core/src/geometry.rs", "crates/apex-core/Cargo.toml"]
base = {}
base_identities = []
for relative in apex_paths:
    raw = (ROOT / relative).read_bytes()
    assert raw == (ROOT / relative).read_bytes(), relative
    old_base = OUT / "base-source" / relative
    if old_base.exists():
        assert raw == old_base.read_bytes(), relative
    base[relative] = raw
    write("base-source/" + relative, raw)
    base_identities.append({"path": relative, **digest(raw), "two_reads_equal": True})

getter_path = "crates/apex-macros/src/bean.rs"
getter_raw = (ROOT / getter_path).read_bytes()
write("studied-source/" + getter_path, getter_raw)

lib = base[apex_paths[0]].replace(b"\r\n", b"\n").decode()
assert lib.count("mod cursor;\n") == 1
assert "mod fixed;" not in lib
lib = lib.replace("mod cursor;\n", "mod cursor;\nmod fixed;\n")
assert lib.count("pub use cursor::CursorStyle;\n") == 1
lib = lib.replace("pub use cursor::CursorStyle;\n", "pub use cursor::CursorStyle;\npub use fixed::Fixed;\n")
write("proposed/" + apex_paths[0], lib.encode())

geometry = base[apex_paths[1]].replace(b"\r\n", b"\n").decode()
anchor = "    pub const fn new(x: f64, y: f64) -> Self {\n        Self { x, y }\n    }\n"
assert geometry.count(anchor) == 1
geometry = geometry.replace(anchor, anchor + "\n    /// Creates a logical point from exact Q24.8 coordinates. Every signed\n    /// 32-bit Q24.8 value is represented exactly by this point's `f64` axes.\n    #[must_use]\n    pub fn from_fixed(x: crate::Fixed, y: crate::Fixed) -> Self {\n        Self::new(f64::from(x.to_bits()) / 256.0, f64::from(y.to_bits()) / 256.0)\n    }\n")
write("proposed/" + apex_paths[1], geometry.encode())

changed = [
    "crates/apex-core/src/lib.rs", "crates/apex-core/src/geometry.rs",
    "crates/apex-core/src/fixed.rs", "crates/apex-core/tests/fixed_point.rs",
]
patch = []
proposed_identities = []
for relative in changed:
    new_raw = (OUT / "proposed" / relative).read_bytes()
    old_raw = base.get(relative, b"")
    assert relative in base or not (ROOT / relative).exists(), relative
    old_lines = old_raw.replace(b"\r\n", b"\n").decode().splitlines(keepends=True)
    new_lines = new_raw.replace(b"\r\n", b"\n").decode().splitlines(keepends=True)
    patch.extend(difflib.unified_diff(old_lines, new_lines,
                                    fromfile="a/" + relative if old_raw else "/dev/null",
                                    tofile="b/" + relative))
    proposed_identities.append({"path": relative, **digest(new_raw)})
write("apex-fixed-point.patch", "".join(patch).encode())
for relative, raw in base.items():
    assert raw == (ROOT / relative).read_bytes(), relative

first_failure = {
    "command": "rg -n -i 'mirui|fixed.point|fixed32' docs/ui-docs",
    "cwd": "D:/apex",
    "exit_code": 1,
    "stdout": "",
    "stderr": "",
    "meaning": "No matches; later -uuu -a search and document TOCs also contain no MirUI section.",
}
write_json("checks/first-failure/command.json", first_failure)
write("checks/first-failure/stdout.raw", b"")
write("checks/first-failure/stderr.raw", b"")
write("checks/missing-guessed-path/stderr.raw", "rg: target/reference/mirui-inventory-proposed/acquisition/archive/repository-source/src/types/geometry.rs: 系统找不到指定的文件。 (os error 2)\n".encode())
write_json("checks/missing-guessed-path/command.json", {
    "command": "rg -n 'Fixed|fixed::|pub mod types|pub use' target/reference/mirui-inventory-proposed/acquisition/archive/repository-source/src/lib.rs target/reference/mirui-inventory-proposed/acquisition/archive/repository-source/src/types/mod.rs target/reference/mirui-inventory-proposed/acquisition/archive/repository-source/src/types/geometry.rs",
    "note": "This nonexistent path was guessed once and is not evidence. The enclosing shell continued with successful rg --files, so enclosing exit code was 0."
})

write_json("source-identity.json", {
    "reference_commit": manifest["commit"], "reference_root_tree": manifest["root_tree"],
    "reference_manifest": digest(manifest_raw),
    "full_upstream_files_verified": len(source_identities),
    "full_upstream_raw_bytes_verified": sum(item["bytes_raw"] for item in source_identities),
    "selected_upstream": selected_identities,
    "apex_base": base_identities,
    "apex_getter_macro": {"path": getter_path, **digest(getter_raw)},
    "proposed": proposed_identities,
    "patch": digest((OUT / "apex-fixed-point.patch").read_bytes()),
    "full_apex_worktree_identity": False,
    "apex_base_is_local_snapshot_not_head": True,
    "upstream_code_executed": False,
})
write_json("checks/static-001/result.json", {
    "status": "passed_source_identity_and_patch_preparation_only",
    "full_upstream_raw_blobs_verified": len(source_identities),
    "apex_base_three_reads_equal": True,
    "production_modified": False,
    "formal_evidence_modified": False,
    "new_proposed_paths_only": True,
    "cargo_or_rustc_or_native_or_browser_or_git_executed": False,
    "rust_syntax_typecheck_lint": "not_run",
    "debug_boundary_tests": "not_run",
    "release_boundary_tests": "not_run",
    "compile_fail_doctest": "not_run",
    "full_upstream_verification_reused_for_proposal_refresh": "--refresh-proposal" in sys.argv,
    "feature_coverage": "not_verified",
    "performance_acceptance": None,
})
print(json.dumps({"upstream_files_verified": len(source_identities),
                  "patch_paths": changed, "rust_tests": "not_run"}))
