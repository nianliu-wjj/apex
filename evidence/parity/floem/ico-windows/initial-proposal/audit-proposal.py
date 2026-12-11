"""Read-only ICO candidate identity and git-apply context check; no Cargo/Rust execution."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess

OUT = Path(__file__).resolve().parent
ROOT = OUT.parents[3]
assert OUT == ROOT / "target/reference/floem-inventory-proposed/ico-proposal"
assert __debug__, "run without -O"
identity = json.loads((OUT / "proposal-identity.json").read_text(encoding="utf-8"))
assert identity["production_modified"] is False and identity["cargo_executed"] is False
assert identity["tests_executed"] is False and identity["native_ui_executed"] is False
for entry in identity["base_source_files"]:
    raw = (ROOT / entry["path"]).read_bytes()
    canonical = raw.replace(b"\r\n", b"\n")
    assert len(canonical) == entry["lf_bytes"] and sha256(canonical).hexdigest() == entry["lf_sha256"], entry["path"]
    assert sha256((OUT / "files" / entry["path"]).read_bytes()).hexdigest() == entry["candidate_sha256"]
archive = Path(identity["image_locked_archive"]).read_bytes()
assert len(archive) == identity["image_archive_bytes"]
assert sha256(archive).hexdigest() == identity["image_locked_package_checksum"]
for entry in identity["image_source_files"]:
    raw = (Path(identity["image_registry_source"]) / entry["path"]).read_bytes()
    assert len(raw) == entry["bytes"] and sha256(raw).hexdigest() == entry["sha256"]
fixtures = json.loads((OUT / "fixture-identity.json").read_text(encoding="utf-8"))
assert len(fixtures["fixtures"]) == 3
for entry in fixtures["fixtures"]:
    path = OUT / entry["path"]
    assert path.resolve().is_relative_to(OUT)
    raw = path.read_bytes()
    assert len(raw) == entry["bytes"] and sha256(raw).hexdigest() == entry["sha256"], entry["path"]
    assert raw.startswith(b"\0\0\1\0\1\0")
result = subprocess.run(["git", "apply", "--check", str(OUT / "ico-code.patch")], cwd=ROOT,
                        capture_output=True, text=True)
assert result.returncode == 0, result.stderr
print(json.dumps({"status": "ico_candidate_identity_and_patch_context_verified_not_executed",
                  "base_source_files": len(identity["base_source_files"]), "fixtures": 3,
                  "git_apply_check_exit_code": result.returncode, "cargo_executed": False,
                  "tests_executed": False, "native_ui_executed": False,
                  "full_image_format_parity": "not_verified"}, indent=2))
