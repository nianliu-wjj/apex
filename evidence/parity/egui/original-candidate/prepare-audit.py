"""Prepare egui whole-repository offline verifier from the existing safe Rust scanner."""
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "target/reference/egui-inventory-proposed"
assert Path(__file__).resolve() == OUT / "prepare-audit.py"
source = (ROOT / "target/reference/nsh-inventory-proposed/audit-nsh.py").read_text()
for old, new in [
    ("NSH", "egui"), ("nsh", "egui"), ("longbridge/egui", "emilk/egui"), ("0.9.0", "0.38.0"), ("v0.38.0", "0.38.0"),
    ("24aaed6cad66d4456cbaae5145694dd9c1aafae0", "41b4e10d14ab9f0ca6cf19c0074a9c1f13813f9e"),
    ("8f8767c8e264361f276dce0026611173b047797c", "51c2841664178dddb10abbc0dd9d57fd35ac6a84"),
    ("29_146_580", "4_318_895"),
    ("5aca0e8e5c04e60955b9321de951fa7bf541b2b5b87b4a24ea156665e2a3b278", "927d4c1c3a0df3f73b6120d4414e5e46c6c52aab912305797cc92697ece5193e"),
    ("410ff1e050847de42cca8ee4fc8b80a5c9a9dbfee907b0880d7ce6ab4e8fb093", "1622b0882fdd9088f9797b8cc6562af72f8a247d4f21f3eee1a50991f71a4aa8"),
    ("46acc2c4a9b27738765d76aacc8fa28dc4e03721498c4558670b6537ed7b13ea", "782657b76a5853f9fea1c5bbf23c71f126c55e45794b244e46e3e506511e8d20"),
    ("len(commit) == 534", "len(commit) == 250"), ("len(bundle) == 200_393", "len(bundle) == 54_734"),
    ("len(trees) == 495", "len(trees) == 175"), ("len(listing) == 369_454", "len(listing) == 89_161"),
    ("1d5afbf6f0ceb9fb445503b8f9d471467580cf349106cd6eda1e4bcc13e69fd9", "92abc8a2bbfa08d53d19a691c26470c33b34c9a07d90697cbbefdd41376d460a"),
    ("len(files) == 3894", "len(files) == 936"), ("total == 81_504_474", "total == 10_494_123"),
    ("== 1626", "== 460"), ("== 1177", "== 0"), ("len(cargos) == 43", "len(cargos) == 50"), ("len(packages) == 2", "len(packages) == 0"),
    ('"tree_object_count": 495', '"tree_object_count": 175'), ('"rust_file_count": 1626', '"rust_file_count": 460'), ('"ts_tsx_file_count": 1177', '"ts_tsx_file_count": 0'),
    ('"nested_gpui_workspace": "crates/gpui is excluded from root workspace but its complete source and manifests are included",', '"repository_scope": "all fixed-commit files retained including crates/eframe, backends, tests, examples, assets and build tools",'),
    ('or path.startswith(("crates/egui-macros/", "crates/egui-bundler/", "crates/xtask/"))', 'or path.startswith(("xtask/", "scripts/")) or Path(path).suffix in (".sh", ".py", ".yml")'),
    ('path.startswith(("crates/egui-platform-", "crates/gpui/", "platform/"))', 'path.startswith(("crates/eframe/", "crates/egui-wgpu/", "crates/egui_glow/", "crates/egui-winit/", "examples/", "tests/"))'),
    ('        destination.write_bytes(data)\n', '        if destination.exists():\n            assert destination.read_bytes() == data, f"do not refresh existing inventory: {name}"\n        else:\n            destination.write_bytes(data)\n'),
]:
    assert old in source, old
    source = source.replace(old, new)
source = source.replace('"target_paths":', '"shader_and_asset_paths": sorted(path for path in files if Path(path).suffix in (".wgsl", ".glsl", ".ttf", ".png", ".gif", ".ico", ".webp", ".svg")),\n    "target_paths":')
source = source.replace('"candidate_reachability":', '"repository_and_published_crate_equivalence": "not_inferred",\n    "published_crate_source_commit": "21a8dcf42b84f2e8cbdcfd8b2b414488535d0d67",\n    "acquisition_descriptor_correction": "repository-tree-identity-corrected.json retains provenance; original descriptor unchanged",\n    "candidate_reachability":')
destination = OUT / "audit-egui.py"
assert not destination.exists()
destination.write_bytes(source.encode())
