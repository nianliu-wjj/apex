"""Preserve the failed scanner bytes and fix only proven MPEG-TS fixtures."""
import ast
from hashlib import sha256
import json
from pathlib import Path

OUT = Path(__file__).resolve().parent
script = OUT / "audit-mygo.py"
old = script.read_bytes()
record = json.loads((OUT / "checks/whole-initial-write.json").read_bytes())
assert sha256(old).hexdigest() == record["script_sha256"]
snapshot = OUT / "checks/whole-initial-write-script.py.raw"
assert not snapshot.exists()
snapshot.write_bytes(old)
definition = '''def media_fixture(path, content):
    """Identify only packet-valid MPEG-TS files under the video fixture tree."""
    return (path.startswith("ui/video/testdata/") and path.endswith(".ts")
        and len(content) >= 188 and len(content) % 188 == 0
        and all(content[offset] == 0x47 for offset in range(0, len(content), 188)))

assert media_fixture("ui/video/testdata/synthetic.ts", bytes([0x47]) + bytes(187))
assert not media_fixture("packages/a.ts", bytes([0x47]) + bytes(187))
assert not media_fixture("ui/video/testdata/synthetic.ts", b"export function Go() {}")
assert not media_fixture("ui/video/testdata/synthetic.ts", bytes([0x47]) + bytes(188))
assert not media_fixture("ui/video/testdata/synthetic.ts", bytes([0x47]) + bytes(187) + bytes(188))
media_fixtures = []
'''
replacements = [
    ('directories = {}\n', definition + 'directories = {}\n'),
    ('    if suffix == ".go":\n', '''    if media_fixture(path, content):
        media_fixtures.append({"path": path, "bytes": len(content), "sha256": digest,
            "format": "MPEG transport stream fixture", "packet_bytes": 188,
            "packet_count": len(content) // 188, "all_packet_sync_bytes_verified": True})
    elif suffix == ".go":
'''),
    ('metadata = {"go_modules": modules,', 'metadata = {"media_fixtures": media_fixtures, "go_modules": modules,'),
    ('    "suffix_counts": dict(sorted(Counter(Path(path).suffix for path in files).items())),', '''    "ts_tsx_suffix_file_count": sum(path.endswith((".ts", ".tsx")) for path in files),
    "typescript_tsx_source_file_count": sum(languages[suffix] for suffix in (".ts", ".tsx")),
    "mpeg_transport_stream_fixture_count": len(media_fixtures),
    "suffix_counts": dict(sorted(Counter(Path(path).suffix for path in files).items())),'''),
]
source = old.decode("utf-8")
for before, after in replacements:
    assert source.count(before) == 1, before
    source = source.replace(before, after)
ast.parse(source)
script.write_bytes(source.encode())
# Keep the preparation helper replayable without overwriting its historical record.
generator = OUT / "prepare-audit.py"
before = generator.read_bytes()
generator_snapshot = OUT / "checks/prepare-audit-before-media.py.raw"
assert not generator_snapshot.exists()
generator_snapshot.write_bytes(before)
insertion = "\n".join([
    'media_replacements = ' + repr(replacements),
    'for old, new in media_replacements:',
    '    assert source.count(old) == 1, old',
    '    source = source.replace(old, new)',
]) + "\n"
generator_source = before.decode().replace("ast.parse(source)\n", insertion + "ast.parse(source)\n")
ast.parse(generator_source)
generator.write_bytes(generator_source.encode())
correction = {"initial_failure_preserved": True, "failed_script_sha256": sha256(old).hexdigest(),
    "corrected_script_sha256": sha256(source.encode()).hexdigest(),
    "scope": "all blobs still retained; only packet-valid ui/video/testdata/*.ts excluded from TypeScript lexical scanning",
    "source_references": ["ui/video/video_test.go:278", "ui/video/video_test.go:375", "ui/video/matrix_test.go:78", "ui/video/avf_darwin.go:832"],
    "upstream_executed": False}
destination = OUT / "checks/media-classification-correction.json"
assert not destination.exists()
destination.write_bytes((json.dumps(correction, indent=2) + "\n").encode())
print(json.dumps(correction, indent=2))
