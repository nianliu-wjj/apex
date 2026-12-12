"""Keep each scoped-channel integration attempt with complete stable source inputs."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

assert __debug__ and sys.platform == "win32" and len(sys.argv) == 2 and sys.argv[1].isdigit()
ROOT = Path.cwd().resolve()
OUT = ROOT / f"target/reference/floem-scoped-checks/round-{int(sys.argv[1]):03d}"
OUT.mkdir(parents=True, exist_ok=False)

def source():
    names = subprocess.check_output(["rg", "--files", "crates", "src"], text=True).splitlines()
    names = {name.replace("\\", "/") for name in names if Path(name).suffix in (".rs", ".wgsl", ".toml")}
    return {name: sha256((ROOT / name).read_bytes()).hexdigest() for name in sorted(names | {"Cargo.toml", "Cargo.lock"})}

before = source()
(OUT / "source-before.json").write_text(json.dumps(before, indent=2) + "\n", encoding="utf-8")
base = ["--locked", "--offline", "-j1"]
packages = ["-p", "apex-reactive", "-p", "apex-runtime", "-p", "apex-components", "-p", "apex-app"]
owned = [
    "crates/apex-reactive/src/cascade.rs", "crates/apex-reactive/src/reactive.rs",
    "crates/apex-reactive/tests/cascade_and_bridges.rs", "crates/apex-reactive/tests/scoped_signal.rs",
    "crates/apex-runtime/src/lib.rs", "crates/apex-runtime/src/view.rs", "crates/apex-runtime/src/ext_event.rs",
    "crates/apex-runtime/src/ext_event_tests.rs", "crates/apex-runtime/tests/scoped_channels.rs",
    "crates/apex-runtime/examples/scoped_multi_view.rs",
]
commands = [
    ("type-check", ["cargo", "check", *base, *packages, "--all-targets", "--all-features"]),
    ("regression-tests", ["cargo", "test", *base, *packages, "--all-targets", "--all-features"]),
    ("clippy", ["cargo", "clippy", *base, *packages, "--all-targets", "--all-features", "--", "-D", "warnings"]),
    ("scoped-native-build", ["cargo", "build", *base, "-p", "apex-runtime", "--example", "scoped_multi_view"]),
    ("fluent-native-build", ["cargo", "build", *base, "-p", "apex-app", "--features", "i18n-fluent", "--example", "fluent_multi_view"]),
    ("owned-format", ["rustfmt", "--edition", "2024", "--check", "--config", "skip_children=true", *owned]),
]
records = []
for name, command in commands:
    with (OUT / (name + ".txt")).open("xb") as stream:
        result = subprocess.run(command, stdout=stream, stderr=subprocess.STDOUT)
    after = source()
    (OUT / "source-after.json").write_text(json.dumps(after, indent=2) + "\n", encoding="utf-8")
    record = {"name": name, "command": command, "exit_code": result.returncode, "source_unchanged": before == after,
              "raw_sha256": sha256((OUT / (name + ".txt")).read_bytes()).hexdigest()}
    records.append(record)
    (OUT / "checks.json").write_text(json.dumps(records, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(record), flush=True)
    assert before == after, "source changed while checking"
    if result.returncode:
        print((OUT / (name + ".txt")).read_text(encoding="utf-8")[-8000:], flush=True)
        sys.exit(result.returncode)
print("PASS stable source", len(before), "files", flush=True)
