"""Record exact outer native collector streams and unchanged complete build inputs."""

from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path.cwd().resolve()
HERE = Path(__file__).resolve().parent
assert __debug__ and sys.platform == "win32" and len(sys.argv) == 3
mode, number = sys.argv[1:]
assert mode in ("scoped", "fluent") and number.isdigit()
number = int(number)
frozen = ROOT / ("target/reference/floem-scoped-native-frozen-001" if mode == "scoped"
                 else "target/reference/floem-scoped-fluent-frozen-001")
collector = ("target/reference/floem-scoped-native-multi-proposed/collect-native.py" if mode == "scoped"
             else "evidence/parity/cpui/fluent-multi-view/original-proposal/collect-native.py")
output = (HERE / f"native-{number:03d}" if mode == "scoped"
          else ROOT / f"target/reference/cpui-fluent-multi-view-checks/native-{number:03d}")
assert output.resolve().is_relative_to(ROOT) and not output.exists()
outer = HERE / (f"collection-{number:03d}" if mode == "scoped" else f"fluent-collection-{number:03d}")
outer.mkdir(parents=True, exist_ok=False)
identity = json.loads((frozen / "binary.json").read_bytes())
name = "scoped_multi_view.exe" if mode == "scoped" else "fluent_multi_view.exe"
exe = frozen / name


def digest(raw):
    return sha256(raw).hexdigest()


def source():
    names = subprocess.check_output(["rg", "--files", "crates", "src"], text=True).splitlines()
    names = {name.replace("\\", "/") for name in names if Path(name).suffix in (".rs", ".wgsl", ".toml")}
    return {name: digest((ROOT / name).read_bytes()) for name in sorted(names | {"Cargo.toml", "Cargo.lock"})}


before = source()
assert len(before) == 682 and before == json.loads((frozen / "source.json").read_bytes())
binary_before = {"sha256": digest(exe.read_bytes()), "bytes": exe.stat().st_size}
assert binary_before == {key: identity[key] for key in ("sha256", "bytes")}
assert digest((ROOT / "scripts/check-native-view-windows.py").read_bytes()) == identity["win32_helper_sha256"]
assert digest((frozen / "source.json").read_bytes()) == identity["source_snapshot_sha256"]
collector_sha = digest((ROOT / collector).read_bytes())
(outer / "source-before.json").write_text(json.dumps(before, indent=2) + "\n", encoding="utf-8")
argv = [sys.executable, "-B", collector, str(frozen), str(output) if mode == "scoped" else str(number)]
with (outer / "stdout.raw").open("xb") as stdout, (outer / "stderr.raw").open("xb") as stderr:
    result = subprocess.run(argv, stdout=stdout, stderr=stderr)
after = source()
(outer / "source-after.json").write_text(json.dumps(after, indent=2) + "\n", encoding="utf-8")
binary_after = {"sha256": digest(exe.read_bytes()), "bytes": exe.stat().st_size}
record = {"command": argv, "exit_code": result.returncode, "source_unchanged": before == after,
          "source_file_count": len(after), "source_snapshot_sha256": identity["source_snapshot_sha256"],
          "binary_before": binary_before, "binary_after": binary_after,
          "binary_unchanged": binary_before == binary_after, "collector_sha256": collector_sha,
          "collector_unchanged": collector_sha == digest((ROOT / collector).read_bytes()),
          "stdout_sha256": digest((outer / "stdout.raw").read_bytes()),
          "stderr_sha256": digest((outer / "stderr.raw").read_bytes()),
          "output": output.relative_to(ROOT).as_posix(), "performance_acceptance": False,
          "physical_scanout_verified": False, "pixel_reference_verified": False}
(outer / "result.json").write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
print(json.dumps(record, indent=2), flush=True)
print((outer / "stdout.raw").read_text(encoding="utf-8"), flush=True)
assert before == after and binary_before == binary_after and record["collector_unchanged"]
raise SystemExit(result.returncode)
