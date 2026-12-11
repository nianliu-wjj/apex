"""Verify the selected Floem/Apex source review snapshot; not a parity test."""
import csv
from hashlib import sha256
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "evidence/parity/floem"
CACHE = ROOT / "target/reference/floem-inventory-proposed"
assert __debug__, "run without -O; validation assertions must remain enabled"
UPSTREAM = CACHE / "repository-source/floem-574638db95a4cf898f6156fa1db375de7a1d49c3"
snapshot = json.loads((OUT / "source-review.json").read_text(encoding="utf-8"))
assert snapshot["full_parity"] == "not_verified"
assert snapshot["function_denominator"] == "not_established"
assert snapshot["upstream_executed"] is False and snapshot["cargo_executed"] is False
assert snapshot["selection"] == "selected_counterparts_and_review_regions_not_whole_function_denominator"

def checked_path(anchor, relative):
    assert relative and not Path(relative).is_absolute()
    assert "\\" not in relative and ":" not in relative
    assert all(part not in ("", ".", "..") for part in relative.split("/"))
    path = anchor / relative
    assert not path.is_symlink() and path.resolve().is_relative_to(anchor.resolve())
    return path

for entry in snapshot["files"]:
    anchor = UPSTREAM if entry["scope"] == "upstream" else ROOT
    assert entry["scope"] in ("upstream", "apex")
    content = checked_path(anchor, entry["path"]).read_bytes()
    assert len(content) == entry["bytes"]
    assert sha256(content).hexdigest() == entry["sha256"], entry["path"]
    for region in entry.get("reviewed_regions", []):
        lines = content.decode("utf-8").splitlines()
        assert 1 <= region["first_line"] <= region["last_line"] <= len(lines)
        excerpt = "\n".join(lines[region["first_line"] - 1:region["last_line"]]) + "\n"
        assert excerpt == region["excerpt"]
        assert sha256(excerpt.encode()).hexdigest() == region["excerpt_sha256"]

with (OUT / "apex-map.tsv").open(encoding="utf-8", newline="") as handle:
    mappings = list(csv.DictReader(handle, delimiter="\t"))
assert len(mappings) == snapshot["locator_rows"]
for row in mappings:
    assert row["state"] and "pass" not in row["state"]
    for field, anchor in (("upstream_source", UPSTREAM), ("apex_location", ROOT)):
        for relative in row[field].split(";"):
            assert checked_path(anchor, relative.removesuffix("/*")).exists(), relative

manifest = "".join(f"{entry['sha256']}  {entry['scope']}/{entry['path']}\n"
                   for entry in snapshot["files"]).encode()
assert (OUT / "reviewed-source.sha256").read_bytes() == manifest
assert sha256(manifest).hexdigest() == snapshot["reviewed_source_manifest_sha256"]
for name, expected in snapshot["locator_artifacts"].items():
    content = checked_path(OUT, name).read_bytes()
    assert len(content) == expected["bytes"] and sha256(content).hexdigest() == expected["sha256"], name
print(json.dumps({"status": "selected_source_snapshot_and_locators_verified_not_parity",
                  "source_files": len(snapshot["files"]), "locator_rows": len(mappings),
                  "reviewed_source_manifest_sha256": snapshot["reviewed_source_manifest_sha256"],
                  "full_parity": "not_verified"}, indent=2))
