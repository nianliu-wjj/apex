"""Read-only frozen target artifact set and bytes verification."""
from hashlib import sha256
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent


def verify(root):
    metadata = json.loads((root / "artifact-manifest.json").read_bytes())
    expected = {row["path"]: row for row in metadata["files"]}
    if len(expected) != len(metadata["files"]):
        raise ValueError("duplicate artifact path")
    actual = set()
    for path in root.rglob("*"):
        if path.is_symlink() or not path.resolve().is_relative_to(root.resolve()):
            raise ValueError("artifact escaped or is a symlink")
        if not path.is_file() or path == root / "artifact-manifest.json":
            continue
        name = path.relative_to(root).as_posix()
        actual.add(name)
        raw = path.read_bytes()
        row = expected.get(name)
        if row is None or row["bytes"] != len(raw) or row["sha256"] != sha256(raw).hexdigest():
            raise ValueError("artifact identity differs: " + name)
    if actual != set(expected):
        raise ValueError("artifact file set differs")
    return {"artifact_count": len(expected), "all_artifact_bytes_verified": True,
            "manifest_sha256": sha256((root / "artifact-manifest.json").read_bytes()).hexdigest(),
            "feature_coverage": "not_verified", "performance_acceptance": None}


if __name__ == "__main__":
    print(json.dumps(verify(HERE), indent=2))
