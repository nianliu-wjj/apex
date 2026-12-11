"""Prepare a complete MyGo audit; derive all project counts from actual fixed archive/tree metadata."""
import ast
from hashlib import sha256
import json
from pathlib import Path
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "target/reference/mygo-inventory-proposed"
identity = json.loads((OUT / "repository-tree-identity.json").read_bytes())
freeze = json.loads((OUT / "frozen-version-identity.json").read_bytes())
record = freeze["selected_framework"]
receipt = json.loads((OUT / "archive-receipt.json").read_bytes())
assert identity["repository"] == "egoist/mygo" and record["repository"] == "https://github.com/egoist/mygo"
assert identity["tag"] == record["tag"] == "v0.11.1" and identity["version"] == record["version"] == "0.11.1"
assert identity["commit"] == record["source_commit"] == "a6b1443931c10e6308c5fec726ec9544ee54bba5"
prefix = "mygo-" + identity["commit"] + "/"
with ZipFile(OUT / receipt["file"]) as archive:
    entries = [entry for entry in archive.infolist() if not entry.is_dir()]
    assert all(entry.filename.startswith(prefix) for entry in entries)
    paths = [entry.filename[len(prefix):] for entry in entries]
    assert len(set(paths)) == len(paths) == identity["blob_count"]
    data = {"files": len(paths), "source_bytes": sum(entry.file_size for entry in entries),
        "go_files": sum(path.endswith(".go") for path in paths), "ts_tsx_files": sum(path.endswith((".ts", ".tsx")) for path in paths),
        "metadata_counts": {name: sum(Path(path).name in basenames for path in paths) for name, basenames in {
            "go_modules": ("go.mod",), "go_sums": ("go.sum", "go.work.sum"), "go_work": ("go.work",),
            "cargo_manifests": ("Cargo.toml",), "package_json": ("package.json",)}.items()}}
assert (OUT / receipt["file"]).stat().st_size == receipt["archive_bytes"]
source = (ROOT / "target/reference/viva-inventory-proposed/audit-viva.py").read_text(encoding="utf-8")
source = source.replace("Viva", "MyGo").replace("viva", "mygo").replace("mygoui/mygo", "egoist/mygo")
replacements = [
    ("92ab4d138411f2c306450e58c820b96bfad12473", identity["commit"]),
    ("77ccbfbdab5453c9933a01751dd852966193a7c1", identity["git_tree"]),
    ("16_469_619", str(receipt["archive_bytes"])),
    ("6556f874d5317377de0a7397634c4b8bc544953012f9b88d6533908c3511c18a", receipt["archive_sha256"]),
    ("b4c9c56443443dac18911463f944877e2cef7f2d291dedc3acdbc8f65c125f98", identity["commit_raw"]["sha256"]),
    ("5146cde9921699953bbceac454a90f7a8c2c191e818bad10b5817afa774cfb1f", identity["all_tree_objects"]["sha256"]),
    ("len(commit) == 531", "len(commit) == " + str(identity["commit_raw"]["bytes"])),
    ("len(bundle) == 173_424", "len(bundle) == " + str(identity["all_tree_objects"]["bytes"])),
    ("len(trees) == 277", "len(trees) == " + str(identity["all_tree_objects"]["count"])),
    ("len(listing) == 284_813", "len(listing) == " + str(identity["recursive_listing_raw"]["bytes"])),
    ("630d0cf82a5eb0da3073a164f2b65161d1bc3fa34f54da28bc818c15c40f779f", identity["recursive_listing_raw"]["sha256"]),
    ("len(files) == 3320", "len(files) == " + str(data["files"])),
    ("total == 37_177_923", "total == " + str(data["source_bytes"])),
    ('sum(path.endswith(".go") for path in files) == 2784', 'sum(path.endswith(".go") for path in files) == ' + str(data["go_files"])),
    ('sum(path.endswith((".ts", ".tsx")) for path in files) == 26', 'sum(path.endswith((".ts", ".tsx")) for path in files) == ' + str(data["ts_tsx_files"])),
    ('"version": "0.6.12", "tag": "v0.6.12"', '"version": "0.11.1", "tag": "v0.11.1"'),
    ('REA Atlas v0.6.9 counts and old benchmark claims are not inherited as v0.6.12 parity evidence',
        'MyGo REA v0.11.1 uses a different local commit and counts; old benchmark claims are not inherited as fixed-tag parity evidence'),
    ('"tree_object_count": 277', '"tree_object_count": ' + str(identity["all_tree_objects"]["count"])),
    ('"go_file_count": 2784', '"go_file_count": sum(path.endswith(".go") for path in files)'),
    ('assert len(modules) == 3 and len(sums) == 3 and not works and not cargos and len(packages) == 2',
        'assert {"go_modules": len(modules), "go_sums": len(sums), "go_work": len(works), "cargo_manifests": len(cargos), "package_json": len(packages)} == ' + repr(data["metadata_counts"])),
    ('path.startswith(("internal/platform/", "window/", "softscene/", "raster/"))',
        'path.startswith(("internal/platform/", "internal/darwin/", "internal/linux/", "internal/windows/", "internal/web/", "internal/render/", "internal/scene/", "internal/text/", "internal/vec/", "native/", "audio/", "ffi/"))'),
    ('path.startswith(("cmd/", "tools/", "scripts/", "website/"))', 'path.startswith(("cmd/", "tools/", "scripts/", "website/", "packages/", ".github/", "native/", "plugins/"))'),
    ('(".m", ".h", ".c", ".metal", ".metallib", ".hlsl", ".dxbc", ".glsl", ".spv", ".vert", ".frag")',
        '(".m", ".h", ".c", ".metal", ".metallib", ".hlsl", ".dxbc", ".glsl", ".spv", ".vert", ".frag", ".vs", ".fs", ".kage", ".kt", ".kts", ".swift", ".zig", ".s", ".S")'),
    ('".m", ".metal", ".hlsl", ".glsl", ".vert", ".frag"):', '".m", ".metal", ".hlsl", ".glsl", ".vert", ".frag", ".vs", ".fs", ".kage", ".kt", ".kts", ".zig"):'),
]
for old, new in replacements:
    assert old in source, old
    source = source.replace(old, new)
