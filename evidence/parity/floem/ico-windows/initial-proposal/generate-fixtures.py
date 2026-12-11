"""Generate inert ICO regression fixtures with Python stdlib; no Rust codec is executed."""
from hashlib import sha256
import json
from pathlib import Path
import struct
import zlib

OUT = Path(__file__).resolve().parent
assert OUT.name == "ico-proposal" and OUT.parent.name == "floem-inventory-proposed"
DEST = OUT / "files/crates/apex-assets/tests/fixtures"
DEST.mkdir(parents=True, exist_ok=True)

def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

def png(width, height, pixels):
    assert len(pixels) == width * height * 4
    rows = b"".join(b"\0" + pixels[y * width * 4:(y + 1) * width * 4] for y in range(height))
    header = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
            + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))

def ico(payload, directory_width, directory_height):
    return (struct.pack("<HHH", 0, 1, 1)
            + struct.pack("<BBBBHHII", directory_width, directory_height, 0, 0, 1, 32, len(payload), 22)
            + payload)

pixels = bytes([255, 0, 0, 128, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 0])
dib = (struct.pack("<IiiHHIIiiII", 40, 2, 4, 1, 32, 0, 16, 0, 0, 0, 0)
       + bytes([255, 0, 0, 255, 0, 255, 255, 255, 0, 0, 255, 128, 0, 255, 0, 255])
       + bytes([0x40, 0, 0, 0, 0, 0, 0, 0]))
fixtures = {
    "swatch-png.ico": (ico(png(2, 2, pixels), 2, 2), "2x2 RGBA PNG entry; top red alpha128/green, bottom blue/yellow alpha0"),
    "swatch-dib.ico": (ico(dib, 2, 2), "2x2 bottom-up 32-bit DIB, doubled height4, bottom-right AND mask bit; same RGBA"),
    "oversized-png.ico": (ico(png(4097, 1, bytes(4097 * 4)), 0, 1), "Deliberately oversized embedded PNG 4097x1; directory width0 encodes256; axis-limit mutant"),
}
records = []
for name, (content, meaning) in fixtures.items():
    path = DEST / name
    assert path.resolve().is_relative_to(OUT)
    if path.exists():
        assert path.read_bytes() == content, name
    else:
        path.write_bytes(content)
    records.append({"path": f"files/crates/apex-assets/tests/fixtures/{name}",
                    "bytes": len(content), "sha256": sha256(content).hexdigest(), "meaning": meaning})
(OUT / "fixture-identity.json").write_text(json.dumps({"generator": "Python stdlib struct/zlib; no image crate encoder or decoder",
    "expected_rgba": list(pixels), "fixtures": records}, indent=2) + "\n", encoding="utf-8", newline="\n")
print(json.dumps(records, indent=2))
