"""Check the per-sample Galaxy catalog against the pinned upstream ZIP; no HTML is executed."""
import argparse
from collections import Counter
from hashlib import sha256
from io import BytesIO
from pathlib import Path
from zipfile import ZipFile

COMMIT = "adbd2adde0a299a3956ea288fb444ec01891ca41"
ARCHIVE_SIZE = 4_458_371
ARCHIVE_SHA256 = "4fad5b896f0b03f59c54667b3b6cec2ee8a7481e4e4e0350c9674f41ab87a321"
EXPECTED = {
    "Buttons": 1231,
    "Cards": 726,
    "loaders": 718,
    "Toggle-switches": 260,
    "Inputs": 226,
    "Forms": 180,
    "Checkboxes": 171,
    "Patterns": 103,
    "Radio-buttons": 102,
    "Tooltips": 62,
    "Notifications": 23,
}
CATALOG = Path(__file__).resolve().parents[1] / "evidence/parity/galaxy/catalog.sha256"


def build_catalog(archive_path):
    with archive_path.open("rb") as file:
        data = file.read(ARCHIVE_SIZE + 1)
    if len(data) != ARCHIVE_SIZE or sha256(data).hexdigest() != ARCHIVE_SHA256:
        raise ValueError(f"ZIP does not match Galaxy commit {COMMIT}")

    prefix = f"galaxy-{COMMIT}/"
    samples = {}
    counts = Counter()
    with ZipFile(BytesIO(data)) as archive:
        for entry in archive.infolist():
            if not entry.filename.endswith(".html"):
                continue
            path = entry.filename.removeprefix(prefix)
            category, _, name = path.partition("/")
            if category not in EXPECTED or "/" in name or path in samples:
                raise ValueError(f"Unexpected or duplicate sample: {entry.filename}")
            samples[path] = sha256(archive.read(entry)).hexdigest()
            counts[category] += 1
    if counts != EXPECTED:
        raise ValueError(f"Unexpected category counts: {dict(counts)}")
    return "".join(f"{samples[path]}  {path}\n" for path in sorted(samples)).encode("utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    args = parser.parse_args()
    try:
        expected = build_catalog(args.archive)
        if expected != CATALOG.read_bytes().replace(b"\r\n", b"\n"):
            raise ValueError(f"{CATALOG}: paths or source SHA-256 do not match the pinned ZIP")
    except (ValueError, OSError) as error:
        parser.exit(1, f"{error}\n")
    print(f"{len(expected.splitlines())} sample IDs verified; this does not check their implementations.")


if __name__ == "__main__":
    main()