old = '"committed_binary_candidates_never_executed": sorted(path for path in files if Path(path).suffix in (".test", ".metallib", ".dxbc", ".spv")),'
assert old in source
source = source.replace(old, '"committed_binary_candidates_never_executed": sorted(path for path in files if Path(path).suffix in (".test", ".metallib", ".dxbc", ".spv", ".wasm", ".o", ".obj", ".a", ".lib", ".dll", ".dylib", ".so", ".exe")),\n    "vendor_and_third_party_paths": sorted(path for path in files if path.startswith(("vendor/", "third_party/", "third-party/")) or "/vendor/" in path or "/third_party/" in path),')
assert 'module github.com/egoist/mygo' in source
assert "0.6.12" not in source and "mygoui" not in source and "2784" not in source and "3320" not in source
media_replacements = [('directories = {}\n', 'def media_fixture(path, content):\n    """Identify only packet-valid MPEG-TS files under the video fixture tree."""\n    return (path.startswith("ui/video/testdata/") and path.endswith(".ts")\n        and len(content) >= 188 and len(content) % 188 == 0\n        and all(content[offset] == 0x47 for offset in range(0, len(content), 188)))\n\nassert media_fixture("ui/video/testdata/synthetic.ts", bytes([0x47]) + bytes(187))\nassert not media_fixture("packages/a.ts", bytes([0x47]) + bytes(187))\nassert not media_fixture("ui/video/testdata/synthetic.ts", b"export function Go() {}")\nassert not media_fixture("ui/video/testdata/synthetic.ts", bytes([0x47]) + bytes(188))\nassert not media_fixture("ui/video/testdata/synthetic.ts", bytes([0x47]) + bytes(187) + bytes(188))\nmedia_fixtures = []\ndirectories = {}\n'), ('    if suffix == ".go":\n', '    if media_fixture(path, content):\n        media_fixtures.append({"path": path, "bytes": len(content), "sha256": digest,\n            "format": "MPEG transport stream fixture", "packet_bytes": 188,\n            "packet_count": len(content) // 188, "all_packet_sync_bytes_verified": True})\n    elif suffix == ".go":\n'), ('metadata = {"go_modules": modules,', 'metadata = {"media_fixtures": media_fixtures, "go_modules": modules,'), ('    "suffix_counts": dict(sorted(Counter(Path(path).suffix for path in files).items())),', '    "ts_tsx_suffix_file_count": sum(path.endswith((".ts", ".tsx")) for path in files),\n    "typescript_tsx_source_file_count": sum(languages[suffix] for suffix in (".ts", ".tsx")),\n    "mpeg_transport_stream_fixture_count": len(media_fixtures),\n    "suffix_counts": dict(sorted(Counter(Path(path).suffix for path in files).items())),')]
for old, new in media_replacements:
    assert source.count(old) == 1, old
    source = source.replace(old, new)
ast.parse(source)
destination = OUT / "audit-mygo.py"
assert not destination.exists()
destination.write_bytes(source.encode("utf-8"))
destination = OUT / "audit-input-identity.json"
assert not destination.exists()
destination.write_bytes((json.dumps({"derived_from_actual_complete_archive_metadata": data,
    "identity_source": "repository-tree-identity.json", "identity_sha256": sha256((OUT / "repository-tree-identity.json").read_bytes()).hexdigest(),
    "archive_receipt_sha256": sha256((OUT / "archive-receipt.json").read_bytes()).hexdigest(),
    "audit_script_sha256": sha256(source.encode()).hexdigest(), "archive_blobs_not_yet_verified_in_preparation": True}, indent=2) + "\n").encode())
print(json.dumps(data, indent=2))
