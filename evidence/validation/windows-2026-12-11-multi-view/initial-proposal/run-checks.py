"""Record exact inputs for the integrated dynamic native ViewHost checks."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path.cwd().resolve()
assert (ROOT / "crates/apex-runtime/Cargo.toml").is_file() and __debug__
assert len(sys.argv) == 2 and sys.argv[1].isdigit()
OUT = ROOT / f"target/reference/runtime-multi-view-checks/round-{int(sys.argv[1]):03d}"
OUT.mkdir(parents=True, exist_ok=False)

def source():
    paths = subprocess.run(["rg", "--files", "crates", "src"], check=True,
                           text=True, stdout=subprocess.PIPE).stdout.splitlines()
    paths = [p.replace("\\", "/") for p in paths if Path(p).suffix in (".rs", ".wgsl", ".toml")]
    return {p: sha256((ROOT / p).read_bytes()).hexdigest()
            for p in sorted(set(paths + ["Cargo.toml", "Cargo.lock"]))}

before = source()
(OUT / "source-before.json").write_text(json.dumps(before, indent=2) + "\n", encoding="utf-8")
owned = [
    "crates/apex-platform/src/" + p for p in ("multi_window.rs", "multi_window_tests.rs", "lib.rs")
] + ["crates/apex-runtime/src/" + p for p in ("desktop.rs", "desktop_tests.rs", "view.rs", "lib.rs", "presenter.rs")]
owned += ["crates/apex-runtime/examples/multi_view.rs", "crates/apex-runtime/examples/multi_view_failure.rs"]
commands = [
    ("platform-runtime-tests", ["cargo", "test", "--locked", "--offline", "-j1", "-p", "apex-platform", "-p", "apex-runtime", "--all-targets", "--all-features"]),
    ("platform-runtime-clippy", ["cargo", "clippy", "--locked", "--offline", "-j1", "-p", "apex-platform", "-p", "apex-runtime", "--all-targets", "--all-features", "--", "-D", "warnings"]),
    ("probe-build", ["cargo", "build", "--locked", "--offline", "-j1", "-p", "apex-runtime", "--example", "multi_view", "--example", "multi_view_failure"]),
    ("owned-format", ["rustfmt", "--edition", "2024", "--check", "--config", "skip_children=true", *owned]),
]
records = []
for name, command in commands:
    with (OUT / (name + ".txt")).open("xb") as stream:
        result = subprocess.run(command, stdout=stream, stderr=subprocess.STDOUT)
    after = source()
    (OUT / "source-after.json").write_text(json.dumps(after, indent=2) + "\n", encoding="utf-8")
    records.append({"name": name, "command": command, "exit_code": result.returncode,
                    "source_unchanged": before == after,
                    "raw_sha256": sha256((OUT / (name + ".txt")).read_bytes()).hexdigest()})
    (OUT / "checks.json").write_text(json.dumps(records, indent=2) + "\n", encoding="utf-8")
    print(name, "exit=", result.returncode, "stable=", before == after, flush=True)
    assert before == after, "source changed during checks"
    if result.returncode:
        print((OUT / (name + ".txt")).read_text(encoding="utf-8")[-7000:], flush=True)
        sys.exit(result.returncode)
print("PASS stable source", len(before), "files", flush=True)
