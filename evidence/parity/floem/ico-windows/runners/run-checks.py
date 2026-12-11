"""Record the ICO feature checks without replacing any previous run."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path.cwd().resolve()
assert __debug__ and sys.platform == "win32" and len(sys.argv) == 2 and sys.argv[1].isdigit()
OUT = ROOT / f"target/reference/ico-windows-checks/round-{int(sys.argv[1]):03d}"
OUT.mkdir(parents=True, exist_ok=False)

def source():
    paths = subprocess.check_output(["rg", "--files", "crates", "src"], text=True).splitlines()
    paths = [p.replace("\\", "/") for p in paths if Path(p).suffix in (".rs", ".wgsl", ".toml")]
    return {p: sha256((ROOT / p).read_bytes()).hexdigest()
            for p in sorted(set(paths + ["Cargo.toml", "Cargo.lock"]))}

fixture_root = ROOT / "target/reference/floem-inventory-proposed/ico-proposal"
fixtures = json.loads((fixture_root / "fixture-identity.json").read_bytes())
for row in fixtures["fixtures"]:
    path = ROOT / row["path"].removeprefix("files/")
    assert path.read_bytes() == (fixture_root / row["path"]).read_bytes()
    assert len(path.read_bytes()) == row["bytes"] and sha256(path.read_bytes()).hexdigest() == row["sha256"]
before = source()
(OUT / "source-before.json").write_text(json.dumps(before, indent=2) + "\n", encoding="utf-8")
commands = [
    ("assets-tests", ["cargo", "test", "--locked", "--offline", "-j1", "-p", "apex-assets", "--all-targets", "--all-features"]),
    ("assets-clippy", ["cargo", "clippy", "--locked", "--offline", "-j1", "-p", "apex-assets", "--all-targets", "--all-features", "--", "-D", "warnings"]),
    ("owned-format", ["rustfmt", "--edition", "2024", "--check", "--config", "skip_children=true", *[
        "crates/apex-assets/" + p for p in ("src/decode.rs", "src/animated.rs", "src/security.rs", "src/loader.rs", "tests/security_scope.rs", "tests/ico.rs")]]),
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
