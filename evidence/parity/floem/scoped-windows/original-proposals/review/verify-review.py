"""Read-only frozen review identity and exact patch reconstruction; no builds/native."""

import argparse
import ast
import hashlib
import json
import re
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
ORIGINAL = HERE.parent / "floem-scoped-channel-proposed"


def sha(data):
    return hashlib.sha256(data).hexdigest()


def canonical(data):
    return data.replace(b"\r\n", b"\n").decode("utf-8")


def apply(before, raw):
    result = dict(before)
    lines = canonical(raw).splitlines(keepends=True)
    index = 0
    changed = set()
    while index < len(lines):
        assert lines[index].startswith("--- "), lines[index]
        old_name = lines[index][4:].strip()
        index += 1
        assert lines[index].startswith("+++ b/"), lines[index]
        path = lines[index][6:].strip()
        assert path not in changed
        changed.add(path)
        assert old_name == "/dev/null" or old_name == "a/" + path
        source = before.get(path, "").splitlines(keepends=True)
        if old_name == "/dev/null":
            assert path not in before
        else:
            assert path in before
        position = 0
        target = []
        index += 1
        while index < len(lines) and lines[index].startswith("@@ "):
            match = re.fullmatch(r"@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@.*\n", lines[index])
            assert match, lines[index]
            old_start, old_count, _, new_count = match.groups()
            old_count = int(old_count or "1")
            new_count = int(new_count or "1")
            start = int(old_start) - 1 if old_count else int(old_start)
            assert position <= start <= len(source)
            target.extend(source[position:start])
            position = start
            index += 1
            consumed = 0
            produced = 0
            while index < len(lines) and not lines[index].startswith(("@@ ", "--- ")):
                line = lines[index]
                assert line[0] in " +-", line
                if line[0] in " -":
                    assert position < len(source) and source[position] == line[1:], (path, position, line)
                    position += 1
                    consumed += 1
                if line[0] in " +":
                    target.append(line[1:])
                    produced += 1
                index += 1
            assert (consumed, produced) == (old_count, new_count), path
        target.extend(source[position:])
        result[path] = "".join(target)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest-sha256")
    parser.add_argument("--current-source", choices=["base", "candidate"])
    args = parser.parse_args()
    manifest_path = HERE / "manifest.json"
    if manifest_path.exists():
        raw = manifest_path.read_bytes()
        if args.manifest_sha256:
            assert sha(raw) == args.manifest_sha256
        manifest = json.loads(raw)
        entries = manifest["artifacts"]
        members = {item["path"] for item in entries}
        assert len(members) == len(entries) == manifest["artifact_count"]
        assert members | {"manifest.json"} == {
            item.relative_to(HERE).as_posix() for item in HERE.rglob("*") if item.is_file()
        }
        for item in entries:
            path = (HERE / item["path"]).resolve()
            assert path.is_relative_to(HERE)
            data = path.read_bytes()
            assert len(data) == item["bytes"] and sha(data) == item["sha256"], item["path"]
    elif args.manifest_sha256:
        raise AssertionError("external lock requires manifest")
    else:
        manifest = None
    old_raw = (ORIGINAL / "manifest.json").read_bytes()
    observed = (HERE / "observed/original-manifest.json").read_bytes()
    assert old_raw == observed
    old = json.loads(old_raw)
    members = {item["path"] for item in old["artifacts"]}
    assert members | {"manifest.json"} == {
        item.relative_to(ORIGINAL).as_posix() for item in ORIGINAL.rglob("*") if item.is_file()
    }
    for item in old["artifacts"]:
        data = (ORIGINAL / item["path"]).read_bytes()
        assert len(data) == item["bytes"] and sha(data) == item["sha256"], item["path"]
    base = {}
    for path in (HERE / "observed/current-source").rglob("*.rs"):
        name = path.relative_to(HERE / "observed/current-source").as_posix()
        base[name] = canonical(path.read_bytes())
        assert base[name] == canonical((ORIGINAL / "raw-base" / name).read_bytes())
    queued = apply(base, (HERE / "observed/queued-cleanup.patch").read_bytes())
    queued = apply(queued, (HERE / "queued-review.patch").read_bytes())
    scoped = apply(base, (HERE / "observed/scoped.patch").read_bytes())
    scoped = apply(scoped, (HERE / "scoped-notification-review.patch").read_bytes())
    scoped = apply(scoped, (HERE / "scoped-graph-review.patch").read_bytes())
    merged = dict(queued)
    merged.update({name: text for name, text in scoped.items() if name not in base or text != base[name]})
    combined = apply(base, (HERE / "combined-production.patch").read_bytes())
    assert merged == combined
    entries = json.loads((HERE / "review-source.json").read_bytes())
    assert len(entries) == len(combined) == 9
    for item in entries:
        data = (HERE / "candidate" / item["path"]).read_bytes()
        assert len(data) == item["bytes"] and sha(data) == item["lf_sha256"]
        assert data.decode("utf-8") == combined[item["path"]]
        if args.current_source == "candidate":
            assert canonical((ROOT / item["path"]).read_bytes()) == combined[item["path"]]
    if args.current_source == "base":
        for name, text in base.items():
            assert canonical((ROOT / name).read_bytes()) == text
    for path in HERE.glob("*.py"):
        ast.parse(path.read_text(encoding="utf-8"))
    tests = {
        name: len(re.findall(r"(?m)^#\[test\]$", text))
        for name, text in combined.items() if name.endswith(("tests.rs", "scoped_signal.rs", "scoped_channels.rs", "cascade_and_bridges.rs"))
    }
    print(json.dumps({
        "passed": True, "patch_reconstruction_equal": True,
        "candidate_paths": len(combined), "existing_bases": len(base),
        "original_artifacts_verified": len(old["artifacts"]),
        "original_manifest_sha256": sha(old_raw), "rust_test_definitions_prepared_not_executed": tests,
        "review_manifest_sha256": sha(manifest_path.read_bytes()) if manifest else None,
        "files_written": 0, "cargo_executed": False, "native_executed": False,
        "full_floem_verified": False, "performance_verified": False,
    }, indent=2))


if __name__ == "__main__":
    main()
