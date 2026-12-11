"""Prepare the target-only offline auditor after official acquisition succeeds.

This helper does not acquire sources or execute upstream tools. All repository
counts and raw object identities come from this repository's actual acquisition.
"""
from hashlib import sha256
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "target/reference/fluent-qt-inventory-proposed"
assert Path(__file__).resolve() == OUT / "prepare-inventory.py"
identity = json.loads((OUT / "repository-tree-identity.json").read_bytes())
receipt = json.loads((OUT / "archive-receipt.json").read_bytes())
frozen = json.loads((OUT / "frozen-version-identity.json").read_bytes())
assert identity["repository"] == "calvinhxx/Fluent-Qt"
assert identity["version"] == "1.13.2" and identity["tag"] == "v1.13.2"
assert identity["commit"] == "33ab5725a2dfbf78f75971d55b6495f8491afd5c"
assert receipt["status"] == "complete_archive_download_blob_verification_pending"
assert receipt["commit"] == identity["commit"]
assert frozen["selected_framework"]["source_commit"] == identity["commit"]
assert not identity["submodules"], "whole repository has pinned submodules; do not silently skip them"

inputs = {"repository": identity["repository"], "version": identity["version"],
    "tag": identity["tag"], "commit": identity["commit"], "git_tree": identity["git_tree"],
    "annotated_tag": identity["annotated_tag"], "commit_raw": identity["commit_raw"],
    "all_tree_objects": identity["all_tree_objects"], "recursive_listing_raw": identity["recursive_listing_raw"],
    "blob_count": identity["blob_count"], "archive_file": receipt["file"],
    "archive_bytes": receipt["archive_bytes"], "archive_sha256": receipt["archive_sha256"],
    "archive_prefix": "Fluent-Qt-" + identity["commit"],
    "scanner_sha256_lf": "e749fcb0516b00465324940a380843c8539cb5355125ea64636e7aff28d0319d",
    "source_navigation_sha256": sha256((OUT / "source-navigation.py").read_bytes()).hexdigest(),
    "frozen_version_identity_sha256": sha256((OUT / "frozen-version-identity.json").read_bytes()).hexdigest(),
    "raw_inputs": {name: {"bytes": len((OUT / name).read_bytes()), "sha256": sha256((OUT / name).read_bytes()).hexdigest()}
        for name in ("official-tag.raw", "official-commit.raw", "official-root-tree.raw", "official-git-trees.batch", "official-ls-tree.raw", "official-full-tree.json", "repository-tree-identity.json", "archive-receipt.json")},
    "source_identity_only": True, "functional_denominator": "not_established", "full_parity": "not_verified"}
data = (json.dumps(inputs, indent=2) + "\n").encode()
destination = OUT / "repository-audit-inputs.json"
if destination.exists():
    assert destination.read_bytes() == data, "do not refresh frozen auditor inputs"
else:
    destination.write_bytes(data)

template_path = ROOT / "target/reference/mygo-inventory-proposed/audit-mygo.py"
template = template_path.read_text(encoding="utf-8")
assert sha256(template_path.read_bytes()).hexdigest() == "278a9c951e08205ad701a68a0536aed33f02591fb2670dfb3dfaf965ac0a8890", "review actual template identity before preparing"
prefix = template[:template.index("def mask_other(")]
prefix = prefix.replace("MyGo's", "Fluent-Qt's").replace("mygo-inventory-proposed", "fluent-qt-inventory-proposed").replace("audit-mygo.py", "audit-fluent-qt.py")
start, end = prefix.index('COMMIT = "'), prefix.index("SCANNER = ROOT")
configuration = '''INPUTS = OUT / "repository-audit-inputs.json"
assert sha256(INPUTS.read_bytes()).hexdigest() == INPUT_SHA256
inputs = json.loads(INPUTS.read_bytes())
for name, record in inputs["raw_inputs"].items():
    raw_input = (OUT / name).read_bytes()
    assert len(raw_input) == record["bytes"] and sha256(raw_input).hexdigest() == record["sha256"], name
COMMIT, TREE = inputs["commit"], inputs["git_tree"]
ARCHIVE_BYTES, ARCHIVE_SHA256 = inputs["archive_bytes"], inputs["archive_sha256"]
COMMIT_SHA256 = inputs["commit_raw"]["sha256"]
BUNDLE_SHA256 = inputs["all_tree_objects"]["sha256"]
SCANNER_SHA256 = inputs["scanner_sha256_lf"]
PREFIX = inputs["archive_prefix"]
SOURCE = OUT / "repository-source" / PREFIX
'''
prefix = prefix[:start] + 'INPUT_SHA256 = "' + sha256(data).hexdigest() + '"\n' + configuration + prefix[end:]
prefix = prefix.replace("assert len(commit) == 728", 'assert len(commit) == inputs["commit_raw"]["bytes"]')
prefix = prefix.replace("assert len(bundle) == 169674", 'assert len(bundle) == inputs["all_tree_objects"]["bytes"]')
prefix = prefix.replace("assert len(trees) == 379", 'assert len(trees) == inputs["all_tree_objects"]["count"]')
prefix = prefix.replace("assert len(listing) == 270434", 'assert len(listing) == inputs["recursive_listing_raw"]["bytes"]')
prefix = prefix.replace('"9956472f63916f7aa78f9dcb46d30742a6ed44d807afdc33d5d3c1d9f21b3679"', 'inputs["recursive_listing_raw"]["sha256"]')
prefix = prefix.replace("len(files) == 3308", 'len(files) == inputs["blob_count"]')
assert not re.search(r"== (?:728|169674|270434|3308|379)\b|mygo|MyGo", prefix), "old repository constants survived"
body = (OUT / "inventory-body.py.txt").read_text(encoding="utf-8")
script = (prefix + body).encode()
destination = OUT / "audit-fluent-qt.py"
if destination.exists():
    assert destination.read_bytes() == script, "do not refresh the generated source auditor"
else:
    destination.write_bytes(script)
print(json.dumps({"input_sha256": sha256(data).hexdigest(), "auditor_sha256": sha256(script).hexdigest(),
    "source_navigation_sha256": inputs["source_navigation_sha256"], "counts_derived_from_actual_fluent_qt": True,
    "upstream_executed": False, "network": False}, indent=2))
