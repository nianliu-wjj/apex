"""Freeze target-only proposal and static checks; no Cargo/native/production edits."""

import difflib
import hashlib
import json
from pathlib import Path
import re
import subprocess


HERE = Path(__file__).resolve().parent
ROOT = next(path for path in HERE.parents if (path / "Cargo.toml").is_file())
FLOEM = ROOT / "target/reference/floem-inventory-proposed"
REPO = FLOEM / "repository-source/floem-574638db95a4cf898f6156fa1db375de7a1d49c3"


def write(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)


def encoded(value):
    return (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")


def identity(path, data):
    return {"path": path, "bytes": len(data), "sha256": hashlib.sha256(data).hexdigest(),
            "lf_sha256": hashlib.sha256(data.replace(b"\r\n", b"\n")).hexdigest()}


def restore_initial(patch, bases):
    lines = patch.splitlines(keepends=True)
    files = {}
    index = 0
    while index < len(lines):
        assert lines[index].startswith("--- ")
        old_name = lines[index][4:].strip()
        name = lines[index + 1][4:].strip().removeprefix("b/")
        index += 2
        old = bases.get(name, "").splitlines(keepends=True)
        if old_name == "/dev/null": assert not old
        output = []
        position = 0
        while index < len(lines) and not lines[index].startswith("--- "):
            match = re.match(r"@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@", lines[index])
            assert match, lines[index]
            start = max(0, int(match[1]) - 1)
            output.extend(old[position:start])
            position = start
            index += 1
            while index < len(lines) and not lines[index].startswith(("@@ ", "--- ")):
                line = lines[index]
                assert line[0] in " +-"
                if line[0] in " -":
                    assert old[position] == line[1:], name
                    position += 1
                if line[0] in " +": output.append(line[1:])
                index += 1
        output.extend(old[position:])
        files[name] = "".join(output)
    return files


def run_check(name, args):
    result = subprocess.run(args, cwd=ROOT, capture_output=True, check=False)
    write(HERE / "checks" / f"{name}.stdout.txt", result.stdout)
    write(HERE / "checks" / f"{name}.stderr.txt", result.stderr)
    return {"name": name, "argv": args, "exit_code": result.returncode}


def main():
    assert not (HERE / "manifest.json").exists(), "frozen target must not be rewritten"
    bases = {path.relative_to(HERE / "raw-base").as_posix(): path.read_bytes().replace(b"\r\n", b"\n").decode()
             for path in (HERE / "raw-base").rglob("*.rs")}
    initial_all = {}
    final_all = {}
    for group in ["scoped", "queued-cleanup"]:
        initial_patch = (HERE / f"{group}.patch").read_bytes()
        write(HERE / "initial-proposal" / f"{group}.patch", initial_patch)
        write(HERE / "initial-proposal" / f"{group}-source.json", (HERE / f"{group}-source.json").read_bytes())
        initial = restore_initial(initial_patch.decode(), bases)
        initial_all.update(initial)
        for path, source in initial.items(): write(HERE / "initial-source" / path, source.encode())
        files = {path.relative_to(HERE / group).as_posix(): path.read_text(encoding="utf-8")
                 for path in (HERE / group).rglob("*.rs")}
        final_all.update(files)
        patch = ""
        for path, source in sorted(files.items()):
            patch += "".join(difflib.unified_diff(bases.get(path, "").splitlines(keepends=True), source.splitlines(keepends=True),
                                               fromfile="a/" + path if path in bases else "/dev/null", tofile="b/" + path))
        write(HERE / f"{group}.patch", patch.encode())
        write(HERE / f"{group}-source.json", encoded([identity(path, source.encode()) for path, source in sorted(files.items())]))
    migration = ""
    for path in sorted(set(initial_all) | set(final_all)):
        migration += "".join(difflib.unified_diff(initial_all.get(path, "").splitlines(keepends=True), final_all.get(path, "").splitlines(keepends=True),
                                              fromfile="initial/" + path if path in initial_all else "/dev/null", tofile="final/" + path))
    write(HERE / "initial-to-final.patch", migration.encode())
    example = (HERE / "native-example.rs").read_text(encoding="utf-8")
    patch = "".join(difflib.unified_diff([], example.splitlines(keepends=True), fromfile="/dev/null", tofile="b/crates/apex-runtime/examples/scoped_channel.rs"))
    write(HERE / "native-example.patch", patch.encode())
    sources = [FLOEM / "crate-source/floem-0.2.0/src/ext_event.rs"] + [REPO / f"reactive/src/{name}.rs" for name in ["read", "write", "scope", "signal"]]
    refs = []
    for path in sources:
        data = path.read_bytes()
        name = path.relative_to(FLOEM).as_posix()
        write(HERE / "reference-source" / name, data)
        refs.append(identity(name, data))
    studied = ["crates/apex-reactive/src/owner.rs", "crates/apex-reactive/src/graph.rs", "crates/apex-runtime/src/desktop.rs"]
    for path in studied:
        data = (ROOT / path).read_bytes()
        write(HERE / "studied-source" / path, data)
        refs.append(identity(path, data))
    write(HERE / "reference-source.json", encoded({"cutoff": "2026-12-11", "prepared_date": "2026-12-12",
          "floem_version": "0.2.0", "floem_commit": "574638db95a4cf898f6156fa1db375de7a1d49c3",
          "authority": "local frozen primary source from previously archived Floem inventory; no new upstream execution/download", "files": refs}))
    checks = []
    all_rs = [str(HERE / group / path) for group in ["scoped", "queued-cleanup"]
              for path in [p.relative_to(HERE / group) for p in (HERE / group).rglob("*.rs")]]
    checks.append(run_check("rustfmt-final", ["rustfmt", "--edition", "2024", "--config", "skip_children=true", "--check"] + all_rs + [str(HERE / "native-example.rs")]))
    for group in ["scoped", "queued-cleanup", "native-example"]:
        checks.append(run_check(f"apply-{group}", ["git", "apply", "--check", str(HERE / f"{group}.patch")]))
    checks.append(run_check("queued-symbol-callers", ["rg", "-n", "QueuedChannel|QueuedSender|QueuedSubscription|drain_on_ui_thread", "crates", "--glob", "*.rs"]))
    scripts = list(HERE.glob("*.py"))
    for path in scripts: compile(path.read_bytes(), str(path), "exec")
    current = []
    for entry in json.loads((HERE / "base-source.json").read_bytes()):
        data = (ROOT / entry["path"]).read_bytes()
        current.append({"path": entry["path"], "current_sha256": hashlib.sha256(data).hexdigest(),
                        "current_lf_sha256": hashlib.sha256(data.replace(b"\r\n", b"\n")).hexdigest(),
                        "base_lf_matches": hashlib.sha256(data.replace(b"\r\n", b"\n")).hexdigest() == entry["lf_sha256"]})
    write(HERE / "checks/static-checks.json", encoded({"commands": checks, "python_compile_scripts": len(scripts),
          "python_compile_passed": True, "current_base": current, "proposed_test_counts": {"ext_event": 9, "reactive": 4, "public_ui": 2, "queued_cleanup": 3},
          "tests_executed": 0, "native_runs": 0, "cargo_executed": False, "production_applied": False,
          "performance_verified": False, "full_floem_verified": False}))
    entries = []
    for path in sorted(HERE.rglob("*")):
        if path.is_file(): entries.append(identity(path.relative_to(HERE).as_posix(), path.read_bytes()))
    manifest = {"schema": 1, "scope": "static Floem scoped-event and independent queued-cleanup proposals",
                "production_applied": False, "cargo_executed": False, "native_executed": False,
                "full_floem_verified": False, "performance_verified": False, "artifact_count": len(entries),
                "artifact_bytes": sum(e["bytes"] for e in entries), "artifacts": entries}
    data = encoded(manifest)
    write(HERE / "manifest.json", data)
    print(json.dumps({"artifact_count": len(entries), "artifact_bytes": manifest["artifact_bytes"],
                      "manifest_bytes": len(data), "manifest_sha256": hashlib.sha256(data).hexdigest(),
                      "command_exits": [{"name": c["name"], "exit_code": c["exit_code"]} for c in checks],
                      "base_all_match": all(e["base_lf_matches"] for e in current)}, indent=2))


if __name__ == "__main__":
    main()
