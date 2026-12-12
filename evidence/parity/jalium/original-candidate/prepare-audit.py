"""Prepare deterministic whole-repository auditing from raw pinned acquisition inputs."""
from hashlib import sha256
import ast
import json
from pathlib import Path

OUT = Path(__file__).resolve().parent
ROOT = OUT.parents[2]
tree = json.loads((OUT / "repository-tree-identity.json").read_bytes())
archive = json.loads((OUT / "archive-receipt.json").read_bytes())
frozen = json.loads((OUT / "frozen-version-identity.json").read_bytes())
assert tree["repository"] == "VeryJokerJal/Jalium.UI" and tree["version"] == "26.11.2"
assert tree["commit"] == archive["commit"] == frozen["selected_framework"]["source_commit"] == "73d582762a99e6eec320739b0c79d530aeab16ff"
assert tree["submodules"] == [] and tree["blob_count"] == 5491


def put(name, raw):
    path = OUT / name
    assert not path.exists() and not path.is_symlink()
    path.write_bytes(raw.encode() if isinstance(raw, str) else raw)


cpp = (ROOT / "target/reference/fluent-qt-inventory-proposed/source-navigation.py").read_bytes()
assert sha256(cpp).hexdigest() == "e081475521a8e58c43c97a843991ad7d5de0cf49675b4ddec03a612a3e7ce31f"
put("cpp-navigation.py", cpp)
inputs = {"repository": tree["repository"], "version": tree["version"], "tag": tree["tag"], "commit": tree["commit"],
    "git_tree": tree["git_tree"], "annotated_tag": tree["annotated_tag"], "commit_raw": tree["commit_raw"],
    "all_tree_objects": tree["all_tree_objects"], "recursive_listing_raw": tree["recursive_listing_raw"],
    "blob_count": tree["blob_count"], "archive_file": archive["archive_file"], "archive_bytes": archive["archive_bytes"],
    "archive_sha256": archive["archive_sha256"], "archive_prefix": "Jalium.UI-" + tree["commit"],
    "scanner_sha256_lf": sha256((ROOT / "scripts/audit-gpui.py").read_bytes().replace(b"\r\n", b"\n")).hexdigest(),
    "source_navigation_sha256": sha256((OUT / "source-navigation.py").read_bytes()).hexdigest(),
    "cpp_navigation_sha256": sha256(cpp).hexdigest(),
    "frozen_version_identity_sha256": sha256((OUT / "frozen-version-identity.json").read_bytes()).hexdigest(),
    "raw_inputs": {name: {"bytes": len((OUT / name).read_bytes()), "sha256": sha256((OUT / name).read_bytes()).hexdigest()}
        for name in ("official-tag.raw", "official-commit.raw", "official-root-tree.raw", "official-git-trees.batch",
            "official-ls-tree.raw", "official-full-tree.json", "repository-tree-identity.json", "archive-receipt.json")},
    "source_identity_only": True, "functional_denominator": "not_established", "full_parity": "not_verified"}
input_raw = (json.dumps(inputs, indent=2) + "\n").encode()
put("repository-audit-inputs.json", input_raw)
text = (ROOT / "target/reference/fluent-qt-inventory-proposed/audit-fluent-qt.py").read_text(encoding="utf-8")
text = text[:text.index('\nmanifest = ')]
replacements = [
    ("Fluent-Qt's", "Jalium.UI's"), ("fluent-qt-inventory-proposed", "jalium-inventory-proposed"),
    ("audit-fluent-qt.py", "audit-jalium.py"),
    ("49000e22ebe6be454af1565600bb2a8dc1407c3afe7195cf24e3cf3c1db01b6d", sha256(input_raw).hexdigest()),
    ('entry.file_size <= 16 * 1024 * 1024', 'entry.file_size <= 64 * 1024 * 1024'),
    ('total <= 256 * 1024 * 1024', 'total <= 512 * 1024 * 1024'),
    ('b"tag v1.13.2"', 'b"tag v26.11.2"')]
for old, new in replacements:
    assert old in text, old
    text = text.replace(old, new)
text = text.replace('"frozen_fluent_qt_navigation"', '"frozen_jalium_source_navigation"')
addition = '''
cpp_navigation_path = OUT / "cpp-navigation.py"
assert sha256(cpp_navigation_path.read_bytes()).hexdigest() == inputs["cpp_navigation_sha256"]
cpp_spec = importlib.util.spec_from_file_location("frozen_cpp_navigation", cpp_navigation_path)
assert cpp_spec and cpp_spec.loader
cpp_navigation = importlib.util.module_from_spec(cpp_spec)
cpp_spec.loader.exec_module(cpp_navigation)
cpp_navigation.self_check()
'''
text = text.replace('navigation.self_check()\n', 'navigation.self_check()\n' + addition)
text += (OUT / "whole-body.py.in").read_text(encoding="utf-8")
ast.parse(text)
put("audit-jalium.py", text)
print(json.dumps({"script_sha256": sha256(text.encode()).hexdigest(), "input_sha256": sha256(input_raw).hexdigest(),
    "repository": tree["repository"], "commit": tree["commit"], "whole_blob_count": tree["blob_count"]}, indent=2))
