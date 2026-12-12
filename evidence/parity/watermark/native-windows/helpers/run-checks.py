"""Keep each native Watermark build attempt and its complete source identity."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

assert __debug__ and sys.platform == "win32"
ROOT = Path.cwd().resolve()
assert len(sys.argv) == 2 and sys.argv[1].isdigit()
OUT = ROOT / f"target/reference/watermark-apex-native-checks/checks-{int(sys.argv[1]):03d}"
OUT.mkdir(parents=True, exist_ok=False)

def source():
    names = subprocess.check_output(["rg", "--files", "crates", "src"], text=True).splitlines()
    names = {name.replace("\\", "/") for name in names if Path(name).suffix in (".rs", ".wgsl", ".toml")}
    return {name: sha256((ROOT / name).read_bytes()).hexdigest() for name in sorted(names | {"Cargo.toml", "Cargo.lock"})}

before = source()
(OUT / "source-before.json").write_text(json.dumps(before, indent=2) + "\n", encoding="utf-8")
base = ["--locked", "--offline", "-j1"]
commands = [
    ("runtime-tests", ["cargo", "test", *base, "-p", "apex-runtime", "--all-targets", "--all-features"]),
    ("runtime-clippy", ["cargo", "clippy", *base, "-p", "apex-runtime", "--all-targets", "--all-features", "--", "-D", "warnings"]),
    ("native-release-build", ["cargo", "build", *base, "--release", "-p", "apex-runtime", "--example", "watermark"]),
    ("owned-format", ["rustfmt", "--edition", "2024", "--check", "--config", "skip_children=true", "crates/apex-runtime/examples/watermark.rs"]),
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
        print((OUT / (name + ".txt")).read_text(encoding="utf-8")[-7000:], flush=True)
        sys.exit(result.returncode)
print("PASS stable source", len(before), "files", flush=True)
