"""Verify separate published egui crate identity offline; never infer full-repo equivalence."""
import argparse
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path, PurePosixPath
import tarfile

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "target/reference/egui-inventory-proposed"
assert Path(__file__).resolve() == OUT / "audit-egui-library.py"
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--write", action="store_true", help="create first immutable published-library identity records")
args = parser.parse_args()
archive = ROOT / "target/reference/latest-2026-12-11/router_finish/egui/egui-0.38.0.crate"
raw = archive.read_bytes()
assert len(raw) == 531173 and sha256(raw).hexdigest() == "e31ec8afef9124ff0d878187fc02023e61af8823e328bbefd4a4c2b112ca438b"
files, total = {}, 0
with tarfile.open(fileobj=BytesIO(raw), mode="r:gz") as tar:
    for entry in tar:
        assert entry.name.startswith("egui-0.38.0/")
        relative = entry.name.removeprefix("egui-0.38.0/")
        assert relative and all(part not in ("", ".", "..") for part in relative.split("/")) and "\\" not in relative
        assert not entry.issym() and not entry.islnk() and entry.isfile() and entry.size <= 16 * 1024 * 1024
        assert relative not in files
        total += entry.size
        assert total <= 64 * 1024 * 1024
        handle = tar.extractfile(entry)
        assert handle is not None
        data = handle.read(entry.size + 1)
        assert len(data) == entry.size
        files[relative] = data
vcs = files[".cargo_vcs_info.json"]
info = json.loads(vcs)
assert info["git"]["sha1"] == "21a8dcf42b84f2e8cbdcfd8b2b414488535d0d67" and info["path_in_vcs"] == "crates/egui"
manifest = "".join(f"{sha256(data).hexdigest()}  {path}\n" for path, data in sorted(files.items())).encode()
record = {"name": "egui", "version": "0.38.0", "archive_path": archive.relative_to(ROOT).as_posix(),
    "archive_bytes": len(raw), "archive_sha256": sha256(raw).hexdigest(), "file_count": len(files), "source_bytes": total,
    "source_commit": info["git"]["sha1"], "path_in_vcs": info["path_in_vcs"],
    "repository_tag_commit": "41b4e10d14ab9f0ca6cf19c0074a9c1f13813f9e", "vcs_info_sha256": sha256(vcs).hexdigest(),
    "source_manifest_sha256": sha256(manifest).hexdigest(), "status": "separate_published_crate_registry_checksum_and_vcs_identity_verified",
    "repository_and_published_crate_equivalence": "not_inferred", "upstream_executed": False, "cargo_executed": False,
    "function_denominator": "not_established", "full_parity": "not_verified"}
for name, data in (("published-crate-vcs-info.raw.json", vcs), ("published-crate-source-manifest.sha256", manifest),
    ("published-crate-identity.json", (json.dumps(record, indent=2) + "\n").encode())):
    destination = OUT / name
    if args.write and not destination.exists():
        destination.write_bytes(data)
    else:
        assert destination.read_bytes() == data
print(json.dumps(record, indent=2))
